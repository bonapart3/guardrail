# API Gateway Dockerfile
FROM rust:slim-bookworm AS builder

WORKDIR /app

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

# Simple copy of everything to avoid caching trick edge cases
COPY . .

RUN cargo build --release --bin api-gateway

FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update && apt-get install -y ca-certificates libssl3 && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 guardrail \
    && useradd --system --uid 10001 --gid 10001 guardrail
COPY --from=builder --chown=10001:10001 /app/target/release/api-gateway /app/
USER 10001:10001
EXPOSE 3000
CMD ["/app/api-gateway"]
