#!/bin/sh
# Explodes deps/m2/*.aar into deps/ex/, compiles each library's res into deps/flat/<name>.zip and writes
# deps/ex/{jars.txt,packages.txt,proguard.txt}. Run deps/fetch.py first.
set -e
cd $(dirname $0)
T=${TOOLS:-/workspace/work/android}
AAPT2=$T/armtools/build-tools/aapt2
rm -rf ex flat && mkdir -p ex flat
: > ex/jars.txt; : > ex/packages.txt; : > ex/proguard.txt; : > ex/flats.txt
for f in m2/*; do
  n=$(basename $f); n=${n%.*}
  # kotlin-stdlib 1.8+ already contains the old -jdk7/-jdk8 split artifacts (Gradle aligns them to empty jars)
  case $n in *kotlin-stdlib-jdk7*|*kotlin-stdlib-jdk8*) continue ;; esac
  case $f in
    *.jar) echo "$PWD/$f" >> ex/jars.txt ;;
    *.aar)
      mkdir -p ex/$n && (cd ex/$n && unzip -q -o ../../$f)
      [ -f ex/$n/classes.jar ] && echo "$PWD/ex/$n/classes.jar" >> ex/jars.txt
      for j in ex/$n/libs/*.jar; do [ -f "$j" ] && echo "$PWD/$j" >> ex/jars.txt; done
      [ -f ex/$n/proguard.txt ] && cat ex/$n/proguard.txt >> ex/proguard.txt
      pkg=$(sed -n 's/.*package="\([^"]*\)".*/\1/p' ex/$n/AndroidManifest.xml | head -1)
      if [ -d ex/$n/res ] && [ -n "$(ls ex/$n/res)" ]; then
        $AAPT2 compile --dir ex/$n/res -o flat/$n.zip
        echo "$PWD/flat/$n.zip" >> ex/flats.txt
        echo "$pkg" >> ex/packages.txt
      fi ;;
  esac
done
sort -u ex/packages.txt -o ex/packages.txt
wc -l ex/*.txt
