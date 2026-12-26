# First catalog

For a disposable demo run docker compose up --build and visit http://127.0.0.1:47391. The demo seeds a dedicated named volume once. Keep production data separate. With older Buildx versions run docker build --target demo -t specimen-demo . then docker compose up --no-build.

For an empty foundry run make build and put target/debug on PATH. Work in a private directory and run

    specimen setup
    specimen draft book --out book.json Book.ttf Italic.ttf

Supply an HTTPS website and accept the local defaults for a first run. The draft uses file order for style IDs. Review the metadata, fill in provenance, license and license_url, and confirm that the license allows rendering. Then run

    specimen import book.json Book.ttf Italic.ttf
    specimen admin
    specimen doctor
    specimen serve

Use admin in a trusted terminal to review the record, choose access and confirm changes. It edits the database. Mirror edits in your source manifest before reimporting. Restart the service after edits. Doctor checks private storage, database integrity and each published style in the isolated renderer. It does not test DNS or TLS.

Build the empty service with docker build -t specimen:local . or use the SHA-tagged image from the Publish service image workflow after it runs. The workflow runs manually or on image-* tags and pushes ghcr.io/OWNER/REPO:sha-COMMIT. The service runs as UID 10001. Mount a writable /data owned by that UID, put specimen.toml there, listen on 0.0.0.0:47391 inside the container, and publish only to loopback behind a trusted HTTPS proxy. See SECURITY.md for proxy policy.
