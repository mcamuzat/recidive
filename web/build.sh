#!/bin/sh
# Construit la version web dans web/pkg, puis :
#   python3 -m http.server -d web 8080   et ouvrir http://localhost:8080
set -e
cd "$(dirname "$0")/.."
cargo build --profile web --target wasm32-unknown-unknown --bin recidive
wasm-bindgen --target web --no-typescript --out-dir web/pkg \
    target/wasm32-unknown-unknown/web/recidive.wasm
# wasm-opt est facultatif : s'il manque ou ne lit pas ce wasm (version trop
# ancienne), on garde la sortie de wasm-bindgen telle quelle.
if command -v wasm-opt >/dev/null; then
    if wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int \
        web/pkg/recidive_bg.wasm -o web/pkg/opt.wasm; then
        mv web/pkg/opt.wasm web/pkg/recidive_bg.wasm
    else
        rm -f web/pkg/opt.wasm
        echo "wasm-opt a échoué : wasm non optimisé" >&2
    fi
fi
ls -lh web/pkg/recidive_bg.wasm
