#!/bin/bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --version 0.15.2 --locked
