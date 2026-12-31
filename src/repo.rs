use crate::engine::{Outcome, changed_lines, clean};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
    process::Command,
};

const MAX_FILE: u64 = 2 * 1024 * 1024;
const MAX_TOTAL: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Change {
    pub path: String,
    pub index_oid: String,
    pub before: String,
    pub after: String,
    pub lines_before: usize,
    pub lines_after: usize,
}
#[derive(Debug, Serialize)]
pub struct Skip {
    pub path: String,
    pub reason: String,
}
#[derive(Debug, Default, Serialize)]
pub struct Plan {
    pub changes: Vec<Change>,
    pub skipped: Vec<Skip>,
    pub unchanged: usize,
}
#[derive(Debug, Serialize, Deserialize)]
struct Journal {
    version: u32,
    state: String,
    root: PathBuf,
    changes: Vec<Change>,
}

pub struct Repo {
    root: PathBuf,
    gitdir: PathBuf,
}

struct TransactionLock(fs::File);

impl Drop for TransactionLock {
    fn drop(&mut self) {
        // On Unix a child created concurrently with this transaction can
        // briefly inherit the open file description until it execs. Closing
        // our descriptor alone would leave its flock held during that window.
        // Release the lock explicitly, after all transaction work is finished.
        let _ = self.0.unlock();
    }
}

fn git_at(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let out = Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "diff.relative=false",
            "--no-optional-locks",
            "--literal-pathspecs",
        ])
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .context("start Git")?;
    ensure!(
        out.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(out.stdout)
}

