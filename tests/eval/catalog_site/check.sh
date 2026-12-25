#!/bin/sh
set -eu
task=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
exec python3 "$task/check.py" "$@"
