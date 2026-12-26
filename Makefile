VERSION = $(word 2,$(shell target/release/specimen --version))

.PHONY: fmt lint test build check dev release package schema
fmt:
	cargo fmt --all
lint:
	cargo fmt --all --check
	cargo clippy --locked --all-targets -- -D warnings
build:
	cargo build --locked
schema: build
	target/debug/specimen schema
test: build
	cargo test --locked
	python3 tests/integration.py
check: lint test schema
dev: build
	CONFIG=.private-demo/specimen.toml BIN=target/debug/specimen sh examples/seed.sh
	target/debug/specimen serve --config .private-demo/specimen.toml
release:
	cargo build --release --locked
package: release
	mkdir -p dist
	python3 tests/notices.py > dist/THIRD-PARTY.txt
	tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner --mode='u+rwX,go+rX,go-w' -cf dist/specimen-$(VERSION)-linux.tar README.md LICENSE SECURITY.md CONTRIBUTING.md docs/protocol/*.md docs/*.md schemas/*.json schemas/openapi.yaml fixtures/v1/gallery/*/OFL.txt fixtures/v1/gallery/*/face.ttf fixtures/v1/gallery/*/family.json fixtures/v1/DejaVuSans-Bold.ttf fixtures/v1/DejaVuSans.ttf fixtures/v1/DejaVuSansMono.ttf fixtures/v1/DejaVuSerif-Italic.ttf fixtures/v1/DejaVuSerif.ttf fixtures/v1/LICENSE fixtures/v1/arabic.png fixtures/v1/latin.png fixtures/v1/mono.json fixtures/v1/sans.json fixtures/v1/serif.json examples/foundry.toml examples/seed.sh Cargo.lock Cargo.toml src/*.rs web/style.css web/app.js Makefile tests/*.py Dockerfile .dockerignore .gitignore flake.nix flake.lock package.nix fixtures/v1/flex/face.ttf fixtures/v1/flex/family.json fixtures/v1/flex/OFL.txt examples/pairings.py examples/demo.sh compose.yaml clients/*.py clients/*.ts clients/element/index.js clients/element/package.json clients/element/LICENSE clients/element/README.md -C dist THIRD-PARTY.txt -C ../target/release specimen
	gzip -nf dist/specimen-$(VERSION)-linux.tar
	cd dist && sha256sum *.tar.gz > SHA256SUMS
