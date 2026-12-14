#!/usr/bin/env bash
# Builds a new app the way a user without a framework checkout does: the CLI installed from its
# packaged crate (the framework's Swift and Kotlin files embedded in it, as on crates.io), the app
# made by `realnative new` with `[framework] version`, then generated and built for both platforms.
# The app's Rust crates come from this repository through `[patch.crates-io]` (the version may not
# be on crates.io yet); everything else comes from the CLI.
#   scripts/e2e-published.sh [ios|android|both]   (default both; JAVA_HOME for Android)
set -euo pipefail
PLATFORMS=${1:-both}
REPO=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d "${TMPDIR:-/tmp}/rn-e2e.XXXXXX")
export REALNATIVE_HOME="$WORK/home"
echo "work dir: $WORK"

# 1. The CLI from its packaged crate, built outside the repository (no checkout to fall back on).
cd "$REPO"
cargo run -q -p realnative-cli -- dev package-assets >/dev/null
# Packaged together with realnative-ir: before a release that version is not on crates.io yet, and
# cargo resolves it from the other package.
cargo package -q -p realnative-ir -p realnative-cli --allow-dirty --no-verify
VERSION=$(cargo metadata --no-deps --format-version 1 \
  | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "realnative-cli"))')
tar -xzf "target/package/realnative-cli-$VERSION.crate" -C "$WORK"
# Its dependencies on the framework crates resolve to this repository, like the app's below.
cat >>"$WORK/realnative-cli-$VERSION/Cargo.toml" <<EOF

[patch.crates-io]
realnative-ir = { path = "$REPO/crates/realnative-ir" }
EOF
cargo install -q --path "$WORK/realnative-cli-$VERSION" --root "$WORK/cli" --target-dir "$REPO/target/e2e-cli"
RN="$WORK/cli/bin/realnative"
# Xcode's build phase and Gradle run `realnative` from the PATH: this one, not an installed one.
export PATH="$WORK/cli/bin:$PATH"

# 2. A new app.
cd "$WORK"
"$RN" new "$WORK/E2eApp" --bundle-id dev.realnative.e2e >/dev/null
APP="$WORK/E2eApp"
grep -q "^version = \"$VERSION\"" "$APP/realnative.toml" || { echo "error: the app is not on [framework] version" >&2; exit 1; }
patch="[patch.crates-io]"
for c in "$REPO"/crates/*/Cargo.toml "$REPO"/modules/*/Cargo.toml; do
  name=$(sed -n 's/^name = "\(.*\)"/\1/p' "$c" | head -1)
  patch+=$'\n'"$name = { path = \"$(dirname "$c")\" }"
done
printf '\n%s\n' "$patch" >>"$APP/Cargo.toml"

# 3. Generate: no path of this machine in the committed files.
cd "$APP"
"$RN" generate >/dev/null
if grep -rIl -e "$WORK" -e "$HOME/" generated --exclude-dir=AppLogicFFI.xcframework >/dev/null; then
  echo "error: generated files hold a machine path:" >&2
  grep -rIn -e "$WORK" -e "$HOME/" generated --exclude-dir=AppLogicFFI.xcframework | head >&2
  exit 1
fi
[ -L .realnative/framework ] || { echo "error: no .realnative/framework link" >&2; exit 1; }

# 4. Build.
if [ "$PLATFORMS" != android ]; then
  "$RN" build ios >/dev/null
  [ -f generated/realnative-build.newfiles ] && "$RN" build ios >/dev/null
  xcodebuild -project native/ios/E2eApp.xcodeproj -scheme E2eApp \
    -destination 'generic/platform=iOS Simulator' -derivedDataPath "$WORK/dd" CODE_SIGNING_ALLOWED=NO -quiet build
  echo "ok: iOS"
fi
if [ "$PLATFORMS" != ios ]; then
  "$RN" build android >/dev/null
  (cd native/android && ./gradlew --no-daemon -q assembleDebug)
  echo "ok: Android"
fi
echo "ok: $APP builds without a framework checkout"
