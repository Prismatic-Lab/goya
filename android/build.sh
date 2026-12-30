#!/bin/sh
# Builds Goya's signed APK without Gradle: aapt2 -> javac -> R8 (shrinks Material Components) -> align -> apksigner.
# Run native/build-android.sh first (-> app/lib/arm64-v8a/libgoya.so). Material Components 1.12 and its AndroidX
# dependencies are fetched once by deps/fetch.py + deps/prepare.sh (done automatically when deps/ex is missing).
# Signed with Amir's master key (referenced by path, never copied into the project):
#   SIGN_KS=/workspace/work/signing/sivr-release.jks (alias sivr, password file SIGN_PASS=/workspace/work/signing/.pass)
# (--key-pass is omitted on purpose: apksigner reads a second line when both point at one file; PKCS12 key pw = store pw)
set -e
cd $(dirname $0)
VERSION_NAME=0.4.0
VERSION_CODE=6
T=${TOOLS:-/workspace/work/android}
JAVA=$T/jdk/bin; AAPT2=$T/armtools/build-tools/aapt2
AJAR=${AJAR:-$T/plat/android-34/android.jar}; LIB=${LIB:-$T/bt/android-14/lib}
SIGN_KS=${SIGN_KS:-/workspace/work/signing/sivr-release.jks}
SIGN_PASS=${SIGN_PASS:-/workspace/work/signing/.pass}
SIGN_ALIAS=${SIGN_ALIAS:-sivr}
OUT=${OUT:-dist/goya-$VERSION_NAME.apk}
[ -f app/lib/arm64-v8a/libgoya.so ] || { echo "missing libgoya.so: run native/build-android.sh"; exit 1; }
[ -f deps/ex/flats.txt ] || { python3 deps/fetch.py >/dev/null && sh deps/prepare.sh; }
rm -rf build && mkdir -p build/res build/gen build/classes build/dex build/lib/arm64-v8a dist
$AAPT2 compile --dir app/res -o build/res/res.zip
$AAPT2 link -I $AJAR --manifest app/AndroidManifest.xml --min-sdk-version 24 --target-sdk-version 34 \
  --version-code $VERSION_CODE --version-name $VERSION_NAME -A app/assets --no-compress-regex '\.ttf$' \
  -c en,fa --auto-add-overlay $(sed "s/^/-R /" deps/ex/flats.txt) -R build/res/res.zip \
  --extra-packages $(paste -sd: deps/ex/packages.txt) --proguard build/aapt-rules.txt \
  -o build/base.apk --java build/gen
LIBJARS=$(paste -sd: deps/ex/jars.txt)
$JAVA/javac -source 8 -target 8 -encoding UTF-8 -nowarn -Xlint:-options -classpath $AJAR:$LIBJARS -d build/classes $(find app/src build/gen -name "*.java")
(cd build/classes && $JAVA/jar cf ../classes.jar .)
$JAVA/java -Xmx2g -cp $LIB/d8.jar com.android.tools.r8.R8 --release --min-api 24 --lib $AJAR \
  --pg-conf app/proguard-rules.pro --pg-conf build/aapt-rules.txt --pg-conf deps/ex/proguard.txt \
  --output build/dex build/classes.jar $(cat deps/ex/jars.txt)
cp build/base.apk build/unsigned.apk
(cd build/dex && zip -q ../unsigned.apk classes*.dex)
cp app/lib/arm64-v8a/libgoya.so build/lib/arm64-v8a/
(cd build && zip -q -0 unsigned.apk lib/arm64-v8a/libgoya.so)
python3 align.py build/unsigned.apk build/aligned.apk
$JAVA/java -jar $LIB/apksigner.jar sign --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true \
  --ks $SIGN_KS --ks-key-alias $SIGN_ALIAS --ks-pass file:$SIGN_PASS --out $OUT build/aligned.apk
rm -f $OUT.idsig
$JAVA/java -jar $LIB/apksigner.jar verify -v $OUT | head -6
ls -la $OUT
