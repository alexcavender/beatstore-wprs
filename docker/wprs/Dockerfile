# syntax=docker/dockerfile:1
# Multi-stage Docker build for WPRS (Rust WordPress) + BeatStore UI Theme + BeatStore WPRS plugin.

FROM rust:1-bookworm AS builder

ARG WPRS_VERSION=1.0.0
ARG WPRS_FEATURES="sqlite,cli"

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl python3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /src

# Download pinned WPRS source release once (cached layer)
RUN curl -fsSL "https://github.com/cullenwebber/wprs/archive/refs/tags/v${WPRS_VERSION}.tar.gz" -o /tmp/wprs.tar.gz \
    && tar -xzf /tmp/wprs.tar.gz --strip-components=1 -C /src \
    && rm -f /tmp/wprs.tar.gz

# Patch WPRS workspace BEFORE copying theme/plugin source so core crates stay cached across theme edits
COPY docker/wprs/wire-extensions.py /tmp/wire-extensions.py
RUN python3 /tmp/wire-extensions.py /src

# Copy our native Rust BeatStore plugin and theme
COPY wp-content/plugins/beatstore-wprs /src/wp-content/plugins/beatstore-wprs
COPY wp-content/themes/uithemebeatstore-rs /src/wp-content/themes/uithemebeatstore-rs

ENV CARGO_PROFILE_RELEASE_LTO=false \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16

# Build native WPRS binary with BeatStore plugin + theme compiled in
# Default CARGO_PROFILE=dev gives ~4-8s incremental rebuilds for local theme/plugin iteration.
# Pass `--build-arg CARGO_PROFILE=release` for an optimized production binary.
ARG CARGO_PROFILE=dev
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/target \
    set -eu; \
    if [ "${CARGO_PROFILE}" = "release" ]; then \
      CARGO_INCREMENTAL=0 cargo build --release --no-default-features --features "${WPRS_FEATURES}" -p wprs --bin wprs; \
      BIN_PATH="/src/target/release/wprs"; \
    else \
      cargo build --no-default-features --features "${WPRS_FEATURES}" -p wprs --bin wprs; \
      BIN_PATH="/src/target/debug/wprs"; \
    fi; \
    mkdir -p /srv/bin /srv/stage/wp-content; \
    cp "${BIN_PATH}" /srv/bin/wprs; \
    if [ "${CARGO_PROFILE}" = "release" ]; then strip /srv/bin/wprs; fi; \
    cp -R /src/assets/. /srv/stage/; \
    cp -R /src/wp-content/. /srv/stage/wp-content/; \
    find /srv/stage/wp-content \( -name 'Cargo.toml' -o -name 'Cargo.lock' -o -name '*.rs' \) -delete; \
    find /srv/stage/wp-content -type d \( -name 'src' -o -name 'target' -o -name 'tests' -o -name 'uploads' -o -name 'cache' -o -name 'languages' -o -name 'database' \) -prune -exec rm -rf {} +

FROM ubuntu:24.04 AS runtime

ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 1001 wprs \
    && useradd --system --uid 1001 --gid wprs --home-dir /srv/wprs --shell /usr/sbin/nologin wprs

WORKDIR /srv/wprs

COPY --from=builder /srv/bin/wprs /usr/local/bin/wprs
COPY --from=builder /src/LICENSE /srv/wprs/LICENSE
COPY --from=builder /src/NOTICE /srv/wprs/NOTICE
COPY --from=builder /srv/stage/ /srv/wprs/
COPY docker/wprs/wprs.toml /srv/wprs/wprs.toml
COPY docker/wprs/entrypoint.sh /usr/local/bin/beatstore-wprs-entrypoint.sh

RUN chmod 0755 /usr/local/bin/wprs /usr/local/bin/beatstore-wprs-entrypoint.sh \
    && mkdir -p /srv/wprs/wp-content/uploads \
                /srv/wprs/wp-content/database \
                /srv/wprs/wp-content/languages \
                /srv/wprs/wp-content/cache \
                /var/log/wprs \
    && chown -R wprs:wprs /srv/wprs/wp-content/uploads \
                          /srv/wprs/wp-content/database \
                          /srv/wprs/wp-content/languages \
                          /srv/wprs/wp-content/cache \
                          /var/log/wprs

USER wprs

EXPOSE 8080

HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:${PORT:-8080}/__wprs/health >/dev/null || exit 1

ENTRYPOINT ["/usr/local/bin/beatstore-wprs-entrypoint.sh"]
CMD []
