#!/bin/sh
# Installs system packages in a CI job, from an archive when there is one:
# unpacking takes about a second, apt or brew about a minute.
#
#     sh scripts/ci/packages.sh <archive> <package>...
#
# Without <archive>, installs the packages and writes every file they added
# to it, for actions/cache. The cache key must name the runner image: the
# archive holds only what that image lacks. Only for CI runners.
set -eu
archive=$1
shift

if [ "$(uname -s)" = Darwin ]; then
    root=/opt/homebrew
    # clang runs without LLVM's own static libraries (about 1 GB).
    list() { find "$root" \( -type f -o -type l \) ! -path '*/.git/*' ! -path '*/Cellar/llvm/*/lib/*.a' ! -path "$root/var/*" | sort; }
    install() { brew install "$@"; }
    as_root=
    refresh=:
else
    list() { dpkg-query -W -f '${Package}:${Architecture} ${Version}\n' | sort; }
    install() {
        # No manual pages index, no fsync per file: the VM is thrown away.
        sudo rm -f /var/lib/man-db/auto-update
        sudo apt-get update -qq
        sudo env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
            --no-install-recommends -o Dpkg::Options::=--force-unsafe-io "$@"
    }
    as_root=sudo
    refresh='sudo ldconfig'
fi

if [ -f "$archive" ]; then
    zstd -dc "$archive" | $as_root tar -xf - -C /
    $refresh
    exit 0
fi

tmp=$(mktemp -d)
list > "$tmp/before"
install "$@"
list > "$tmp/after"
comm -13 "$tmp/before" "$tmp/after" > "$tmp/new"
if [ "$(uname -s)" = Darwin ]; then
    mv "$tmp/new" "$tmp/files"
else
    cut -d' ' -f1 "$tmp/new" | xargs dpkg -L | sort -u | while read -r f; do
        if [ -L "$f" ] || [ -f "$f" ]; then echo "$f"; fi
    done > "$tmp/files"
    # Links that the packages' install scripts made.
    find /etc/alternatives -type l -newer "$tmp/before" >> "$tmp/files"
    find /usr/bin -type l -lname '/etc/alternatives/*' -newer "$tmp/before" >> "$tmp/files"
fi
mkdir -p "$(dirname "$archive")"
$as_root tar -cf - -T "$tmp/files" | zstd -q -3 -T0 -o "$archive.part"
mv "$archive.part" "$archive"
rm -rf "$tmp"
