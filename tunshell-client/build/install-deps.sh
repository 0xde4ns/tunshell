#!/bin/bash
set -euo pipefail

# rust-toolchain.toml selects the same toolchain used by the repository.
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
rustup show active-toolchain
cargo install cross --version 0.2.5 --locked
