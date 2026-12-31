#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked "$@"
version=$(target/release/git-unformat --version | awk '{print $2}')
platform=$(rustc -vV | sed -n 's/^host: //p')
name="git-unformat-$version-$platform"
mkdir -p "target/dist/$name"
cp target/release/git-unformat LICENSE README.md "target/dist/$name/"
chmod +x "target/dist/$name/git-unformat"
tar -czf "target/dist/$name.tar.gz" -C target/dist "$name"
(cd target/dist && (sha256sum "$name.tar.gz" 2>/dev/null || shasum -a 256 "$name.tar.gz") > "$name.tar.gz.sha256")
smoke=$(mktemp -d)
trap 'rm -r -- "$smoke"' EXIT
tar -xzf "target/dist/$name.tar.gz" -C "$smoke"
actual=$(PATH="$smoke/$name:$PATH" git unformat --version)
test "$actual" = "git-unformat $version"
printf '%s\n' "$actual"
cat "target/dist/$name.tar.gz.sha256"
