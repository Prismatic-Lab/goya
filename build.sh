#!/bin/bash
# Cross-compiles Goya.exe from Linux (tested on aarch64 Linux) with llvm-mingw, and packages dist/.
#   TC=/path/to/toolchains  (rustup + cargo in $TC/rustup, $TC/cargo; llvm-mingw in $TC/llvm-mingw)
# On Windows just run:  cargo build --release   (see .github/workflows/windows.yml)
set -e
cd $(dirname $0)
. ./env.sh
VER=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
rustup target add x86_64-pc-windows-gnullvm aarch64-pc-windows-gnullvm >/dev/null
cargo test --release
for T in x86_64 aarch64; do cargo build --release --target $T-pc-windows-gnullvm; done
rm -rf dist && mkdir -p dist/x64/Goya dist/arm64/Goya
for d in x64:x86_64 arm64:aarch64; do
  n=${d%%:*}; t=${d##*:}
  cp target/$t-pc-windows-gnullvm/release/Goya.exe dist/$n/Goya/
  cp LICENSE THIRD_PARTY.md dist/$n/Goya/
  cp packaging/README.txt dist/$n/Goya/README.txt
done
(cd dist/x64 && zip -qr ../goya-windows-$VER.zip Goya)
(cd dist/arm64 && zip -qr ../goya-windows-$VER-arm64.zip Goya)
ls -la dist
