# syntax=docker/dockerfile:1.7
FROM node:26.15.1-slim AS web
RUN npm install -g pnpm@12.18.0
WORKDIR /web
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY web ./
RUN pnpm build

FROM rust:1.101-bookworm AS build
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --locked --release && rm -rf src

COPY src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    touch src/main.rs && cargo build --locked --release && cp target/release/commerce-pim /usr/local/bin/commerce-pim

FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
COPY --from=build /usr/local/bin/commerce-pim /usr/local/bin/commerce-pim
COPY --from=web /web/dist /app/web
COPY --chown=nonroot:nonroot skills /app/skills
WORKDIR /app
ENV HOST=0.0.0.0 PORT=3080 MSTACK_SKILLS_DIR=/app/skills MSTACK_WEB_DIR=/app/web
EXPOSE 3080
CMD ["commerce-pim"]
