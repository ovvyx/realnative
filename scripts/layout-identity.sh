#!/usr/bin/env bash
# Layout identity of one example screen: its iOS and Android UI tests dump element frames, then
# `realnative identity` compares them (sizes of `box:` containers included).
#   scripts/layout-identity.sh <example> <iOS test> <Android test class> <logcat tag>
#   scripts/layout-identity.sh showcase LabIdentityTests/testDumpLabFrames \
#       dev.realnative.examples.showcase.LabIdentityTest RNLABFRAMES
# IOS_DESTINATION (default iPhone 17 Pro, latest iOS), ANDROID_AVD (default Pixel_9a). Android runs
# on an emulator this script starts on port 5580 (or one already there), never on a connected phone.
set -euo pipefail
EXAMPLE=$1; IOS_TEST=$2; ANDROID_CLASS=$3; TAG=$4
ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT=$ROOT/target/layout-identity/$EXAMPLE; mkdir -p "$OUT"
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
SERIAL=emulator-5580
cd "$ROOT/examples/$EXAMPLE"

echo "== iOS"
realnative build ios > "$OUT/ios-build.log" 2>&1
[ -f generated/realnative-build.newfiles ] && realnative build ios >> "$OUT/ios-build.log" 2>&1
rm -f "$OUT/ios.json"
# The app's project, named like the app (`<Name>.xcodeproj`, scheme `<Name>`, tests `<Name>UITests`).
P=$(basename native/ios/*.xcodeproj .xcodeproj)
TEST_RUNNER_RN_FRAMES_OUT="$OUT/ios.json" xcodebuild -project "native/ios/$P.xcodeproj" -scheme "$P" \
  -destination "platform=iOS Simulator,${IOS_DESTINATION:-name=iPhone 17 Pro,OS=27.0}" \
  -derivedDataPath "$ROOT/target/layout-identity/dd-$EXAMPLE" -parallel-testing-enabled NO \
  -only-testing:"${P}UITests/$IOS_TEST" test > "$OUT/ios-test.log" 2>&1 || { tail -20 "$OUT/ios-test.log"; exit 1; }

echo "== Android"
if [ "$(adb -s $SERIAL shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" != 1 ]; then
  "$SDK/emulator/emulator" -avd "${ANDROID_AVD:-Pixel_9a}" -port 5580 -no-window -no-audio -no-snapshot-save -no-boot-anim > "$OUT/emulator.log" 2>&1 &
  for _ in $(seq 1 120); do
    [ "$(adb -s $SERIAL shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && break
    sleep 3
  done
fi
ANDROID_SERIAL=$SERIAL realnative build android > "$OUT/android-build.log" 2>&1
adb -s $SERIAL logcat -c
(cd native/android && ANDROID_SERIAL=$SERIAL ./gradlew -q :app:connectedDebugAndroidTest \
  -Pandroid.testInstrumentationRunnerArguments.class="$ANDROID_CLASS" > "$OUT/android-test.log" 2>&1) || { tail -20 "$OUT/android-test.log"; exit 1; }
adb -s $SERIAL logcat -d -s "$TAG:I" | sed -n "s/.*$TAG: //p" | tail -1 > "$OUT/android.json"

echo "== compare"
# 1 pt/dp: Compose sizes are whole pixels (a 156-dp picture at 2.625x is 156.19 dp).
realnative identity "$OUT/ios.json" "$OUT/android.json" --tolerance "${TOLERANCE:-1}"
