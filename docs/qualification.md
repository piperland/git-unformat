# Verification

Results below are from the 0.1.0 implementation, tested on Windows with Rust 1.98.1 and Git 2.54.0. Measurements are reproducible from the scripts; none imply universal reconstruction or runtime equivalence.

## Native tests

| Test | Windows result |
|---|---:|
| Engine unit tests | 6/6 |
| Git integration tests | 17/17 |
| Reconstruction tests | 15/15, including 310 generated cases |
| Rust formatting and clippy (warnings denied) | Pass |
| Locked release build and local Cargo installation | Pass |
| Extracted archive: Git dispatch, preview, apply, undo | Pass |

The integration tests exercise staged-content preservation, linked worktrees, literal paths, mixed line endings, conflicts, read-only undo preflight, corrupted recovery records, deletion refusal, stale observations and partial-transaction recovery. Two additional Unix-only tests cover symlink and executable-permission behavior; they compile for Linux but are not included in the Windows pass count.

## Corpus results

| Corpus | Inputs | Cleaned | Independent checks on cleaned files | Exact intended layout | Byte-exact restoration of all inputs |
|---|---:|---:|---:|---:|---:|
| JavaScript controlled edits | 90 | 90 | 90/90 | 75 | 90/90 |
| TypeScript and TSX controlled edits | 36 | 36 | 36/36 | 25 | 36/36 |
| Historical commits with added formatting | 18 | 17 | 17/17 | 4 | 18/18 |
| Total | 144 | 143 | 143/143 | 104 | 144/144 |

The historical case that was not cleaned remained unchanged. No accepted change failed the independent check. Exact intended layout refers to byte equality with the deliberately modified pre-formatter version. A partial cleanup can leave formatting differences while preserving checked structural content.

### JavaScript

Thirty files from six installed libraries, each with one of three controlled edit patterns, followed by Prettier. The binary was invoked through an actual Git working tree.

| Edit pattern | Cleaned | Independent Acorn AST/comment checks | Exact layout |
|---|---:|---:|---:|
| Single operator | 30/30 | 30/30 | 24/30 |
| Multiple operators | 30/30 | 30/30 | 26/30 |
| Statement insertion | 30/30 | 30/30 | 25/30 |

Aggregate changed lines: 20,784 to 2,595 (87.51% reduction). Fifteen cases retained formatting noise, especially JS-YAML and Semver. Apply elapsed time was 20.449 s including Git operations; this is a single run, not a performance comparison. [Per-case evidence](evidence/javascript-corpus.json).

### TypeScript and TSX

Eighteen original small fixtures across two Prettier configurations. TypeScript AST structure and scanner comments are independently compared. The emitted JavaScript AST is compared using Acorn, including meaningful JSX text. This is not full type checking.

| Dialect | Cleaned | Independent checks | Exact layout |
|---|---:|---:|---:|
| TypeScript | 26/26 | 26/26 | 21/26 |
| TSX | 10/10 | 10/10 | 4/10 |

Aggregate changed lines: 160 to 78. All 36 input files were restored byte-for-byte. Coverage includes generics, mapped and conditional types, declarations, comment directives, generic TSX arrows, JSX text, attributes, fragments and conditional rendering. These are controlled small fixtures, not production TypeScript repositories. [Per-case evidence](evidence/typescript-corpus.json).

### Historical changes

Nine existing-file source pairs were retrieved from pinned PostCSS and type-fest commits and their first parents. Both blob hashes were verified against their Git object identities before use. Each actual historical change was reformatted under two different Prettier configurations. Each accepted cleanup was checked independently against its reformatted input using Acorn or TypeScript (and Acorn on TypeScript's emitted JavaScript where applicable).

The 17 accepted cases went from 8,776 aggregate changed lines to 325 (96.30% reduction among accepted cases). Four reproduced the historical after-file byte-for-byte. One of the 18 cases remained untouched. All input bytes survived undo. The headline example from PostCSS's lazy-result.js went from 1,055 to 4 changed lines, exactly recovering the historical after-file. Apply elapsed time was 4.193 s including Git operations.

These are nine selected existing-file changes from two open-source repositories, not an unbiased sample of all changes. The additional formatting was applied experimentally. [Per-case evidence](evidence/historical-corpus.json) and [pinned source manifest](../scripts/historical-sources.json).

## Reproduce

From the checkout, run:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
npm install --prefix scripts --ignore-scripts --no-package-lock
node scripts/corpus.mjs target/release/git-unformat
node scripts/typescript-corpus.mjs target/release/git-unformat
```

On Windows append .exe to the executable path. Node and the npm dependencies are for qualification only, not runtime dependencies. Exact direct test dependency versions are recorded in scripts/package.json; transitive test dependencies are not lockfile-pinned. Recorded Node version: 24.14.1.

To reproduce the historical corpus, clone the two repositories under CHECKOUT_ROOT/postcss/postcss and CHECKOUT_ROOT/sindresorhus/type-fest, with the manifest commits and their parents available. Then run:

```sh
node scripts/historical-corpus.mjs target/release/git-unformat --repos CHECKOUT_ROOT
```

The script verifies each original Git blob hash before formatting. Third-party source files are not vendored in this repository.

## Platform status

| Platform | Build | Native execution |
|---|---|---|
| Windows x86-64 | Pass | Pass, including packaged preview/apply/undo |
| Linux x86-64 musl | Check and release cross-link pass | Not executed; test binaries cross-linked |
| macOS | Not built locally | Not executed |

WSL was inaccessible on the Windows host. The manual cross-platform workflow has not been dispatched. Native Linux and macOS status therefore remains unverified, and no public GitHub release or registry publication has been made. See [distribution](distribution.md) for the native release workflow. [Artifact and build evidence](evidence/build.json).