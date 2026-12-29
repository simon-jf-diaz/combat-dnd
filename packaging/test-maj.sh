#!/bin/sh
# Teste la mise à jour de bout en bout avec les fichiers de dist/.
# Usage : packaging/test-maj.sh <exécutable attendu>
set -eu
cd "$(dirname "$0")/.."
python=$(command -v python3 || command -v python)
serve=$(mktemp -d)
cp dist/* "$serve"
(cd "$serve" && sha256sum -- * > SHA256SUMS)
"$python" -m http.server 8765 --bind 127.0.0.1 --directory "$serve" &
server=$!
trap 'kill $server; rm -rf "$serve"' EXIT
sleep 3
COMBAT_TEST_URL=http://127.0.0.1:8765 COMBAT_TEST_EXPECTED="$PWD/$1" \
    cargo test --locked -- --ignored
