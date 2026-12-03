#!/bin/sh
# Regenerates the prebuilt resource files from goya.rc (needs llvm-mingw's llvm-rc / windres on PATH):
#   goya.res            for *-pc-windows-msvc (link.exe takes .res directly)
#   goya-<arch>.o       for *-pc-windows-gnullvm / -gnu (COFF objects)
set -e
cd $(dirname $0)
llvm-rc -no-preprocess -fo goya.res goya.rc
x86_64-w64-mingw32-windres --preprocessor-arg=-P -i goya.rc -O coff -o goya-x86_64.o 2>/dev/null || x86_64-w64-mingw32-windres -i goya.rc -O coff -o goya-x86_64.o
aarch64-w64-mingw32-windres -i goya.rc -O coff -o goya-aarch64.o
ls -la goya.res goya-*.o
