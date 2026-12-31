# Verification

Results include local Windows qualification and the native GitHub Actions qualification for v0.1.0. Measurements are reproducible from the scripts; none imply universal reconstruction or runtime equivalence.

## Native tests

| Test | Windows x64 | Linux x64 (GNU and musl) | macOS ARM64 |
|---|---:|---:|---:|
| Engine and repository unit tests | 6/6 | 7/7 | 7/7 |
| Git integration tests | 17/17 | 19/19 | 19/19 |
| Reconstruction tests | 15/15 | 15/15 | 15/15 |
| Extracted archive: Git dispatch, preview, apply, undo | Pass | Pass | Pass |

The hosted workflow passed formatting, clippy with warnings denied, and locked release builds on all three hosts. The Linux musl binary and tests also ran successfully. The local Windows Cargo installation passed separately. Reconstruction tests include 310 generated cases.

The integration tests exercise staged-content preservation, linked worktrees, literal paths, mixed line endings, conflicts, read-only undo preflight, corrupted recovery records, deletion refusal, stale observations and partial-transaction recovery. Unix-only tests cover symlink and executable-permission behavior, and explicit transaction unlock with a retained duplicate file descriptor.

## Corpus results (local)

| Corpus | Inputs | Cleaned | Independent checks on cleaned files | Exact intended layout | Byte-exact restoration of all inputs |
|---|---:|---:|---:|---:|---:|
| JavaScript controlled edits | 90 | 90 | 90/90 | 75 | 90/90 |
| TypeScript and TSX controlled edits | 36 | 36 | 36/36 | 25 | 36/36 |
| Historical commits with added formatting | 18 | 17 | 17/17 | 4 | 18/18 |
| Total | 144 | 143 | 143/143 | 104 | 144/144 |

The hosted workflow independently repeated the 90 JavaScript and 36 TypeScript/TSX controlled cases on Windows, Linux GNU, and macOS ARM64. All 126 cases passed the independent checks and each corpus reported byte-exact restoration on each host. The historical corpus was exercised locally.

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

## Release qualification

The [successful hosted workflow](https://github.com/piperland/git-unformat/actions/runs/52982193608) qualified source commit [f95f17f](https://github.com/piperland/git-unformat/commit/f95f17f6b8f06391e0317c9e59cab3d332b44f2e), including the Unix transaction-lock regression. Four archives were built, extracted, and exercised natively. The draft-release job verified all of their checksums before creating the v0.1.0 draft.

| Archive target | Native tests | SHA-256 |
|---|---|---|
| x86_64-pc-windows-msvc | Pass | `82025e27918f28aafaa46df86f97d11ab597ac9afc9511788a16c430968de4ca` |
| x86_64-unknown-linux-gnu | Pass | `a9a935e7c3d3b70ffceab1a1547c7439e574abf8bd2e4f8331c38ac833f0e98c` |
| x86_64-unknown-linux-musl | Pass | `01f2159ef12b61d7b91713d3dbd2d62799f425e5c8368c096d17f8710c27d226` |
| aarch64-apple-darwin | Pass | `fd95191fa600ba2599b439b840cb73ad724ff02a46a9b74d34dacd79497199a0` |

The macOS archive targets Apple Silicon, not Intel. Other architectures are not qualified by this workflow. Release publication is separate from draft creation. See [distribution](distribution.md) and [local build and artifact evidence](evidence/build.json).
