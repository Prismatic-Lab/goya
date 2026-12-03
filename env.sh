# Build environment on the aarch64 Linux sandbox (see build.sh). Override paths with env vars elsewhere.
TC=${TC:-/workspace/work/tc}
export RUSTUP_HOME=${RUSTUP_HOME:-$TC/rustup} CARGO_HOME=${CARGO_HOME:-$TC/cargo}
export PATH=$CARGO_HOME/bin:${LLVM_MINGW:-$TC/llvm-mingw}/bin:$PATH
# host linker for build scripts / host tests
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=${HOST_CC:-$TC/env/bin/aarch64-conda-linux-gnu-cc}
