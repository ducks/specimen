# Contributing

Run make fmt and make check on Linux before submitting. Keep Cargo.lock and schemas in sync. Document protocol changes, new limits and errors in docs/protocol/20261226.md and schemas/openapi.yaml. Add denial cases alongside success cases. Use synthetic text and openly redistributable fixtures with complete notices. Never commit private catalogs, keys, proof links or commercial fonts.

For intentional raster changes only, run UPDATE_GOLDEN=1 cargo test --locked golden on the reference environment, inspect both PNGs and explain the differences. Recheck with the variable unset. Run make package, inspect notices and verify dist/SHA256SUMS before release.
