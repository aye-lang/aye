#!/bin/sh
# Packages image and tensor as one archive each, for a URL dependency in
# `aye.toml` (.github/workflows/release.yml):
#
#     sh scripts/release/kit-archives.sh <aye binary> <output directory>
#
# writes aye-kit-<package>-<version>.tar.gz, with the package's directory on
# top. scripts/release/kit-url-smoke.py builds a program with them.
set -eu

[ "$#" -eq 2 ] || { echo "usage: $0 <aye binary> <output directory>" >&2; exit 2; }
root=$(cd "$(dirname "$0")/../.." && pwd)
version=$("$1" --version | sed -n 's/^aye \([^ ]*\).*/\1/p')
[ -n "$version" ] || { echo "cannot determine the compiler version" >&2; exit 1; }
mkdir -p "$2"
out=$(cd "$2" && pwd)
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

# The files git tracks, as in package.sh.
git -C "$root/kit" ls-files -z -- image tensor > "$stage/files"
tar -cf "$stage/files.tar" -C "$root/kit" --null -T "$stage/files"
tar -xf "$stage/files.tar" -C "$stage"
for package in image tensor; do
    cp "$root/LICENSE-MIT" "$root/LICENSE-APACHE" "$stage/$package/"
    tar -czf "$out/aye-kit-$package-$version.tar.gz" -C "$stage" "$package"
done
