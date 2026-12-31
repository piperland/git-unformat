#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")/.."
if [ -n "${UNFORMAT_TARGET:-}" ]; then
    platform="$UNFORMAT_TARGET"
    cargo build --release --locked --target "$platform" "$@"
    binary="target/$platform/release/git-unformat"
else
    cargo build --release --locked "$@"
    platform=$(rustc -vV | sed -n 's/^host: //p')
    binary=target/release/git-unformat
fi
version=$("$binary" --version | awk '{print $2}')
name="git-unformat-$version-$platform"
mkdir -p "target/dist/$name"
cp "$binary" LICENSE README.md "target/dist/$name/"
chmod +x "target/dist/$name/git-unformat"
tar -czf "target/dist/$name.tar.gz" -C target/dist "$name"
(cd target/dist && (sha256sum "$name.tar.gz" 2>/dev/null || shasum -a 256 "$name.tar.gz") > "$name.tar.gz.sha256")
smoke=$(mktemp -d)
trap 'rm -r -- "$smoke"' EXIT
tar -xzf "target/dist/$name.tar.gz" -C "$smoke"
actual=$(PATH="$smoke/$name:$PATH" git unformat --version)
test "$actual" = "git-unformat $version"
repo="$smoke/fixture"
mkdir "$repo"
git -C "$repo" init -q -b main
git -C "$repo" config user.name Fixture
git -C "$repo" config user.email fixture@example.invalid
git -C "$repo" config commit.gpgsign false
git -C "$repo" config core.autocrlf false
git -C "$repo" config core.fsmonitor false
git -C "$repo" config core.hooksPath .git/hooks
printf 'function f(x) {\n  return x < 3;\n}\n' > "$repo/source.js"
git -C "$repo" add source.js
git -C "$repo" commit -qm fixture
printf 'function f( x ) {\n    return x <= 3\n}\n\n' > "$smoke/mixed.js"
printf 'function f(x) {\n  return x <= 3;\n}\n' > "$smoke/expected.js"
cp "$smoke/mixed.js" "$repo/source.js"
PATH="$smoke/$name:$PATH" git -C "$repo" unformat --diff >/dev/null
cmp "$smoke/mixed.js" "$repo/source.js"
PATH="$smoke/$name:$PATH" git -C "$repo" unformat --apply >/dev/null
cmp "$smoke/expected.js" "$repo/source.js"
PATH="$smoke/$name:$PATH" git -C "$repo" unformat --undo >/dev/null
cmp "$smoke/mixed.js" "$repo/source.js"
printf '%s\n' "$actual"
printf '%s\n' "Packaged preview, apply and undo passed."
cat "target/dist/$name.tar.gz.sha256"
