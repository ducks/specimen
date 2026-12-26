FROM rust:slim-bookworm AS build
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

FROM debian:bookworm-slim
COPY --from=build /src/target/release/specimen /usr/local/bin/
RUN install -d -m 0700 -o 10001 -g 10001 /data
USER 10001:10001
WORKDIR /data
VOLUME ["/data"]
ENTRYPOINT ["/usr/local/bin/specimen"]
CMD ["serve","--config","/data/specimen.toml"]
