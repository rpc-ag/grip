FROM rust:1-slim-bookworm AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY tests ./tests
COPY ui/dist ./ui/dist

RUN cargo build --release --bin grip-edge

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/grip-edge /usr/local/bin/grip-edge

ENV GRIP_EDGE_LISTEN_ADDR=0.0.0.0:8787
EXPOSE 8787

ENTRYPOINT ["/usr/local/bin/grip-edge"]
