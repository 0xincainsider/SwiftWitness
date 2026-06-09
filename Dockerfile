# ============================================================
# Stage 1: Build the Rust binary
# ============================================================
FROM rust:slim-bookworm AS builder

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /build

# Copy manifests first for dependency caching
COPY Cargo.toml Cargo.lock* ./

# Create a dummy src to prefetch dependencies
RUN mkdir -p src && \
    echo "fn main() {}" > src/main.rs && \
    cargo build --release 2>/dev/null || true

# Copy the actual source code
COPY src/ ./src/

# Update the timestamp of main.rs to ensure cargo rebuilds the binary
# and build the release binary
RUN touch src/main.rs && cargo build --release

# ============================================================
# Stage 2: Minimal runtime image
# ============================================================
FROM debian:bookworm-slim

# Install Chromium and minimal runtime dependencies
RUN apt-get update && apt-get install -y \
    chromium \
    chromium-common \
    chromium-sandbox \
    ca-certificates \
    libnss3 \
    libnspr4 \
    libatk1.0-0 \
    libatk-bridge2.0-0 \
    libcups2 \
    libdrm2 \
    libdbus-1-3 \
    libxcomposite1 \
    libxdamage1 \
    libxfixes3 \
    libxrandr2 \
    libgbm1 \
    libpango-1.0-0 \
    libcairo2 \
    libasound2 \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN groupadd -r reconshot && \
    useradd -r -g reconshot -m -d /home/reconshot -s /usr/sbin/nologin reconshot && \
    chmod 755 /home/reconshot

# Copy the binary from the builder stage
COPY --from=builder /build/target/release/reconshot /usr/local/bin/reconshot

# Create output directory with proper permissions
RUN mkdir -p /data/output && \
    chown -R reconshot:reconshot /data

# Switch to non-root user
USER reconshot
WORKDIR /data

# Default command
ENTRYPOINT ["reconshot"]
CMD ["--help"]
