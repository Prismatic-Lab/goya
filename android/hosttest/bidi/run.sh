#!/bin/sh
# Host unit test of the joystick's bidi rule and grapheme stepping (ime/CursorBidi.java): plain JDK, no Android.
set -e
cd $(dirname $0)
J=${JAVA_HOME:-/workspace/work/android/jdk}/bin
rm -rf out && mkdir out
$J/javac -encoding UTF-8 -d out ../../app/src/com/sivr/goya/ime/CursorBidi.java CursorBidiTest.java
$J/java -cp out CursorBidiTest
