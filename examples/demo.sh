#!/bin/sh
set -eu
export BIN=/usr/local/bin/specimen CONFIG=/data/specimen.toml
if [ ! -e /data/seeded ]; then
  sed 's/^listen=.*/listen="0.0.0.0:47391"/' examples/foundry.toml > "$CONFIG"
  sh examples/seed.sh
  touch /data/seeded
fi
exec "$BIN" serve --config "$CONFIG"
