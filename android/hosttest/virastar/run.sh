#!/bin/sh
# Host unit test of the Persian editor (ime/Virastar.java): plain JDK, no Android.
set -e
cd $(dirname $0)
J=${JAVA_HOME:-/workspace/work/android/jdk}/bin
rm -rf out && mkdir out
$J/javac -encoding UTF-8 -d out ../../app/src/com/sivr/goya/ime/Virastar.java VirastarTest.java
$J/java -Dfile.encoding=UTF-8 -cp out VirastarTest
