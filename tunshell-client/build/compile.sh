#!/bin/bash
set -euo pipefail

if [[ $# != 2 || -z "$1" || -z "$2" ]]; then
   echo "usage: compile.sh [target] [output path]" >&2
   exit 2
fi

target="$1"
mkdir -p "$(dirname "$2")"
output="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"
cd "$(dirname "${BASH_SOURCE[0]}")/../.."

echo "Compiling tunshell-client for $target..."
rustup target add "$target"

if [[ "${RUN_TESTS:-false}" == true ]]; then
   cross test --locked -p tunshell-client --target "$target"
fi

# Strip at link time using the compiler's target tooling, not floating Docker image tags.
export CARGO_PROFILE_RELEASE_STRIP=symbols
cross build --locked -p tunshell-client --release --target "$target"
binary=client
if [[ "$target" == *-windows-* ]]; then
   binary=client.exe
fi
cp "${CARGO_TARGET_DIR:-target}/$target/release/$binary" "$output"
echo "Binary saved to: $output"
