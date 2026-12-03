#!/bin/sh
NDK=${NDK:-/workspace/work/tc/ndk/android-ndk-r27c}
TC=${TC:-/workspace/work/tc/env/bin}
exec $TC/clang-18 -resource-dir=$NDK/toolchains/llvm/prebuilt/linux-x86_64/lib/clang/18 --target=aarch64-linux-android24 \
  --sysroot=$NDK/toolchains/llvm/prebuilt/linux-x86_64/sysroot -fuse-ld=lld "$@"
