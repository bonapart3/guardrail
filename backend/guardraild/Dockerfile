FROM rust:1.76 as builder
WORKDIR /app
COPY . .
# Build only the guardraild binary
RUN cargo build --release -p guardraild

FROM debian:bookworm-slim
WORKDIR /app
# Install runtime dependencies (e.g. ssl)
RUN apt-get update && apt-get install -y libssl-dev ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/guardraild /usr/local/bin/guardraild
COPY --from=builder /app/backend/guardraild/static /app/backend/guardraild/static
ENV PORT=3005
CMD ["guardraild"]
