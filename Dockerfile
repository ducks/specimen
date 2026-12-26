FROM rust:1.100-slim-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends cmake build-essential
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY clients clients
COPY docs/protocol/20261226.md docs/protocol/
COPY web web
COPY schemas/openapi.yaml schemas/
COPY examples/foundry.toml examples/
RUN cargo build --locked --release

FROM debian:bookworm-slim AS service
COPY --from=build /src/target/release/specimen /usr/local/bin/
RUN install -d -m 0700 -o 10001 -g 10001 /data
USER 10001:10001
WORKDIR /data
VOLUME ["/data"]
ENTRYPOINT ["/usr/local/bin/specimen"]
CMD ["serve","--config","/data/specimen.toml"]

FROM debian:bookworm-slim AS demo
COPY --from=build /src/target/release/specimen /usr/local/bin/
COPY fixtures/v1 /opt/demo/fixtures/v1
COPY examples/seed.sh examples/foundry.toml examples/demo.sh /opt/demo/examples/
WORKDIR /opt/demo
RUN install -d -m 0700 -o 10001 -g 10001 /data
USER 10001:10001
ENTRYPOINT ["sh","examples/demo.sh"]

FROM service AS final
