use anyhow::{Result, bail, ensure};
use git_unformat::repo::{Plan, Repo};
use serde_json::json;
use std::{env, io::IsTerminal, process::ExitCode};

const HELP: &str = "Unformat - Undo the formatting. Keep the fix.\n\
Usage: git unformat [--apply | --undo] [--diff] [--json] [--] [PATH...]\n\
\n  Default         Preview safe cleanup of unstaged tracked JS/TS changes\n\
  --apply         Recompute and apply verified cleanup, recording undo data\n\
  --undo          Restore the previous transaction, refusing newer edits\n\
  --diff          Show the proposed cleaned diff against the Git index\n\
  --json          Emit structured summary (no source unless --diff)\n\
  --version       Show version\n\
  --help          Show this help\n\
\nPaths are literal repository-root-relative file/directory names.\n\
Staged and untracked files remain untouched. Ambiguous files are skipped.";

#[derive(Default)]
struct Options {
    apply: bool,
    undo: bool,
    diff: bool,
    json: bool,
    paths: Vec<String>,
}

fn parse() -> Result<Option<Options>> {
    let mut opts = Options::default();
    let mut literal = false;
    for arg in env::args_os().skip(1) {
        let arg = arg
            .into_string()
            .map_err(|_| anyhow::anyhow!("non-UTF-8 argument"))?;
        if literal {
            opts.paths.push(arg);
            continue;
        }
        match arg.as_str() {
            "--" => literal = true,
            "--apply" => opts.apply = true,
            "--undo" => opts.undo = true,
            "--diff" => opts.diff = true,
            "--json" => opts.json = true,
            "--help" | "-h" => {
                println!("{HELP}");
                return Ok(None);
            }
            "--version" | "-V" => {
                println!("git-unformat {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            s if s.starts_with('-') => bail!("unknown option {s}; see --help"),
            _ => opts.paths.push(arg),
        }
    }
    ensure!(
        !(opts.undo && (opts.apply || opts.diff || !opts.paths.is_empty())),
        "--undo only accepts --json"
    );
    Ok(Some(opts))
}
fn display(s: &str) -> String {
    s.chars()
        .flat_map(|ch| {
            if ch.is_control() {
                ch.escape_debug().collect::<Vec<char>>()
            } else {
                vec![ch]
            }
        })
        .collect()
}
fn render(plan: &Plan, status: &str, patch: Option<&str>, as_json: bool) -> Result<()> {
    let before: usize = plan.changes.iter().map(|c| c.lines_before).sum();
    let after: usize = plan.changes.iter().map(|c| c.lines_after).sum();
    if as_json {
        let rows=plan.changes.iter().map(|c|json!({"path":c.path,"lines_before":c.lines_before,"lines_after":c.lines_after})).collect::<Vec<_>>();
        let mut value = json!({"status":status,"files":rows,"skipped":plan.skipped,"unchanged":plan.unchanged,"lines_before":before,"lines_after":after});
        if let Some(p) = patch {
            value["diff"] = json!(p)
        }
        println!("{}", serde_json::to_string_pretty(&value)?);
    } else {
        println!("Unformat");
        for c in &plan.changes {
            println!(
                "  {}  {} -> {} changed lines",
                display(&c.path),
                c.lines_before,
                c.lines_after
            );
        }
        for c in &plan.skipped {
            println!("  skipped {}: {}", display(&c.path), display(&c.reason));
        }
        println!(
            "{} file(s), {} -> {} changed lines; {} unchanged, {} skipped",
            plan.changes.len(),
            before,
            after,
            plan.unchanged,
            plan.skipped.len()
        );
        if let Some(p) = patch {
            if std::io::stdout().is_terminal() {
                for line in p.split_inclusive('\n') {
                    println!("{}", display(line.trim_end_matches('\n')));
                }
            } else {
                print!("{p}")
            }
        }
        match status {
            "applied" => println!("Applied. Recover with git unformat --undo."),
            _ if plan.changes.is_empty() => println!("No verified formatting cleanup available."),
            _ => println!("Preview only. Run git unformat --apply to apply verified changes."),
        }
    }
    Ok(())
}
fn run() -> Result<()> {
    let Some(opts) = parse()? else { return Ok(()) };
    let repo = Repo::open(&env::current_dir()?)?;
    if opts.undo {
        let restored = repo.undo()?;
        if opts.json {
            println!("{}", json!({"status":"undone","restored":restored}));
        } else {
            println!("Restored {restored} file(s).")
        }
        return Ok(());
    }
    let plan = repo.plan(&opts.paths)?;
    let patch = opts.diff.then(|| repo.preview(&plan)).transpose()?;
    if opts.apply && !plan.changes.is_empty() {
        repo.apply(&plan)?;
        render(&plan, "applied", patch.as_deref(), opts.json)?;
    } else {
        render(&plan, "preview", patch.as_deref(), opts.json)?;
    }
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("git-unformat: {e:#}");
            ExitCode::FAILURE
        }
    }
}
