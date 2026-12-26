# Specimen

A foundry can publish a searchable type catalog and let a designer compare custom text without sending font files to the browser. Each installation controls metadata, private files, rendering and links to its own licensing flow. This repository proposes protocol 20261226 and implements it on Linux.

The gallery includes unmodified Google Fonts files under the SIL Open Font License. Each directory under fixtures/v1/gallery contains a license notice and provenance. Set pairs in your TOML to a list of [headline, companion] family IDs. Only public pairs appear.
Try the [MCP pairing demo](docs/pairings.md) to compare three type directions for a real brief.
Start a [Compose demo or interactive setup](docs/hosting.md).
See docs/clients.md for /spec, client examples, the web component and conformance checks.

## Run a foundry

### Nix

On x86_64-linux or aarch64-linux with flakes enabled, run these commands in the checkout.

```sh
nix build
./result/bin/specimen --version
nix run . -- --help
```

To run the demo, seed the local catalog once and start the server.

```sh
BIN=./result/bin/specimen sh examples/seed.sh
nix run . -- --config .private-demo/specimen.toml serve
```

The flake locks nixpkgs in flake.lock. Other Nix projects can use `pkgs.callPackage ./package.nix { }` with their own package set. Use a Git checkout or a clean source archive so private data stays out of the Nix store.

### Cargo

Use stable Rust with Cargo, a C compiler, CMake, GNU Make, Python 3, Linux seccomp and mounted procfs. The optional development shell is available with `nix develop`. From the repository root run

```sh
make dev
```

Open http://127.0.0.1:47391 and choose a family or Compare. Open /docs for the live API guide and OpenAPI download. JavaScript enables filtering and proof forms. The server renders HTML and PNGs. Demo startup replaces the demo records in .private-demo, leaving the separate default specimen.toml untouched. Use the exact configured origin, including the port. Change both origin and listen in .private-demo/specimen.toml if the port is occupied.

In another terminal try

```sh
s=target/debug/specimen
o=http://127.0.0.1:47391
"$s" discover "$o"
"$s" search "$o" --query sans
"$s" inspect "$o" sans
printf 'Office · café' | "$s" preview "$o" sans regular --out proof.png
"$s" mcp "$o"
```

The last command starts an optional stdio MCP adapter. Configure a client with the absolute executable path and arguments `["mcp","http://127.0.0.1:47391"]`. Each process trusts exactly one operator-selected origin. It returns JSON text with private proof links. No MCP image negotiation is assumed.

## Publish your own catalog

1. Run `make build`, then `target/debug/specimen init --config /srv/type/specimen.toml` in an existing operator-controlled directory. Replace the demo name, website, origin, listen address and limits. Set storage to a dedicated private directory outside Git and web roots. Relative paths resolve beside the configuration. The parent must exist. Existing storage must be mode 0700. Use a different directory per foundry.
2. Copy fixtures/v1/sans.json outside this repository. Declare only reviewed metadata. Set access to disabled until approved. Supply one authorized static or variable face per style, in manifest order. Omit purchase_url if inapplicable. Change revision whenever files or public metadata change. Keep external evidence of licensing. File metadata alone cannot establish permission.
3. For a variable face, copy the approved four-character axis tags, bounds, defaults and named presets into the style as in fixtures/v1/flex/family.json. Omitted axes stay at font defaults. Use dry run with an empty axes list to see the extracted ranges and instances.
4. Review each extracted name, version and glyph count against the proposed record. With a two-style manifest run

```sh
s=target/debug/specimen
cfg=/srv/type/specimen.toml
"$s" --config "$cfg" import /srv/type/family.json /srv/type/Book.ttf /srv/type/Bold.ttf --dry-run
# After review, set the intended access in family.json and confirm interactively.
"$s" --config "$cfg" import /srv/type/family.json /srv/type/Book.ttf /srv/type/Bold.ttf
"$s" --config "$cfg" validate
"$s" --config "$cfg" serve
```

Import replaces the full family with the same ID. Dry run initializes storage but publishes nothing. Only use --yes for preapproved manifests. Restart after catalog, policy or configuration changes. To withdraw a family stop the server, reimport with disabled access, then restart. Old private files remain for manual retention management. Key changes take effect on the next request.

Access | Listed | Rendering
---|---|---
disabled | No | Denied
catalog | Yes | Denied
authenticated | Yes | Family-scoped or wildcard key
public | Yes | Constrained anonymous or keyed requests

Use `specimen issue FAMILY_ID` or `specimen issue '*'` with the same --config. Save the single printed secret in a secret manager and supply SPECIMEN_KEY only to a client intended for that origin. Use `specimen revoke KEY_ID` with the part preceding the dot. Protect process environments. The service needs no client key. No browser login or HTTP administration is provided.

## Rate limits behind Caddy

Use the socket address directly for standalone installations. For a single Caddy
instance on loopback, set `trusted_proxy = "127.0.0.1"` at the top level of the
TOML file, before [limits]. Bind the app to loopback. Have Caddy overwrite the
client address using the direct TCP peer.

```caddyfile
reverse_proxy 127.0.0.1:47391 {
    header_up X-Specimen-Client-IP {http.request.remote.host}
}
```

This assumes visitors connect directly to Caddy. If a CDN sits in front, the
address will be the CDN's. Keep untrusted clients away from the backend.
The [limits] settings per_minute, key_per_minute, reads_per_minute and
global_per_minute control anonymous renders, authenticated renders, reads
and total renders respectively. See /docs for the running values.

## Operations

Software releases use DateVer with the UTC release date and a project-specific Cargo mapping
`YYYYMMDD.0.N`. The first release each day uses N = 0. Increment N for each
additional release that day. Cargo.toml supplies the CLI, MCP server and
archive version. The protocol has its own compatibility version, currently 20261226.

Run make check for formatting, Clippy, unit, integration and load tests plus schema regeneration. make package produces a Linux release archive and checksum in dist using GNU tar and gzip. The archive includes source and locked dependency notices. For an unpacked bundle run `BIN=./specimen sh examples/seed.sh` then `./specimen serve --config .private-demo/specimen.toml`.

For Docker, build with `docker build -t specimen .`. Mount a preconfigured data directory owned by UID 10001, mode 0700, containing specimen.toml and its private catalog. Set listen to 0.0.0.0:47391 and use the real external origin. Example behind a local proxy

```sh
docker run --rm --cap-drop ALL --security-opt no-new-privileges \
  -p 127.0.0.1:47391:47391 -v /srv/type:/data specimen
```

Read SECURITY.md before public deployment. See docs/protocol/20261226.md, schemas/openapi.yaml and docs/architecture.md for the contract, verification matrix and tradeoffs. Code, schemas and documentation use MIT. DejaVu 2.37 fixtures come from the local ttf-dejavu package and retain independent terms in fixtures/v1/LICENSE. Credits include Bitstream, Tavmjong Bah and the DejaVu contributors. Demo links go to the project. The demo offers no purchase flow.
