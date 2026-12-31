# Development qualification

Status: private development candidate v0.1.0. Independent acceptance and founder authorization remain mandatory before public release.

## Verified Windows results

| Gate | Outcome |
|---|---|
| Rust unit tests | 6/6 |
| Actual Git integration tests | 14/14 |
| Reconstruction tests | 10/10, including 310 generated cases |
| Formatting, clippy (warnings denied), locked offline release build | PASS |
| Local Cargo installation and actual Git extension dispatch | PASS |
| Windows ZIP extraction and actual Git extension dispatch | PASS |

The integration suite covers index preservation, path boundaries, CRLF, unsupported content, linked worktree isolation, stale observations, refusal to overwrite newer work and recovery after partial application.

## Independent JavaScript corpus

Thirty source files from six installed library versions were used for three controlled edit patterns each. Prettier reformatted the modified files. The actual release binary was applied through Git and checked with Acorn, an independent parser, including comment content. Its undo command then restored the exact bytes present before cleanup.

| Edit pattern | Accepted | Independent AST/comment checks | Exact intended layout |
|---|---:|---:|---:|
| Single operator | 30/30 | 30/30 | 16/30 |
| Multiple operators | 30/30 | 30/30 | 18/30 |
| Statement insertion | 30/30 | 30/30 | 18/30 |
| Total | 90/90 | 90/90 | 52/90 |

- Remaining 38 candidates reduced formatting noise but did not recover the exact intended layout.
- Aggregate changed lines: 20,784 to 8,920 (57.08% reduction).
- Exact pre-cleanup undo: 90/90.
- Elapsed apply time across the fixture repository: 16.412 s on the Windows host, including Git operations.
- Illustrative exact recovery: PostCSS 8.5.3 lib/lazy-result.js, 511 changed lines to 2.

These are controlled edits to real library source files, with one formatting configuration. They are not sampled historical bug fixes, evidence of universal success, or runtime-behavior equivalence. The corpus does not independently qualify TypeScript or JSX/TSX.

Raw per-case results are in [windows-corpus.json](evidence/windows-corpus.json). Build/test details, source identities and locally generated artifact checksums are in [build.json](evidence/build.json). Artifacts themselves have not been released or uploaded.

## Reproduction

Run formatting, clippy, the test suite, and the release build as described in the README. In an isolated Node environment, install the exact corpus dependencies (the script uses Node's module resolution). Run scripts/corpus.mjs with the absolute or repository-relative path to the release executable, including .exe on Windows.

The recorded corpus used Node 24.14.1, Acorn 8.14.0, Prettier 3.8.1, PostCSS 8.5.3, Axios 1.12.2, Lodash 4.17.21, Semver 7.5.4, JS-YAML 4.1.1, and Express 4.21.1.

## Remaining gates

- Linux x86_64 musl cargo check and release cross-link passed on Windows. Native Linux execution was unavailable (WSL access denied). macOS was not tested.
- Broader independently checked, historical mixed-change corpus and formatter/dialect matrix, including TypeScript and JSX/TSX.
- Native Linux and macOS integration, packaging and installation tests; filesystem fault and interruption qualification.
- Independent technical review, real-user evaluation, package-manager discovery and founder approval.

The manual cross-platform GitHub workflow is present but undispatched. No public release, tag, package upload, or paid service has been initiated.