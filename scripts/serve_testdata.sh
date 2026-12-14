#!/bin/sh
# Serves testdata/ for integration tests. Bind on all interfaces so that a Wasabi
# guest can reach it as 10.0.2.2:<port> through QEMU user-mode networking.
set -eu

cd "$(dirname "$0")/.."
exec python3 -m http.server "${PORT:-8000}" --bind 0.0.0.0 --directory testdata
