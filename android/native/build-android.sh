#!/bin/bash
# Builds app/lib/arm64-v8a/libgoya.so: tinyasr (Rust staticlib, aarch64-linux-android) + JNI bridge.
# Works on aarch64 hosts: NDK r27c is used for its sysroot only; clang/lld 18 come from conda-forge (tc/env).
# i8mm / dotprod kernels are chosen at run time by tinyasr (std feature: is_aarch64_feature_detected), so the
# build targets baseline armv8-a and runs on any arm64 phone.
set -e
HERE=$(cd $(dirname $0) && pwd)
NDK=${NDK:-/workspace/work/tc/ndk/android-ndk-r27c}
TC=${TC:-/workspace/work/tc/env/bin}
export RUSTUP_HOME=${RUSTUP_HOME:-/workspace/work/tc/rustup} CARGO_HOME=${CARGO_HOME:-/workspace/work/tc/cargo}
export PATH=$CARGO_HOME/bin:$TC:$PATH
TA=${TINYASR:-$HERE/../third/tinyasr}
SYSROOT=$NDK/toolchains/llvm/prebuilt/linux-x86_64/sysroot
RES=$NDK/toolchains/llvm/prebuilt/linux-x86_64/lib/clang/18
API=24
CC="$TC/clang-18 -resource-dir=$RES --target=aarch64-linux-android$API --sysroot=$SYSROOT"

rustup target add aarch64-linux-android >/dev/null 2>&1 || true
# A staticlib needs no Rust linker, but cargo wants one configured for the target.
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$HERE/android-cc.sh
(cd $TA && cargo build --release --features c-api --target aarch64-linux-android)
OUT=$HERE/build-arm64; mkdir -p $OUT
$CC -O2 -fPIC -fvisibility=hidden -I$HERE -I$TA/include -c $HERE/goya_core.c -o $OUT/goya_core.o
$CC -O2 -fPIC -I$HERE -I$TA/include -c $HERE/goya_jni.c -o $OUT/goya_jni.o
$CC -shared -fuse-ld=lld -o $OUT/libgoya.so $OUT/goya_jni.o $OUT/goya_core.o \
  $TA/target/aarch64-linux-android/release/libtinyasr.a \
  -Wl,--gc-sections -Wl,--no-undefined -Wl,-z,max-page-size=16384 -Wl,--exclude-libs,ALL -Wl,-soname,libgoya.so \
  -llog -ldl -lm -lc
mkdir -p $HERE/../app/lib/arm64-v8a
$TC/llvm-strip --strip-unneeded -o $HERE/../app/lib/arm64-v8a/libgoya.so $OUT/libgoya.so
ls -la $HERE/../app/lib/arm64-v8a/
