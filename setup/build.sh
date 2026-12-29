#!/bin/sh
# Builds the window of the installers: ./build.sh  -> gc.dll (32-bit, like NSIS itself), and with "view" also gcview.exe
set -e
cd "$(dirname "$0")"
CXX="i686-w64-mingw32-g++ -std=c++17 -O2 -msse2 -mfpmath=sse -ffast-math -fno-exceptions -fno-rtti -fno-threadsafe-statics -fno-asynchronous-unwind-tables -fno-unwind-tables -ffunction-sections -fdata-sections -finput-charset=UTF-8 -Wall -Wextra -Wno-unused-function -Wno-missing-field-initializers -Wno-cast-function-type -Wno-mismatched-new-delete"
i686-w64-mingw32-windres gc.rc -o /tmp/gc_res.o
$CXX -Os -shared -o gc.dll gc.cpp /tmp/gc_res.o -s -static -Wl,--kill-at -Wl,--gc-sections -lgdi32 -luser32 -lshell32 -ladvapi32 -lole32 -loleaut32 -luuid
[ "$1" = view ] && $CXX -DGC_VIEW -include stdio.h -municode -o /tmp/gcview.exe gc.cpp /tmp/gc_res.o -s -static -lgdi32 -luser32 -lshell32 -ladvapi32 -lole32 -loleaut32 -luuid
ls -l gc.dll
