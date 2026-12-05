#!/usr/bin/env bash
# Builds one example for one platform the way CI does: the committed generated code must match
# `realnative generate`, then the Rust library and the app build (iOS: simulator, unsigned; Android:
# debug APK).   scripts/ci-example.sh ios|android <example>
set -euo pipefail
PLATFORM=$1; EXAMPLE=$2
cd "$(dirname "$0")/../examples/$EXAMPLE"

realnative generate
if [ -n "$(git status --porcelain -- generated)" ]; then
  echo "error: examples/$EXAMPLE/generated is out of date; run \`realnative generate\` there and commit:" >&2
  git status --short -- generated >&2
  git diff --stat -- generated >&2
  exit 1
fi

realnative build "$PLATFORM"
# A first iOS build adds generated Swift files (the bindings, not committed) and leaves a note for
# Xcode to "build again"; from the terminal Xcode has not listed the files yet, so building once more
# clears the note.
if [ "$PLATFORM" = ios ] && [ -f generated/realnative-build.newfiles ]; then realnative build ios; fi
case "$PLATFORM" in
  ios)
    # The app's project, named like the app (`<Name>.xcodeproj`, scheme `<Name>`).
    PROJECT=$(basename native/ios/*.xcodeproj .xcodeproj)
    xcodebuild -project "native/ios/$PROJECT.xcodeproj" -scheme "$PROJECT" \
      -destination 'generic/platform=iOS Simulator' CODE_SIGNING_ALLOWED=NO -quiet build
    ;;
  android)
    # Once more after a failure: a plugin or dependency download can fail on a runner for a moment
    # ("could not resolve plugin artifact"); a real build error fails twice.
    (cd native/android && { ./gradlew --no-daemon -q assembleDebug || { sleep 30; ./gradlew --no-daemon -q assembleDebug; }; })
    ;;
  *) echo "usage: $0 ios|android <example>" >&2; exit 2 ;;
esac
echo "ok: $EXAMPLE on $PLATFORM"
