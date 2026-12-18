#!/bin/bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
wasm-pack build -- --locked
mkdir -p ../website/services/wasm/
cp -R pkg/. ../website/services/wasm/
