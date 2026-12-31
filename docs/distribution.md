# Distribution

Unformat is a standalone executable. The runtime requires Git on PATH; it does not require Rust, Node.js, a formatter, or an internet connection.

## Build and package

Use Rust 1.98 or later with Git installed.

Windows:
```powershell
./scripts/package.ps1
```

Linux and macOS:
```sh
sh scripts/package.sh
```

Use the offline switch or flag when the Cargo dependencies are already cached. Unix packaging supports an explicit native-runnable target via UNFORMAT_TARGET. The scripts produce a platform-named archive and SHA-256 checksum in target/dist. They extract the package and execute actual Git preview, apply, and undo against a temporary repository.

## Install from an archive

Verify the included SHA-256 checksum, extract the archive, and put the git-unformat executable (git-unformat.exe on Windows) in a directory on PATH. Run git unformat --version to confirm discovery. No administrator privileges or global environment modifications are required by the executable.

## Release workflow

The manual **Test and package** workflow runs tests, independent controlled corpora, builds, and packaged workflow smoke tests on native Windows, Linux, and macOS runners. Linux additionally tests and packages an x86-64 musl target. Archives and individual checksums are uploaded as workflow artifacts only after their respective jobs pass.

The optional draft-release input creates a draft GitHub release only if every package job passes. It checks all artifact checksums and uses the tested source SHA. Review results, target architectures, and the draft before publishing. The workflow is intentionally manual and ordinary commits do not consume hosted runner minutes.

No package manager publication is required to install from Git or an archive. Cargo registry publication is disabled until the package name and publication are explicitly authorized.