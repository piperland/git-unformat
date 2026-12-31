# Unformat

**Undo the formatting. Keep the fix.**

A local, syntax-aware Git extension for cleaning formatting noise from mixed JavaScript and TypeScript changes.

> Private development candidate. Public release and package publication are pending qualification and approval.

## Try it

Build from the repository with Rust 1.98 or newer and Git on PATH.

```sh
cargo build --release --locked
```

Alternatively, install directly from this checkout.

```sh
cargo install --path . --locked
```

Put the resulting executable directory on your PATH (Cargo's bin directory for installation, or `target/release` for the build). Git discovers the executable as a subcommand.

```sh
git unformat --diff
git unformat --apply
git unformat --undo
```

The first command is read-only. Application recomputes and verifies a new plan before modifying any files. Undo refuses to overwrite newer work.

## What it does

When an editor, formatter or coding assistant floods a small change with thousands of formatting edits, Unformat starts with the Git index and transplants the modified syntax into the original layout. It checks the result against the current modified code using the Oxc parser and protected token and comment checks.

Example from a controlled edit on PostCSS 8.5.3's `lib/lazy-result.js`: a 511-line diff became a two-line diff, preserving the intended operator exactly.

In the current Windows qualification, 90 controlled JavaScript mixed-format changes shrank from 20,784 to 2,595 aggregate changed lines (87.5%); 75 recovered the intended layout exactly. All independently checked AST/comment comparisons and byte-exact undo checks passed. See the [full qualification](docs/qualification.md) for TypeScript/TSX results and limitations.

| Command | Effect |
|---|---|
| `git unformat` | Show a read-only summary |
| `git unformat --diff` | Show proposed cleaned diff against the index |
| `git unformat --apply` | Apply verified candidates and journal undo data |
| `git unformat --undo` | Restore the last transaction |
| `git unformat --json` | Structured summary |
| `git unformat src/` | Limit to a repository-root-relative path |

Use `--` before names beginning with a dash. Paths are literal repository-root-relative paths even when the command is invoked from a subdirectory.

## Supported scope

- JavaScript and TypeScript, including `.mjs`, `.cjs`, `.mts` and `.cts`. JSX/TSX are recognized with conservative verification; coverage is still experimental.
- Tracked, modified, regular files with a stage-zero index entry.
- UTF-8 LF or uniform CRLF. The worktree line-ending style is preserved.
- No model, network connection, formatter installation or account is needed by the binary.

Only files for which the proposed reconstruction passes structural and token verification and reduces the diff are applied. Other files stay as they are.

## Safety and limitations

- Git's index is the baseline. Staged changes are not modified. Untracked files, conflicts, deletions, symlinks, reparse points, unsupported encodings, and configured custom content filters are excluded.
- The tool checks for changes to the worktree and index before writing. Do not run it concurrently with another editor, agent, Git operation, formatter, or filesystem synchronizer. The OS does not provide an atomic multi-file transaction.
- Before writing, it saves the original and proposed bytes under the worktree Git directory in `git-unformat/last.json`. This is private local data and may include source or credentials present in files. Protect the Git directory and remove old recovery history when it is no longer needed.
- Individual file replacement is atomic on supported local filesystems. An interrupted multi-file operation can leave a partial application; `--undo` can restore it if files have not changed in the meantime. Power-loss durability across every filesystem is not guaranteed.
- Parsing and token checks establish conservative syntactic correspondence. They do not prove arbitrary runtime behavior, infer human intent, or account for programs which inspect their own source text or tooling relying on exact source positions. Some code will be skipped or only partly cleaned. Always review the proposed patch and run your tests.
- The diff preview is for review. Use `--apply` for a journaled mutation rather than applying the display as a patch.
- Git's normal repository configuration applies; only use this tool in repositories you trust.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

See [qualification](docs/qualification.md) for the current results and remaining release gates.

MIT. AI-assisted development under the founder's direction.
