#!/usr/bin/env bash
# Publishes the framework crates to crates.io in dependency order. Versions already on crates.io are
# skipped, so a release that stopped halfway (rate limits) can be run again. On a rate limit (429)
# it waits and tries again.
#
# Needs `cargo login` (or CARGO_REGISTRY_TOKEN). Run from the repository root:
#   scripts/publish.sh
set -euo pipefail

VERSION=$(cargo metadata --no-deps --format-version 1 \
  | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "realnative"))')

# The core, the command, then the platform modules.
CRATES=(
  realnative-ir realnative-macros realnative realnative-logic realnative-l10n realnative-cli
  realnative-http realnative-storage realnative-notifications realnative-clipboard realnative-speech
  realnative-speech-recognition realnative-photo-picker realnative-text-recognition realnative-purchases
  realnative-review realnative-push realnative-firebase-push realnative-sentry realnative-google-sign-in
  realnative-apple-sign-in realnative-barcode-scanner realnative-biometrics realnative-location realnative-maps realnative-maps-google realnative-cards realnative-forms
  realnative-datetime realnative-system-format realnative-files realnative-pdf
)

# The CLI embeds the framework files: copy them into the crate (git-ignored copies of committed
# files, hence `--allow-dirty` for the CLI only).
cargo run -q -p realnative-cli -- dev package-assets

published() {
  local code
  code=$(curl -s -o /dev/null -w '%{http_code}' -A "realnative-release (https://github.com/ovvyx/realnative)" \
    "https://crates.io/api/v1/crates/$1/$VERSION")
  [ "$code" = "200" ]
}

for c in "${CRATES[@]}"; do
  if published "$c"; then
    echo "$c $VERSION: already on crates.io"
    continue
  fi
  flags=()
  [ "$c" = "realnative-cli" ] && flags=(--allow-dirty)
  until out=$(cargo publish -p "$c" ${flags[@]+"${flags[@]}"} 2>&1); do
    echo "$out" | tail -5
    if echo "$out" | grep -q "429"; then
      echo "$c: rate limited, trying again in 10 minutes"
      sleep 600
    else
      exit 1
    fi
  done
  echo "$c $VERSION: published"
done
