#!/bin/sh
# Rassemble la version web construite (web/build.sh) dans target/itch/, avec
# seulement ce que le navigateur charge, et en fait target/recidive-web.zip :
# le fichier à déposer sur itch.io (type HTML, joué dans le navigateur).
set -e
cd "$(dirname "$0")/.."
out=target/itch
rm -rf "$out" target/recidive-web.zip
mkdir -p "$out/pkg"
cp web/index.html web/synth.js "$out/"
cp web/pkg/recidive.js web/pkg/recidive_bg.wasm web/pkg/synth.wasm "$out/pkg/"
(cd "$out" && zip -qr ../recidive-web.zip .)
ls -lh target/recidive-web.zip
