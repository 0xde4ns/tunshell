# Dependency modernization

Work starts from master commit `4a21e166`; the integration branch is `dev`.

- Rust 1.100.1, edition 2024 and workspace resolver 3. A single committed
  Cargo lockfile covers the client, relay, shared protocol and integration tests.
- Tokio 1, tokio-util 0.7, Rustls 0.23, Ring 0.17 and current WebSocket
  libraries. Warp 0.4 still serves the original routes; HTTPS uses the
  Rustls/Hyper listener. PTY uses portable-pty 0.9; SQLite uses Rusqlite 0.44.
  Existing SQLite timestamps stay readable and preserve their previous format.
- The session framing and encryption protocol are unchanged. TLS always
  verifies the certificate chain and relay identity. Supplying a private CA
  requires an explicit trusted anchor; the legacy verification-disable option
  now fails closed instead of bypassing verification.
- `remote-pty` is pinned to `d63d9228a3df7e64dfbb925cb504853940a97f97`.
  The upstream change from the previous revision is confined to CI. Its
  `bincode` and `bincode_derive` remain `2.0.0-rc.1`: the upstream implementation
  does not compile against the stable `Decode<Context>` API. Do not update the
  pair without migrating upstream and validating both ends of its protocol.
  RustSec marks bincode as unmaintained (RUSTSEC-2025-0141); this is a disclosed
  residual dependency, not an ignored vulnerability.
- Next.js 16, React 19, TypeScript 7, and the maintained scoped xterm packages
  replace old browser dependencies. Static export contains the built WASM.
- CI uses locked dependencies and no longer ignores failed release test steps.
  Website deployment remains disabled. No deployment is needed for validation.

## Local validation

```sh
cargo test --locked -p tunshell-shared
cargo test --locked -p tunshell-client
(cd tunshell-server && bash test.sh -- --test-threads=1)
bash tunshell-tests/test.sh --test-threads=1
bash tunshell-client/build/compile-wasm.sh
npm --prefix website ci
npm --prefix website run typecheck
npm --prefix website run export
cargo audit
cargo deny --locked check advisories
npm --prefix website audit
```

The local integration script binds to loopback and creates ephemeral certificates
and a disposable SQLite database. It must not be pointed at a public relay. Two external
relay tests are opt-in and excluded from the ordinary client suite. The two
Rust test groups must run separately because the integration crate selects the
client's test terminal via a Cargo feature.

## Direct TCP caveat

Eight isolated direct-mode trials on the upgraded build had five successes and
three authentication failures. The baseline and upgraded implementations both
race an outbound socket against accepting an inbound one and keep the first;
removing that race without narrowing existing asymmetric connectivity or
changing mixed-version behavior is a separate protocol task. The explicit
direct-mode regression is retained, not counted as a passing required check:

```sh
bash tunshell-tests/test.sh encrypted_direct --ignored --test-threads=1
```

The required suite validates authenticated TLS, encrypted raw-TLS relay and the
encrypted WebSocket fallback. Keep those gates enabled.
