# syntax=docker/dockerfile:1.7

FROM rust:1.100-bookworm AS build
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --locked --release && rm -rf src

COPY src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    touch src/main.rs && cargo build --locked --release && cp target/release/commerce-inventory /usr/local/bin/commerce-inventory

FROM debian:bookworm-slim
RUN apt-get update && apt-get upgrade -y --no-install-recommends \
  && apt-get install -y --no-install-recommends ca-certificates \
  && rm -rf /var/lib/apt/lists/* \
  && useradd -r -u 1001 -m mstack \
  && mkdir -p /data /app/skills /app/web && chown -R mstack:mstack /data /app
COPY --from=build /usr/local/bin/commerce-inventory /usr/local/bin/commerce-inventory
COPY --chown=mstack:mstack skills /app/skills
USER mstack
WORKDIR /app
ENV HOST=0.0.0.0 PORT=3080 MSTACK_DATA_DIR=/data MSTACK_SKILLS_DIR=/app/skills MSTACK_WEB_DIR=/app/web
EXPOSE 3080
CMD ["commerce-inventory"]
