# Where the static server for routers is compiled (tools/linux/build-packages.sh, the part server-static): Alpine, whose C
# library is musl. The program takes that library into itself and then asks nothing of the computer but the kernel. Each processor
# compiles its own here, so there is no compiler for another one.
#
# The image and rustup are pinned by checksum, and apk checks the signature of every package. A newer image: `podman pull alpine:3.25`,
# `podman image inspect … --format '{{.RepoDigests}}'` (the one of the list, which has both processors).
FROM docker.io/library/alpine:3.25@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e

# linux-headers: aws-lc asks the kernel for random numbers. perl: ring and aws-lc make their assembler with it.
RUN apk add --no-cache bash gcc musl-dev linux-headers make cmake perl

ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:/usr/local/bin:/usr/bin:/bin
ARG RUSTUP=1.29.4
ARG RUST=1.100.0
RUN set -eu; arch=$(uname -m); \
    case $arch in \
        x86_64)  sum=a397e77f0ad7c5238e11a33ac1b3dfe93afe226fe58eea5193b137046c9e1fce ;; \
        aarch64) sum=d1a89ace81f633bc00a712e34a95fb4131609ac7f1f1719657742709b18116c7 ;; \
        *) echo "no rustup for $arch" >&2; exit 1 ;; \
    esac; \
    for i in 1 2 3 4 5; do \
        wget -q -O /tmp/rustup-init "https://static.rust-lang.org/rustup/archive/$RUSTUP/$arch-unknown-linux-musl/rustup-init" && break; sleep 5; \
    done; \
    echo "$sum  /tmp/rustup-init" | sha256sum -c -; \
    chmod 755 /tmp/rustup-init; \
    /tmp/rustup-init -y -q --profile minimal --no-modify-path --default-toolchain "$RUST"; \
    rm /tmp/rustup-init; chmod -R a+rX /opt/rustup /opt/cargo
