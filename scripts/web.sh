#!/usr/bin/env sh
# Gera o site em dist/. Precisa de: rustup target add wasm32-unknown-unknown e wasm-bindgen-cli.
set -eu
cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir dist target/wasm32-unknown-unknown/release/bolada.wasm
cp web/index.html dist/
