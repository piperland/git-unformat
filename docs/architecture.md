# Architecture and invariants

Unformat is a single Rust Git extension. Oxc provides a full JavaScript/TypeScript parse and token stream; imara-diff aligns tokens and compares the visible diff. No model or formatter runs as part of reconstruction.

1. Discover tracked dirty paths using Git. Read a regular stage-zero index blob and the current worktree bytes. Exclude non-supported file types, custom filters/encoding attributes, links and mixed line endings.
2. Parse both versions, collecting a complete non-overlapping token stream and comments. Reject parse errors or inconsistent spans. Project out eligible punctuation and normalize quote delimiters, quote escapes, and hexadecimal digit case for token alignment. Retain other escape spelling, raw comments and template/regular-expression tokens.
3. Generate conservative candidates by transplanting token spans into the index's original text. Try several alignment strategies with bounded files and tokens.
4. Reparse every candidate. Require AST content equality with the actual worktree code, equality of the significant projected token sequence and protected comment adjacency. Ordinary comments may recover original blank-line spacing; unchanged ordinary line comments may recover original inline placement. Directive-like comments retain inline/adjacent/separated attachment using conservative marker detection. Choose a candidate only if the index-to-candidate diff is smaller.
5. Preview defaults to read-only. Apply recomputes the plan, verifies observed index and bytes, journals the before and after, and uses temporary-file replacement. Undo preflights all files and declines to overwrite newer edits.

## Transaction model

The journal is per Git worktree and states are pending, applied and undone. There may be one active operation. Older journals are retained locally under history names. An OS file lock serializes cooperating Unformat processes; unrelated editors and Git commands do not participate. Undo can recover a partial operation by recognizing files already in either the before or after state. The journal is persisted before replacement starts. Each file is checked and read back. No index mutation occurs.

## Boundaries

The verifier is intentionally conservative; it is not a language semantics proof. Some valid formatting changes alter observable source strings, comment-sensitive tooling, or source locations. Custom comment directives cannot all be recognized, and intent cannot be inferred from whitespace alone. Users must review prospective changes and run project tests. Content equivalence for all formatters/languages is not claimed. Source snapshots live in Git metadata and may be sensitive.

## Platform support

The executable uses standard filesystem and Git operations on Windows, Linux and macOS. The test-and-package workflow exercises native runtimes and packaged CLI behavior. See [qualification](qualification.md) for platforms actually exercised and [distribution](distribution.md) for archive construction.
