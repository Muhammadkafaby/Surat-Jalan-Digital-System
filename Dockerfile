# syntax=docker/dockerfile:1
# Build: cargo build --release ; runtime ships Chromium for PDF export.
FROM rust:1-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
# sqlx::migrate!("./migrations") embeds migrations at compile time.
COPY migrations ./migrations
RUN cargo build --release --locked

FROM debian:bookworm-slim
# chromium = headless PDF printer; ca-certificates for outbound TLS.
RUN apt-get update \
 && apt-get install -y --no-install-recommends chromium ca-certificates \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/surat_jalan /usr/local/bin/surat_jalan
COPY templates ./templates
COPY static ./static
COPY prisma-migrations ./prisma-migrations
ENV CHROME_PATH=/usr/bin/chromium
ENV BIND_ADDR=0.0.0.0:3000
EXPOSE 3000
CMD ["surat_jalan"]
