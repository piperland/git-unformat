# git-unformat

**Undo the formatting. Keep the fix.**

A syntax-aware Git extension that removes accidental formatting changes from JavaScript and TypeScript diffs while preserving the modified code. Entirely local, with a read-only preview and recoverable undo.

An actual PostCSS bug fix ([source commit](https://github.com/postcss/postcss/commit/07650a73c2344daad9b58a2be0fe6cb9e41bf7e8)) was reformatted to produce 1,055 changed lines in a controlled test. Unformat recovered the original intended four-line diff.

## Install

Download the matching archive from [GitHub Releases](https://github.com/piperland/git-unformat/releases) when published: Windows x64, Linux x64 (GNU or musl), or macOS Apple Silicon. Extract it and put the executable on PATH. All four packages passed native tests and packaged preview/apply/undo.

Building from source requires Git and Rust 1.98 or later.

```sh
cargo install --git https://github.com/piperland/git-unformat --locked
```

From a local checkout, use `cargo install --path . --locked` instead. Ensure Cargo's bin directory is on PATH. Git discovers the executable as a subcommand.

## Use

```sh
git unformat --diff
git unformat --apply
git unformat --undo
```

Preview the proposed cleanup, apply it, and restore the old working files if needed. Unformat recomputes its plan at application time, verifies the candidate, and records an undo journal before writing.

| Command | Effect |
|---|---|
| `git unformat` | Read-only summary |
| `git unformat --diff` | Preview the cleaned diff against the Git index |
| `git unformat --apply` | Apply verified improvements |
| `git unformat --undo` | Restore the last transaction |
| `git unformat --json` | Machine-readable summary |
| `git unformat src/` | Limit to a repository-root-relative path |

Use `--` before a filename beginning with a dash. Paths are literal, repository-root-relative names even when invoked from a subdirectory. Untracked files and staged content are not changed.

## How it works

Unformat aligns significant syntax tokens against the Git index and reconstructs candidates using the original layout. The Oxc parser checks the candidate's structure against the modified code; token and comment checks constrain what can change. A candidate is applied only when the visible diff gets smaller. No formatter, model, network connection, or account is used by the executable.

- JavaScript and TypeScript: .js, .mjs, .cjs, .ts, .mts, .cts.
- JSX and TSX are supported with conservative verification; coverage is less mature.
- Tracked, regular files with a stage-zero index entry; UTF-8 LF or uniform CRLF.
- Conflicts, deletions, links, unsupported encodings and custom Git content filters are excluded.

## Safety

Always review the cleaned diff and run your project's tests. Parsing and token correspondence do not prove arbitrary runtime behavior or recover human intent. Some formatting noise may remain, and some files will be skipped. Source-position-sensitive tooling and programs that inspect their source text can behave differently. Custom comment directive recognition is necessarily incomplete.

The tool checks worktree bytes and index entries before writing. Do not run it concurrently with other editors, formatters, sync tools, or Git operations. Individual replacement is atomic on supported local filesystems; multi-file transactions cannot be atomic and interruption can leave a partial application. Undo refuses newer edits and can restore a partially applied transaction. Full power-loss durability is not guaranteed.

Recovery snapshots contain original and proposed source under the worktree Git directory at `git-unformat/last.json`. Older history files are also local and may contain sensitive content. Keep the directory protected and remove history when it is no longer needed. Only use Unformat in repositories you trust; Git's normal repository configuration applies.

## Verification

See [test results and reproduction](docs/qualification.md), [architecture](docs/architecture.md), and [distribution](docs/distribution.md).

MIT. AI-assisted development under the maintainer's direction.
