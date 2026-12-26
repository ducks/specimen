#!/bin/sh
set -eu
bin=${BIN:-target/debug/specimen}
cfg=${CONFIG:-.private-demo/specimen.toml}
mkdir -p "$(dirname "$cfg")"
test -e "$cfg" || "$bin" init --config "$cfg"
seed() { "$bin" import --yes --config "$cfg" "$@" >/dev/null; }
d=fixtures/v1
seed "$d/sans.json" "$d/DejaVuSans.ttf" "$d/DejaVuSans-Bold.ttf"
seed "$d/serif.json" "$d/DejaVuSerif.ttf" "$d/DejaVuSerif-Italic.ttf"
seed "$d/mono.json" "$d/DejaVuSansMono.ttf"
for family in abrilfatface bebasneue bungee cardo dmserifdisplay pacifico spacemono; do
  seed "$d/gallery/$family/family.json" "$d/gallery/$family/face.ttf"
done
seed "$d/flex/family.json" "$d/flex/face.ttf"
