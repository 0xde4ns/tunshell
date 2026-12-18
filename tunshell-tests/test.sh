#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
# The HTTPS API and relay open separate connections to the same disposable DB.
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
export SQLITE_DB_PATH="$scratch/sessions.sqlite"
export DOMAIN_NAME=localhost
# Build first, so dependency downloads can use a configured build proxy.
cargo test --locked -p tunshell-tests --no-run
unset HTTP_PROXY HTTPS_PROXY ALL_PROXY http_proxy https_proxy all_proxy
cargo test --locked --offline -p tunshell-tests -- "$@"
