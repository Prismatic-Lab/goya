#!/bin/sh
# Host checks on aarch64 Linux: (1) streams fa.wav through tinyasr via native/goya_core.c, (2) the JNI bridge from a JVM,
# (3) ModelStore download -> cancel -> resume -> sha256 -> gunzip -> manifest, then "ready" from a fresh process.
set -e
cd $(dirname $0)
T=${TC:-/workspace/work/tc/env/bin}; J=${JDK:-/workspace/work/android/jdk}; TA=../third/tinyasr
export RUSTUP_HOME=${RUSTUP_HOME:-/workspace/work/tc/rustup} CARGO_HOME=${CARGO_HOME:-/workspace/work/tc/cargo}
(cd $TA && CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=$T/clang PATH=$CARGO_HOME/bin:$T:$PATH cargo build --release --features c-api)
mkdir -p models
for f in en-fa.tzf silero_vad.onnx; do [ -f models/$f ] || gunzip -c $TA/models/$f.gz > models/$f; done
$T/aarch64-conda-linux-gnu-gcc -O2 -I../native -I$TA/include hosttest.c ../native/goya_core.c $TA/target/release/libtinyasr.a -lpthread -ldl -lm -o hosttest
./hosttest models/en-fa.tzf models/silero_vad.onnx fa.wav | tail -3
$T/aarch64-conda-linux-gnu-gcc -O2 -shared -fPIC -I../native -I$TA/include -I$J/include -I$J/include/linux ../native/goya_jni.c ../native/goya_core.c $TA/target/release/libtinyasr.a -lpthread -ldl -lm -o libgoya.so
mkdir -p jni/classes && $J/bin/javac -d jni/classes ../app/src/com/sivr/goya/engine/Native.java jni/JniTest.java
$J/bin/java -Djava.library.path=. -cp jni/classes JniTest models/en-fa.tzf models/silero_vad.onnx fa.wav | cut -c1-200
[ -f store/lib/json.jar ] || { mkdir -p store/lib; curl -sSL -o store/lib/json.jar https://repo1.maven.org/maven2/org/json/json/20240303/json-20240303.jar; }
$J/bin/javac -nowarn -d store/classes -cp store/lib/json.jar -sourcepath store/stubs store/StoreTest.java ../app/src/com/sivr/goya/engine/ModelStore.java ../app/src/com/sivr/goya/engine/ModelCatalog.java
D=$(mktemp -d); $J/bin/java -cp store/classes:store/lib/json.jar StoreTest $D 12000000
$J/bin/java -cp store/classes:store/lib/json.jar StoreTest $D 0 | head -1
