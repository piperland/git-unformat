# Launch plan

Unformat's launch should demonstrate a real transformation and make trying it almost effortless.

## Repository

- Name: git-unformat
- Description: Undo accidental code formatting while preserving the fix.
- Search terms: undo formatting, revert Prettier formatting, remove formatting changes from git diff, clean AI coding agent diffs.
- README opening: command, before and after, how to install, safety constraints and support.

## Candidate announcement

Show HN: Unformat – undo accidental formatting while keeping your code changes

A single operator edit in a real PostCSS source file became 511 changed lines after formatting. Unformat recovered the original layout with the operator change intact, yielding two changed lines. It runs locally as a Git subcommand and previews changes by default, with verified apply and undo.

The recorded demo must be made from a reproducible candidate. State the experiment was controlled. Do not claim all edits are recovered exactly.

## Distribution

- GitHub Releases with platform-specific checksummed packages after acceptance.
- Cargo package, Homebrew tap and WinGet if the names and package requirements are verified.
- X demo post and Show HN, with a link to reproducible evidence and a minimal installation command.
- Optional coding-agent skill which runs the read-only preview and reports candidate changes. Enable apply only on explicit user intent.

These are planned channels. Do not publish packages, make the repository public, post to social media, or dispatch paid CI before founder authorization. No telemetry or cloud infrastructure.

## Success criteria

The first users should be able to install, preview, apply, undo and reproduce the demo without setup friction. Collect voluntary issues and feedback about real mixed diffs and whether people return to use it. Measure verified cleanup success and unintended changes on a broader real corpus; avoid unsubstantiated viral or reliability claims.
