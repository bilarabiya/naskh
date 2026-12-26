#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p build/browser build/browser-target build/browser-registry
docker run --rm -v "$PWD":/source:ro -v "$PWD/build/browser":/out -v "$PWD/build/browser-target":/target -v "$PWD/build/browser-registry":/usr/local/cargo/registry -e OWNER="$(id -u):$(id -g)" rust:1.100.1-slim-bookworm sh -eu -c '
  rustup --quiet target add wasm32-unknown-unknown
  cd /source
  RUSTFLAGS="-C target-feature=+simd128" cargo build --release --locked --quiet -p naskh-web --target wasm32-unknown-unknown --target-dir /target
  gzip -9nc /target/wasm32-unknown-unknown/release/naskh_web.wasm > /out/naskh.wasm.gz
  chown -R "$OWNER" /out /target /usr/local/cargo/registry
'
ls -l build/browser