fn text_line(bytes: Vec<u8>) -> Result<String> {
    Ok(String::from_utf8(bytes)?
        .trim_end_matches(['\r', '\n'])
        .to_owned())
}
fn safe_component(c: Component<'_>) -> bool {
    match c {
        Component::Normal(s) => s
            .to_str()
            .is_some_and(|v| !v.eq_ignore_ascii_case(".git") && !v.contains(['\\', ':'])),
        _ => false,
    }
}
fn ordinary(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        } // reparse point
    }
    true
}
fn temp_write(path: &Path, bytes: &[u8], permissions: Option<fs::Permissions>) -> Result<()> {
    let dir = path.parent().context("path has no parent")?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    if let Some(p) = permissions {
        tmp.as_file().set_permissions(p)?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    // Directory fsync is supported on Unix. Windows replacement is atomic at
    // the file level, but power-loss persistence is not promised.
    #[cfg(unix)]
    fs::File::open(dir)?.sync_all()?;
    Ok(())
}
fn endings(s: &str) -> Option<bool> {
    let b = s.as_bytes();
    let mut crlf = false;
    let mut lf = false;
    for (i, &c) in b.iter().enumerate() {
        if c == b'\r' && b.get(i + 1) != Some(&b'\n') {
            return None;
        }
        if c == b'\n' {
            if i > 0 && b[i - 1] == b'\r' {
                crlf = true
            } else {
                lf = true
            }
        }
    }
    if crlf && lf { None } else { Some(crlf) }
}
fn decode(bytes: Vec<u8>) -> Result<String> {
    let s = String::from_utf8(bytes).context("non-UTF-8 file")?;
    ensure!(
        !s.starts_with('\u{feff}') && !s.contains('\0'),
        "binary or BOM content"
    );
    ensure!(endings(&s).is_some(), "mixed or unsupported line endings");
    Ok(s)
}
fn normalize(s: &str) -> String {
    s.replace("\r\n", "\n")
}

impl Repo {
    pub fn open(dir: &Path) -> Result<Self> {
        let root = PathBuf::from(text_line(git_at(dir, &["rev-parse", "--show-toplevel"])?)?)
            .canonicalize()?;
        let gitdir = PathBuf::from(text_line(git_at(
            dir,
            &["rev-parse", "--absolute-git-dir"],
        )?)?)
        .canonicalize()?;
        Ok(Self { root, gitdir })
    }
    fn git(&self, args: &[&str]) -> Result<Vec<u8>> {
        git_at(&self.root, args)
    }
    fn index(&self) -> Result<HashMap<String, (String, String)>> {
        self.index_paths(&[])
    }
    fn index_paths(&self, paths: &[&str]) -> Result<HashMap<String, (String, String)>> {
        let mut args = vec!["ls-files", "--stage", "-z", "--"];
        args.extend_from_slice(paths);
        let out = self.git(&args)?;
        let mut map = HashMap::new();
        for entry in out.split(|b| *b == 0).filter(|s| !s.is_empty()) {
            let Ok(entry) = std::str::from_utf8(entry) else {
                continue;
            };
            let Some((meta, path)) = entry.split_once('\t') else {
                continue;
            };
            let mut parts = meta.split(' ');
            let (Some(mode), Some(oid), Some(stage)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if stage == "0" && matches!(mode, "100644" | "100755") {
                map.insert(path.to_owned(), (mode.to_owned(), oid.to_owned()));
            }
        }
        Ok(map)
    }
    fn checked_path(&self, rel: &str) -> Result<PathBuf> {
        let p = Path::new(rel);
        ensure!(
            !rel.is_empty() && p.components().all(safe_component),
            "unsafe path"
        );
        let mut path = self.root.clone();
        for c in p.components() {
            path.push(c.as_os_str());
            ensure!(
                ordinary(&fs::symlink_metadata(&path)?),
                "link or reparse point in path"
            );
        }
        ensure!(
            path.starts_with(&self.root) && fs::symlink_metadata(&path)?.is_file(),
            "not a regular file"
        );
        Ok(path)
    }
    fn attributes(&self, path: &str) -> Result<()> {
        let out = self.git(&[
            "check-attr",
            "-z",
            "filter",
            "working-tree-encoding",
            "ident",
            "--",
            path,
        ])?;
        let fields = out.split(|x| *x == 0).collect::<Vec<_>>();
        ensure!(fields.len() == 10, "unexpected attribute response");
        for f in fields[..9].as_chunks::<3>().0 {
            ensure!(
                matches!(f[2], b"unspecified" | b"unset"),
                "custom Git attribute"
            );
        }
        Ok(())
    }
    fn read_working(&self, path: &str) -> Result<String> {
        let p = self.checked_path(path)?;
        let meta = fs::metadata(&p)?;
        ensure!(meta.len() <= MAX_FILE, "file exceeds size limit");
        decode(fs::read(p)?)
    }
    pub fn plan(&self, paths: &[String]) -> Result<Plan> {
        let mut args = vec![
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "--",
        ];
        args.extend(paths.iter().map(String::as_str));
        let names = self.git(&args)?;
        let index = self.index()?;
        let mut plan = Plan::default();
        let mut total = 0;
        for raw in names.split(|x| *x == 0).filter(|x| !x.is_empty()) {
            let Ok(name) = std::str::from_utf8(raw) else {
                plan.skipped.push(Skip {
                    path: "<non-UTF-8 path>".into(),
                    reason: "unsupported path".into(),
                });
                continue;
            };
            let execute = || -> Result<Option<Change>> {
                let (_, oid) = index
                    .get(name)
                    .context("not a regular stage-zero indexed file")?;
                let path = Path::new(name);
                ensure!(
                    matches!(
                        path.extension().and_then(|e| e.to_str()),
                        Some("js" | "mjs" | "cjs" | "ts" | "mts" | "cts" | "jsx" | "tsx")
                    ),
                    "unsupported language"
                );
                self.attributes(name)?;
                let before = self.read_working(name)?;
                let size = text_line(self.git(&["cat-file", "-s", oid])?)?.parse::<u64>()?;
                ensure!(size <= MAX_FILE, "index blob exceeds size limit");
                let base = decode(self.git(&["cat-file", "blob", oid])?)?;
                let a = normalize(&base);
                let b = normalize(&before);
                match clean(path, &a, &b) {
                    Outcome::Cleaned(result) => {
                        let after = if endings(&before) == Some(true) {
                            result.replace('\n', "\r\n")
                        } else {
                            result.clone()
                        };
                        Ok(Some(Change {
                            path: name.into(),
                            index_oid: oid.clone(),
                            before,
                            after,
                            lines_before: changed_lines(&a, &b),
                            lines_after: changed_lines(&a, &result),
                        }))
                    }
                    Outcome::Unchanged => Ok(None),
                    Outcome::Skipped(reason) => bail!("{reason}"),
                }
            };
            match execute() {
                Ok(Some(change)) => {
                    let size = change.before.len() + change.after.len();
                    if total + size > MAX_TOTAL {
                        plan.skipped.push(Skip {
                            path: name.into(),
                            reason: "transaction byte budget exceeded".into(),
                        });
                    } else {
                        total += size;
                        plan.changes.push(change);
                    }
                }
                Ok(None) => plan.unchanged += 1,
                Err(e) => plan.skipped.push(Skip {
                    path: name.into(),
                    reason: e.to_string(),
                }),
            }
        }
        Ok(plan)
    }
    pub fn preview(&self, plan: &Plan) -> Result<String> {
        use imara_diff::{
            Algorithm, UnifiedDiffBuilder, diff, intern::InternedInput,
            sources::lines_with_terminator,
        };
        let mut out = String::new();
        for change in &plan.changes {
            let base = normalize(&decode(self.git(&[
                "cat-file",
                "blob",
                &change.index_oid,
            ])?)?);
            let after = normalize(&change.after);
            let input =
                InternedInput::new(lines_with_terminator(&base), lines_with_terminator(&after));
            out.push_str(&format!(
                "--- index/{}\n+++ cleaned/{}\n",
                change.path.escape_debug(),
                change.path.escape_debug()
            ));
            out.push_str(&diff(
                Algorithm::Histogram,
                &input,
                UnifiedDiffBuilder::new(&input),
            ));
        }
        Ok(out)
    }
    fn journal_dir(&self) -> Result<PathBuf> {
        let path = self.gitdir.join("git-unformat");
        match fs::create_dir(&path) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e.into()),
        };
        let meta = fs::symlink_metadata(&path)?;
        ensure!(meta.is_dir() && ordinary(&meta), "unsafe journal directory");
        Ok(path)
    }
    fn lock(&self) -> Result<(PathBuf, TransactionLock)> {
        let dir = self.journal_dir()?;
        let path = dir.join("lock");
        let lock = match fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                let metadata = fs::symlink_metadata(&path)?;
                ensure!(
                    ordinary(&metadata) && metadata.is_file(),
                    "unsafe lock path"
                );
                fs::OpenOptions::new().read(true).write(true).open(&path)?
            }
            Err(error) => return Err(error.into()),
        };
        lock.try_lock()
            .context("another Unformat transaction is in progress")?;
        Ok((dir, TransactionLock(lock)))
    }
    fn save(&self, path: &Path, journal: &Journal) -> Result<()> {
        temp_write(path, &serde_json::to_vec(journal)?, None)
    }
    fn read_journal(&self, path: &Path) -> Result<Journal> {
        let meta = fs::symlink_metadata(path)?;
        ensure!(
            ordinary(&meta) && meta.is_file() && meta.len() <= MAX_TOTAL as u64 * 6 + 1024 * 1024,
            "unsafe journal"
        );
        let j: Journal = serde_json::from_slice(&fs::read(path)?)?;
        ensure!(
            j.version == 1
                && j.root == self.root
                && matches!(j.state.as_str(), "pending" | "applied" | "undone"),
            "invalid journal or wrong worktree"
        );
        Ok(j)
    }
    fn replace(&self, c: &Change, undo: bool) -> Result<()> {
        let path = self.checked_path(&c.path)?;
        let (expected, replacement) = if undo {
            (&c.after, &c.before)
        } else {
            (&c.before, &c.after)
        };
        ensure!(
            &self.read_working(&c.path)? == expected,
            "{} changed since verification",
            c.path
        );
        let permissions = fs::metadata(&path)?.permissions();
        ensure!(!permissions.readonly(), "{} is read-only", c.path);
        temp_write(&path, replacement.as_bytes(), Some(permissions))?;
        ensure!(
            &self.read_working(&c.path)? == replacement,
            "read-back mismatch on {}",
            c.path
        );
        Ok(())
    }
    pub fn apply(&self, plan: &Plan) -> Result<usize> {
        if plan.changes.is_empty() {
            return Ok(0);
        }
        let (dir, _lock) = self.lock()?;
        let path = dir.join("last.json");
        let index = self.index()?;
        for c in &plan.changes {
            ensure!(
                index
                    .get(&c.path)
                    .is_some_and(|(_, oid)| oid == &c.index_oid),
                "index entry changed for {}",
                c.path
            );
            self.attributes(&c.path)?;
            ensure!(
                self.read_working(&c.path)? == c.before,
                "{} changed after preview",
                c.path
            );
            ensure!(
                !fs::metadata(self.checked_path(&c.path)?)?
                    .permissions()
                    .readonly(),
                "{} is read-only",
                c.path
            );
        }
        if path.exists() {
            let old = self.read_journal(&path)?;
            ensure!(
                old.state != "pending",
                "incomplete prior transaction; run git unformat --undo"
            );
            // Preserve previous journal before overwriting it, even if undone.
            let mut archive = tempfile::Builder::new()
                .prefix("history-")
                .suffix(".json")
                .tempfile_in(&dir)?;
            archive.write_all(&fs::read(&path)?)?;
            archive.as_file().sync_all()?;
            archive.keep().map_err(|e| e.error)?;
        }
        let mut journal = Journal {
            version: 1,
            state: "pending".into(),
            root: self.root.clone(),
            changes: plan.changes.clone(),
        };
        self.save(&path, &journal)?;
        for c in &plan.changes {
            // Fence against observed external index edits immediately before writing.
            ensure!(
                self.index_paths(&[&c.path])?
                    .get(&c.path)
                    .is_some_and(|(_, oid)| oid == &c.index_oid),
                "index entry changed for {}; run --undo to recover",
                c.path
            );
            self.replace(c, false).with_context(|| {
                format!("transaction incomplete; run --undo to recover {}", c.path)
            })?;
        }
        journal.state = "applied".into();
        self.save(&path, &journal)?;
        Ok(plan.changes.len())
    }
    pub fn undo(&self) -> Result<usize> {
        let (dir, _lock) = self.lock()?;
        let path = dir.join("last.json");
        let mut history = self
            .read_journal(&path)
            .context("no readable Unformat transaction")?;
        ensure!(
            history.state != "undone",
            "last transaction has already been undone"
        );
        for c in &history.changes {
            let now = self.read_working(&c.path)?;
            ensure!(
                now == c.before || now == c.after,
                "{} has newer edits; leaving every file untouched",
                c.path
            );
            if now == c.after && now != c.before {
                ensure!(
                    !fs::metadata(self.checked_path(&c.path)?)?
                        .permissions()
                        .readonly(),
                    "{} is read-only; leaving every file untouched",
                    c.path
                );
            }
        }
        let mut restored = 0;
        for c in &history.changes {
            if self.read_working(&c.path)? == c.after {
                self.replace(c, true)?;
                restored += 1;
            }
        }
        history.state = "undone".into();
        self.save(&path, &history)?;
        Ok(restored)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn transaction_unlocks_even_if_file_description_is_still_referenced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lock");
        let file = fs::File::create(&path).unwrap();
        file.try_lock().unwrap();
        let inherited = file.try_clone().unwrap();
        let guard = TransactionLock(file);
        let contender = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        assert!(contender.try_lock().is_err());
        // Model a concurrent fork holding a duplicate descriptor until exec.
        // The next transaction must be able to lock without waiting for it.
        drop(guard);
        contender.try_lock().unwrap();
        contender.unlock().unwrap();
        drop(inherited);
    }
}
