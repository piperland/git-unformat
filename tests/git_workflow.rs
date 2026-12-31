use git_unformat::repo::Repo;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::TempDir;

const BASE: &str = "function f(x) {\n  return x < 3;\n}\n";
const MIXED: &str = "function f( x ) {\n    return x <= 3\n}\n\n";
const CLEAN: &str = "function f(x) {\n  return x <= 3;\n}\n";

struct Fixture {
    _dir: TempDir,
    root: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().to_owned();
        git(&root, &["init", "-q", "-b", "main"]);
        for (key, val) in [
            ("user.name", "Fixture"),
            ("user.email", "fixture@example.invalid"),
            ("core.autocrlf", "false"),
            ("core.fsmonitor", "false"),
            ("commit.gpgsign", "false"),
        ] {
            git(&root, &["config", "--local", key, val]);
        }
        Self { _dir: d, root }
    }
    fn write(&self, p: &str, s: &str) {
        let f = self.root.join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, s).unwrap();
    }
    fn read(&self, p: &str) -> String {
        fs::read_to_string(self.root.join(p)).unwrap()
    }
    fn commit(&self) {
        git(&self.root, &["add", "-A"]);
        git(&self.root, &["commit", "-qm", "fixture"]);
    }
    fn repo(&self) -> Repo {
        Repo::open(&self.root).unwrap()
    }
    fn cli(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_git-unformat"))
            .current_dir(&self.root)
            .args(args)
            .output()
            .unwrap()
    }
}
fn git(root: &Path, args: &[&str]) -> Vec<u8> {
    let o = Command::new("git")
        .current_dir(root)
        .args(["-c", "core.fsmonitor=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    o.stdout
}

#[test]
fn preview_apply_undo_preserves_index_and_untracked() {
    let f = Fixture::new();
    f.write("folder space/a.js", BASE);
    f.commit();
    f.write("folder space/a.js", &BASE.replace("3", "4"));
    git(&f.root, &["add", "folder space/a.js"]);
    let staged = git(&f.root, &["show", ":folder space/a.js"]);
    let idx = fs::read(f.root.join(".git/index")).unwrap();
    f.write("folder space/a.js", &MIXED.replace("3", "4"));
    f.write("never tracked.js", "const   x=1\n");
    let preview = f.cli(&["--json", "--diff"]);
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let val: serde_json::Value = serde_json::from_slice(&preview.stdout).unwrap();
    assert_eq!(val["status"], "preview");
    assert_eq!(val["files"].as_array().unwrap().len(), 1);
    assert_eq!(f.read("folder space/a.js"), MIXED.replace("3", "4"));
    assert!(!f.root.join(".git/git-unformat").exists());
    let o = f.cli(&["--apply"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(f.read("folder space/a.js"), CLEAN.replace("3", "4"));
    assert_eq!(f.read("never tracked.js"), "const   x=1\n");
    assert_eq!(git(&f.root, &["show", ":folder space/a.js"]), staged);
    assert_eq!(fs::read(f.root.join(".git/index")).unwrap(), idx);
    assert!(f.cli(&["--undo"]).status.success());
    assert_eq!(f.read("folder space/a.js"), MIXED.replace("3", "4"));
    assert!(!f.cli(&["--undo"]).status.success());
}
#[test]
fn undo_refuses_newer_edits_before_writing_any_file() {
    let f = Fixture::new();
    for n in ["a.js", "b.js"] {
        f.write(n, BASE);
    }
    f.commit();
    for n in ["a.js", "b.js"] {
        f.write(n, MIXED);
    }
    let repo = f.repo();
    let plan = repo.plan(&[]).unwrap();
    assert_eq!(repo.apply(&plan).unwrap(), 2);
    f.write("b.js", "const newEdit=1;\n");
    assert!(repo.undo().is_err());
    assert_eq!(f.read("a.js"), CLEAN);
    assert_eq!(f.read("b.js"), "const newEdit=1;\n");
}

#[test]
fn undo_preflights_read_only_files() {
    let f = Fixture::new();
    for name in ["a.js", "b.js"] {
        f.write(name, BASE);
    }
    f.commit();
    for name in ["a.js", "b.js"] {
        f.write(name, MIXED);
    }
    let repo = f.repo();
    let plan = repo.plan(&[]).unwrap();
    assert_eq!(repo.apply(&plan).unwrap(), 2);
    // Use the final file in the transaction, so a failure would otherwise
    // restore an earlier file before encountering the read-only one.
    let path = f.root.join(&plan.changes[1].path);
    let permissions = fs::metadata(&path).unwrap().permissions();
    let mut read_only = permissions.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&path, read_only).unwrap();
    let result = repo.undo();
    fs::set_permissions(&path, permissions).unwrap();
    assert!(result.is_err());
    assert_eq!(f.read("a.js"), CLEAN);
    assert_eq!(f.read("b.js"), CLEAN);
    assert_eq!(repo.undo().unwrap(), 2);
}
#[test]
fn stale_plan_fenced() {
    let f = Fixture::new();
    f.write("a.js", BASE);
    f.commit();
    f.write("a.js", MIXED);
    let repo = f.repo();
    let plan = repo.plan(&[]).unwrap();
    f.write("a.js", "const external=1;\n");
    assert!(repo.apply(&plan).is_err());
    assert_eq!(f.read("a.js"), "const external=1;\n");
}
#[test]
fn index_changed_fenced() {
    let f = Fixture::new();
    f.write("a.js", BASE);
    f.commit();
    f.write("a.js", MIXED);
    let repo = f.repo();
    let plan = repo.plan(&[]).unwrap();
    git(&f.root, &["add", "a.js"]);
    assert!(repo.apply(&plan).is_err());
    assert_eq!(f.read("a.js"), MIXED);
}
#[test]
fn crlf_roundtrip() {
    let f = Fixture::new();
    f.write("a.js", BASE);
    f.commit();
    let mixed = MIXED.replace('\n', "\r\n");
    f.write("a.js", &mixed);
    let repo = f.repo();
    let plan = repo.plan(&[]).unwrap();
    assert_eq!(repo.apply(&plan).unwrap(), 1);
    assert_eq!(f.read("a.js"), CLEAN.replace('\n', "\r\n"));
    assert_eq!(repo.undo().unwrap(), 1);
    assert_eq!(f.read("a.js"), mixed);
}
#[test]
fn literal_path_selection_and_unsupported_files() {
    let f = Fixture::new();
    f.write("a.js", BASE);
    f.write("b.js", BASE);
    f.write("readme.md", "before");
    f.commit();
    f.write("a.js", MIXED);
    f.write("b.js", MIXED);
    f.write("readme.md", "after");
    let r = f.repo();
    let p = r.plan(&["a.js".into()]).unwrap();
    assert_eq!(p.changes.len(), 1);
    assert_eq!(p.changes[0].path, "a.js");
    let full = r.plan(&[]).unwrap();
    assert_eq!(full.skipped.len(), 1);
    assert_eq!(r.apply(&p).unwrap(), 1);
    assert_eq!(f.read("b.js"), MIXED);
}
#[test]
fn custom_filter_skipped() {
    let f = Fixture::new();
    f.write(".gitattributes", "a.js filter=unknown\n");
    f.write("a.js", BASE);
    f.commit();
    f.write("a.js", MIXED);
    let p = f.repo().plan(&[]).unwrap();
    assert!(p.changes.is_empty());
    assert_eq!(p.skipped.len(), 1);
    assert!(p.skipped[0].reason.contains("attribute"));
}
#[test]
fn recovers_partial_transaction() {
    let f = Fixture::new();
    for n in ["a.js", "b.js"] {
        f.write(n, BASE);
    }
    f.commit();
    for n in ["a.js", "b.js"] {
        f.write(n, MIXED);
    }
    let repo = f.repo();
    let plan = repo.plan(&[]).unwrap();
    repo.apply(&plan).unwrap();
    let journal = f.root.join(".git/git-unformat/last.json");
    let mut j: serde_json::Value = serde_json::from_slice(&fs::read(&journal).unwrap()).unwrap();
    j["state"] = "pending".into();
    fs::write(&journal, serde_json::to_vec(&j).unwrap()).unwrap();
    f.write("b.js", MIXED);
    assert_eq!(repo.undo().unwrap(), 1);
    assert_eq!(f.read("a.js"), MIXED);
    assert_eq!(f.read("b.js"), MIXED);
}
#[test]
fn non_utf8_and_mixed_endings_skipped() {
    let f = Fixture::new();
    f.write("a.js", BASE);
    f.write("b.js", BASE);
    f.commit();
    fs::write(f.root.join("a.js"), [0xff, 0x80]).unwrap();
    f.write("b.js", "const a=1;\r\nconst b=2;\n");
    let p = f.repo().plan(&[]).unwrap();
    assert!(p.changes.is_empty());
    assert_eq!(p.skipped.len(), 2);
}
#[test]
fn direct_cli_help_and_git_dispatch() {
    let f = Fixture::new();
    let bin = Path::new(env!("CARGO_BIN_EXE_git-unformat"))
        .parent()
        .unwrap();
    let mut paths = vec![bin.to_owned()];
    paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    let out = Command::new("git")
        .current_dir(&f.root)
        .args(["unformat", "--version"])
        .env("PATH", std::env::join_paths(paths).unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("0.1.0"));
}

#[test]
fn linked_worktree_has_independent_recovery() {
    let f = Fixture::new();
    f.write("a.js", BASE);
    f.commit();
    let worktree = f.root.join("linked");
    git(
        &f.root,
        &[
            "worktree",
            "add",
            "--detach",
            worktree.to_str().unwrap(),
            "HEAD",
        ],
    );
    fs::write(worktree.join("a.js"), MIXED).unwrap();
    let r = Repo::open(&worktree).unwrap();
    let plan = r.plan(&[]).unwrap();
    assert_eq!(r.apply(&plan).unwrap(), 1);
    assert_eq!(fs::read_to_string(worktree.join("a.js")).unwrap(), CLEAN);
    assert_eq!(f.read("a.js"), BASE);
    assert!(!f.root.join(".git/git-unformat").exists());
    assert_eq!(r.undo().unwrap(), 1);
    assert_eq!(fs::read_to_string(worktree.join("a.js")).unwrap(), MIXED);
}
#[test]
fn concurrent_unformat_lock_is_respected() {
    let f = Fixture::new();
    f.write("a.js", BASE);
    f.commit();
    f.write("a.js", MIXED);
    let r = f.repo();
    let plan = r.plan(&[]).unwrap();
    let journal = f.root.join(".git/git-unformat");
    fs::create_dir_all(&journal).unwrap();
    let lock = fs::File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(journal.join("lock"))
        .unwrap();
    lock.try_lock().unwrap();
    assert!(r.apply(&plan).is_err());
    assert_eq!(f.read("a.js"), MIXED);
    drop(lock);
    assert_eq!(r.apply(&plan).unwrap(), 1);
}
#[test]
fn literal_dash_and_glob_filenames() {
    let f = Fixture::new();
    f.write("-a[1].js", BASE);
    f.write("-a1.js", BASE);
    f.commit();
    f.write("-a[1].js", MIXED);
    f.write("-a1.js", MIXED);
    let out = f.cli(&["--apply", "--", "-a[1].js"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(f.read("-a[1].js"), CLEAN);
    assert_eq!(f.read("-a1.js"), MIXED);
}
#[test]
fn deleted_file_is_never_recreated() {
    let f = Fixture::new();
    f.write("a.js", BASE);
    f.write("b.js", BASE);
    f.commit();
    fs::remove_file(f.root.join("a.js")).unwrap();
    f.write("b.js", MIXED);
    let r = f.repo();
    let plan = r.plan(&[]).unwrap();
    assert_eq!(plan.skipped.len(), 1);
    assert_eq!(r.apply(&plan).unwrap(), 1);
    assert!(!f.root.join("a.js").exists());
    assert_eq!(f.read("b.js"), CLEAN);
}

#[test]
fn unreadable_recovery_record_never_changes_files() {
    let f = Fixture::new();
    f.write("a.js", BASE);
    f.commit();
    f.write("a.js", MIXED);
    let r = f.repo();
    let plan = r.plan(&[]).unwrap();
    r.apply(&plan).unwrap();
    f.write(".git/git-unformat/last.json", "{not a journal");
    assert!(r.undo().is_err());
    assert_eq!(f.read("a.js"), CLEAN);
    f.write("a.js", MIXED);
    let plan = r.plan(&[]).unwrap();
    assert!(r.apply(&plan).is_err());
    assert_eq!(f.read("a.js"), MIXED);
}

#[test]
fn unmerged_entries_remain_untouched() {
    let f = Fixture::new();
    f.write("a.js", BASE);
    f.write("b.js", BASE);
    f.commit();
    git(&f.root, &["switch", "-c", "other"]);
    f.write("a.js", &BASE.replace("3", "4"));
    f.commit();
    git(&f.root, &["switch", "main"]);
    f.write("a.js", &BASE.replace("3", "5"));
    f.commit();
    let merge = Command::new("git")
        .current_dir(&f.root)
        .args(["merge", "other"])
        .output()
        .unwrap();
    assert!(!merge.status.success());
    let conflict = f.read("a.js");
    assert!(conflict.contains("<<<<<<<"));
    let index = fs::read(f.root.join(".git/index")).unwrap();
    f.write("b.js", MIXED);
    let r = f.repo();
    let plan = r.plan(&[]).unwrap();
    assert_eq!(plan.changes.len(), 1);
    assert_eq!(plan.changes[0].path, "b.js");
    r.apply(&plan).unwrap();
    assert_eq!(f.read("a.js"), conflict);
    assert_eq!(f.read("b.js"), CLEAN);
    assert_eq!(fs::read(f.root.join(".git/index")).unwrap(), index);
}

#[cfg(unix)]
#[test]
fn symlinked_worktree_path_and_journal_are_refused() {
    use std::os::unix::fs::symlink;
    let f = Fixture::new();
    let outside = tempfile::tempdir().unwrap();
    let external = outside.path().join("external.js");
    fs::write(&external, MIXED).unwrap();
    f.write("a.js", BASE);
    f.write("b.js", BASE);
    f.commit();
    fs::remove_file(f.root.join("a.js")).unwrap();
    symlink(&external, f.root.join("a.js")).unwrap();
    f.write("b.js", MIXED);
    let r = f.repo();
    let plan = r.plan(&[]).unwrap();
    assert_eq!(plan.changes.len(), 1);
    assert_eq!(plan.changes[0].path, "b.js");
    symlink(outside.path(), f.root.join(".git/git-unformat")).unwrap();
    assert!(r.apply(&plan).is_err());
    assert_eq!(fs::read_to_string(external).unwrap(), MIXED);
    assert_eq!(f.read("b.js"), MIXED);
}

#[cfg(unix)]
#[test]
fn executable_permissions_survive_apply_and_undo() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    f.write("a.js", BASE);
    let path = f.root.join("a.js");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    f.commit();
    f.write("a.js", MIXED);
    let r = f.repo();
    let plan = r.plan(&[]).unwrap();
    assert_eq!(r.apply(&plan).unwrap(), 1);
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o755
    );
    assert_eq!(r.undo().unwrap(), 1);
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o755
    );
}
