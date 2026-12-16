# syntax=docker/dockerfile:1

# --- Stage 1: Build ---
FROM rust:1-slim-bookworm AS builder

WORKDIR /app

# Cache dependency compilation
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src \
    && echo "pub fn main() {}" > src/main.rs \
    && touch src/lib.rs \
    && cargo build --release --locked \
    && rm -rf src

# Build the actual binary
COPY src ./src
RUN touch src/main.rs src/lib.rs \
    && cargo build --release --locked

# --- Stage 2: Runtime ---
FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --shell /bin/bash lazysolr

COPY --from=builder /app/target/release/lazysolr /usr/local/bin/lazysolr

USER lazysolr
WORKDIR /home/lazysolr

ENV TERM=xterm-256color \
    COLORTERM=truecolor \
    HOME=/home/lazysolr

ENTRYPOINT ["lazysolr"]
