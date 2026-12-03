#!/bin/sh
# Fetches tinyasr at the commit Goya is built and tested against (its models are downloaded by the app at run time).
set -e
cd $(dirname $0)
COMMIT=5144cc9dc6251fc6f451d59f3431e1664ab07fc3
[ -d tinyasr/.git ] || git clone https://github.com/dkaraush/tinyasr tinyasr
cd tinyasr && git fetch -q origin && git checkout -q $COMMIT && git log -1 --format='tinyasr %H %cd'
