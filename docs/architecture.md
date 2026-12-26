# ADR 001 · one installation per foundry

Accepted for milestone 1. One Cargo workspace package with separate protocol, storage, render, server, web and client modules keeps a single executable and lockfile. The render::run boundary permits replacing the renderer independently of HTTP. A worker per request trades some throughput for bounded lifetime and independent failure. A separate MCP invocation uses the HTTP client only.

```
local operator → import → isolated inspection → review
                                                ↓
                                    SQLite + private files
                                                ↓
browser → HTML + same-origin JS → Axum ← REST clients / CLI / MCP
                                  ↓
                           policy and quotas
                                  ↓ stdin
                       seccomp raster worker
                       HarfRust → Skrifa → tiny-skia
                                  ↓ PNG
                     expiring in-memory proof store
```

SQLite stores reviewed family documents, access settings, private content addresses and scoped key digests. Startup verifies file hashes and takes a sorted metadata snapshot. Keys are checked live with constant-time digest comparison. Operator TOML configures deployment and resource limits. No cross-tenant reuse or persistent proof cache. Independent origins can be combined in a future client. Global discovery, transactions, license enforcement, customer accounts, browser font delivery and remote imports are outside this protocol.

## Evidence and limitations

Area | Checked locally on x86-64 Linux | Limit
---|---|---
Import | DejaVu Sans regular/bold, Sans Mono regular, Serif regular/italic, dry run and symlink denial | Static TrueType fixtures. Static OTTO outlines accepted by parser but CFF rendering unverified. Collections rejected. Roboto Flex exercises variable faces and restricted ranges
Rendering | Latin ligatures toggled, café, Arabic joining and RTL cluster order, missing glyph warning, PNG dimensions, golden images | Explicit lines, single direction and script per line. No color font support, automatic fallback, WebP, vector export or extraction APIs
HTTP | Discovery, versions, cursor pages, filtering, quotas, expiry, timeout, invalid requests, hidden and catalog-only records, scoped authentication, revocation, path scans | Process-local rates and FIFO. Restart on metadata changes. No distributed cache
Clients | CLI PNG round trip, stdio MCP tool listing and compare with invalid tool/path rejection, headless Chromium catalog and comparison images | No external MCP host interoperability test. Browser forms need JS. Protected rendering uses the CLI or API
Tooling | Rust 1.100.1, locked debug and release builds, Make checks, Nix syntax | Container daemon unavailable locally. Nix shell and remote CI unverified

Golden references in fixtures/v1 use the locked renderer and local DejaVu 2.37 faces. Compare decoded 8-bit RGBA with mean absolute channel error below 0.25, never portable PNG byte identity. An exact comparison in the integration test only checks repeated requests on the same live process.

Local loopback sample from tests/integration.py, 20 preview POSTs, two threads, 1000 × 300 PNG, DejaVu Sans regular, 56 px, no retrieval. Initial debug run measured 18.14 proofs/s, median 108.3 ms, nearest-rank p95 117.6 ms. A release run measured 165.12 proofs/s, median 11.4 ms and p95 14.0 ms. This small warm test includes HTTP and worker creation. Results vary with host load and are not capacity estimates.

## Dependency decision

Compared Linux Cargo metadata and locked versions to RustSec advisory-db revision bc59f0e. Rejected rustybuzz and ttf-parser after unmaintained notices RUSTSEC-2026-0206 and RUSTSEC-2026-0192. HarfRust 0.16.2 and Skrifa 0.50 share read-fonts. No experimental Wasm shaping. tiny-skia rasterizes in memory. The arrayref dependency is 0.3.9, outside the affected release in RUSTSEC-2026-0260. Reviewed version ranges for matched advisories including rustls, Tokio, libsqlite3-sys and serde_json. Manual review is a snapshot, not continuous auditing.

Linux manifest licenses include permissive MIT, Apache, ISC, BSD and Zlib choices plus Unicode, bundled native components and CDLA-Permissive certificate data. Package generation collects crate license and notice files. Review bundled native notices and target-specific obligations before redistribution. Font licenses remain separate.

Next, build an independent conformance suite for clients and deployments, including a second foundry, linked policy changes and mixed-script line layout before widening supported formats.
