#!/bin/bash
# The Jellyfin plugin's own recordings taken against 12.4 by the lemonfiber it is proved with.
set -u
cd "$1" || exit 1
lemonfiber=$2
"${lemonfiber}" plugin record . --check --adapter jellyfin-adapter:pr 2>&1 | tail -150
echo "=== taken anew"
"${lemonfiber}" plugin record . --adapter jellyfin-adapter:pr 2>&1 | tail -60
git status --short
git --no-pager diff -U2 -- . ':!plugin.toml' | cut -c1-600
