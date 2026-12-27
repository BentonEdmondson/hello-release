#!/bin/sh
# Builds the files of a release into dist/. Usage: sh release.sh
set -eu
cd "$(dirname "$0")"

rm -rf dist
mkdir dist
# A private toolchain, so that nothing outside this directory has to be writable.
export RUSTUP_HOME="$PWD/target/rustup"
rustup toolchain install stable --profile minimal \
    --target x86_64-unknown-linux-musl --target aarch64-unknown-linux-musl
for arch in x86_64 aarch64; do
    target=$arch-unknown-linux-musl
    # Rust's own linker, so that no C cross compiler is needed.
    RUSTFLAGS='-C linker=rust-lld' cargo +stable build --release --target "$target"
    cp "target/$target/release/hello" "dist/hello-$arch-linux"
done
tar -czf dist/hello-source.tar.gz Cargo.toml Cargo.lock src
