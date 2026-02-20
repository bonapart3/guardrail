# API Gateway Dockerfile
FROM rust:slim-bookworm AS builder

WORKDIR /app

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

# Simple copy of everything to avoid caching trick edge cases
COPY . .

RUN cargo build --release --bin api-gateway

FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update && apt-get install -y ca-certificates libssl3 && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/api-gateway /app/
EXPOSE 3000
CMD ["/app/api-gateway"]
