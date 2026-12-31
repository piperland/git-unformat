# Development qualification

Status: RUN002, private development candidate v0.1.0. Independent acceptance and founder authorization remain mandatory before public release.

## Verified Windows results

| Gate | Outcome |
|---|---|
| Rust unit tests | 6/6 |
| Actual Git integration tests | 14/14 |
| Reconstruction tests | 15/15, including 310 generated cases |
| Formatting, clippy (warnings denied), locked offline release build | PASS |
| Local Cargo installation and actual Git extension dispatch | PASS |
| Windows ZIP extraction and actual Git extension dispatch | PASS |

The suite additionally checks quote escaping, hexadecimal spelling, normal comment spacing, changed comments, and directive attachment.

## Independent JavaScript corpus

The same 30 real-library files and three controlled edit patterns as RUN001 were reformatted with Prettier. The actual release binary was applied through Git, independently checked using Acorn AST and comments, and undone.

| Edit pattern | Accepted | Independent AST/comment checks | Exact intended layout |
|---|---:|---:|---:|
| Single operator | 30/30 | 30/30 | 24/30 |
| Multiple operators | 30/30 | 30/30 | 26/30 |
| Statement insertion | 30/30 | 30/30 | 25/30 |
| Total | 90/90 | 90/90 | 75/90 |

| Metric | RUN001 | RUN002 |
|---|---:|---:|
| Diff lines before | 20,784 | 20,784 |
| Diff lines after | 8,920 | 2,595 |
| Reduction | 57.08% | 87.51% |
| Exact intended layout | 52 | 75 |
| Independent checks | 90/90 | 90/90 |
| Exact pre-cleanup undo | 90/90 | 90/90 |

RUN002 apply elapsed time: 17.257 s including Git operations on the Windows host. This is a single measurement, not a speed benchmark. The illustrative PostCSS 8.5.3 lib/lazy-result.js fixture still recovers the intended two-line diff from 511 changed lines.

Fifteen files retain some formatting noise, especially the JS-YAML dumper and Semver CLI fixtures. These are controlled edits to real library sources in one formatter configuration, not sampled historical bug fixes or proof of universal success.

## Independent TypeScript and TSX corpus

Eighteen original typed fixtures with two Prettier configurations (32 originally, expanded to 36 with comment cases). The actual binary was exercised through Git. A separate TypeScript parser compares type and syntax tree structure, with parentheses unwrapped and JSX text checked in the emitted JavaScript AST. Acorn parses the emitted JavaScript from both versions, comparing structures rather than formatting. TypeScript scanner comment checks cover the comments present in this corpus. This is not full TypeScript type-checking or a runtime-equivalence proof.

| Dialect | Accepted | Independent checks | Exact intended layout |
|---|---:|---:|---:|
| TypeScript | 26/26 | 26/26 | 21/26 |
| TSX | 10/10 | 10/10 | 4/10 |
| Total | 36/36 | 36/36 | 25/36 |

- Changed lines: 160 to 78.
- Exact pre-cleanup undo: 36/36.
- Tests include generics, conditional and mapped types, tuples, namespaces, narrowing, satisfies, optional chaining, overloads, ambient declarations, type imports, comment directives, TSX generic arrows, attributes, fragments, text, and conditional rendering.
- The fixtures are small, controlled cases, not production TypeScript repositories. Partial cleanup and broader JSX coverage remain important limitations.

## Evidence and reproduction

RUN002: [JavaScript corpus](evidence/run002-js.json), [TypeScript corpus](evidence/run002-typescript.json), [build and artifact checksums](evidence/run002-build.json). RUN001 evidence is preserved in [windows-corpus.json](evidence/windows-corpus.json) and [build.json](evidence/build.json).

Run formatting, clippy, the test suite, and release build as described in the README. Install the exact corpus dependencies into an isolated Node environment accessible to the scripts, and run scripts/corpus.mjs and scripts/typescript-corpus.mjs with the release executable path (including .exe on Windows).

Recorded dependencies: Node 24.14.1, Acorn 8.14.0, Prettier 3.8.1, TypeScript 5.8.2, PostCSS 8.5.3, Axios 1.12.2, Lodash 4.17.21, Semver 7.5.4, JS-YAML 4.1.1, and Express 4.21.1.

## Remaining gates

- Native Linux and macOS execution and packaging. Linux x86_64 musl cross-compiles on Windows; WSL access was denied in RUN001. macOS has not been tested.
- Broader historical mixed-change corpus and independent formatter/dialect matrix, including production TypeScript and JSX/TSX.
- Filesystem fault and interruption qualification.
- Independent technical review, real-user evaluation, release/package-manager discovery and founder approval.

Manual cross-platform CI remains undispatched. No public release, tag, package upload, or paid service has been initiated.