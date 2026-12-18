# Tunshell website

Use Node.js 26 (the release workflow's version) and generate the browser bindings from the repository root before building:

```sh
./tunshell-client/build/compile-wasm.sh
cd website
npm ci
npm run typecheck
npm run export
```

The export is self-contained in `out/`: it includes the static routes and the matching browser WASM under `wasm/`. Serve `out/` as static files; `go`, `term` and `404` are extensionless HTML to match the existing object-store routes.

Next.js uses the TypeScript 7 CLI for build-time checking because the package no longer provides the legacy TypeScript JavaScript compiler API.
