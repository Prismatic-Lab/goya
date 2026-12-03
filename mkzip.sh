#!/bin/sh
# Goya Android 0.3.1 source zip: sources only (no keystore/.pass, no .so/APKs, no build outputs or downloaded deps).
set -e
cd /workspace/work/goya
OUT=dist/goya-0.3.1-source.zip
rm -f $OUT
STAGE=$(mktemp -d)/goya-0.3.1
mkdir -p $STAGE/ci
cp -r LICENSE README.md align.py build.sh $STAGE/
mkdir -p $STAGE/app $STAGE/deps $STAGE/native $STAGE/third $STAGE/hosttest
cp -r app/AndroidManifest.xml app/proguard-rules.pro app/res app/src app/assets $STAGE/app/
cp deps/fetch.py deps/prepare.sh $STAGE/deps/
cp native/*.c native/*.h native/*.sh $STAGE/native/
cp third/fetch.sh $STAGE/third/
cp hosttest/build.sh hosttest/hosttest.c hosttest/fa.wav $STAGE/hosttest/
cp -r hosttest/jni $STAGE/hosttest/ && rm -rf $STAGE/hosttest/jni/classes
mkdir -p $STAGE/hosttest/store && cp hosttest/store/StoreTest.java $STAGE/hosttest/store/ && cp -r hosttest/store/stubs $STAGE/hosttest/store/
cp -r hosttest/bidi $STAGE/hosttest/
cp /workspace/work/goya-android-ci/ci/flow.py $STAGE/ci/emulator-ui-flow.py
cp /workspace/work/goya-android-ci/.github/workflows/android-ui.yml $STAGE/ci/android-ui.yml
(cd $(dirname $STAGE) && zip -qr -X /workspace/work/goya/$OUT goya-0.3.1)
unzip -l $OUT | grep -iE "\.jks|\.pass|\.so$|\.apk|keystore|secret" && { echo "FORBIDDEN FILE"; exit 1; } || true
unzip -l $OUT | tail -1; ls -la $OUT
