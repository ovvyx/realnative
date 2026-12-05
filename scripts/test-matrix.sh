#!/usr/bin/env bash
# The full test matrix before a release: every example's UI tests on the oldest supported and the
# newest iOS, and on the oldest supported and a current Android, then a table of the results.
#   scripts/test-matrix.sh [example ...]            (default: every example)
# IOS_DESTINATIONS: "name=iPhone 16 Pro,OS=18.1;name=iPhone 17 Pro,OS=27.0" (simulators, ';'-separated; empty: none)
# ANDROID_AVDS:     "Pixel_9a Pixel_2_API_24" (regular images: @LargeTest runs there, not on ATD; empty: none)
# Android tests run only on an emulator this script starts (port 5580): never on a connected phone.
set -uo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
EXAMPLES=("$@"); [ ${#EXAMPLES[@]} -eq 0 ] && EXAMPLES=($(ls "$ROOT/examples"))
IFS=';' read -r -a IOS_DEST <<< "${IOS_DESTINATIONS-name=iPhone 16 Pro,OS=18.1;name=iPhone 17 Pro,OS=27.0}"
read -r -a AVDS <<< "${ANDROID_AVDS-Pixel_9a Pixel_2_API_24}"
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
OUT=$ROOT/target/test-matrix; rm -rf "$OUT"; mkdir -p "$OUT"
RESULTS=$OUT/results.tsv; : > "$RESULTS"
record() { printf '%s\t%s\t%s\n' "$1" "$2" "$3" >> "$RESULTS"; echo "  $1 | $2 | $3"; }

# Passed / total (failed, skipped) from `xcresulttool get test-results summary`.
IOS_SUMMARY='
import json, sys
try:
    s = json.load(sys.stdin)
except Exception:
    print("no result"); sys.exit()
p, f, k = s.get("passedTests", 0), s.get("failedTests", 0), s.get("skippedTests", 0)
print(f"{p}/{p + f + k} passed" + (f", {f} failed" if f else "") + (f", {k} skipped" if k else ""))
'

ios_build() {  # the Rust library twice when the first build added Swift files (see ci-example.sh)
  realnative build ios > "$OUT/$1-ios-build.log" 2>&1 || return 1
  if [ -f generated/realnative-build.newfiles ]; then realnative build ios >> "$OUT/$1-ios-build.log" 2>&1 || return 1; fi
}

# ---- iOS: one build for testing per example, then every simulator ----
[ ${#IOS_DEST[@]} -eq 0 ] || for e in "${EXAMPLES[@]}"; do
  cd "$ROOT/examples/$e" || continue
  echo "== $e: iOS"
  dd=$OUT/dd-$e
  # The app's project, named like the app (`<Name>.xcodeproj`, scheme `<Name>`).
  p=$(basename native/ios/*.xcodeproj .xcodeproj)
  if ! ios_build "$e" || ! xcodebuild -project "native/ios/$p.xcodeproj" -scheme "$p" -derivedDataPath "$dd" \
      -destination 'generic/platform=iOS Simulator' build-for-testing > "$OUT/$e-ios-build.log" 2>&1; then
    for d in "${IOS_DEST[@]}"; do record "$e" "iOS ${d##*OS=}" "build failed ($OUT/$e-ios-build.log)"; done
    continue
  fi
  for d in "${IOS_DEST[@]}"; do
    rb=$OUT/$e-ios-${d##*OS=}.xcresult
    xcodebuild -project "native/ios/$p.xcodeproj" -scheme "$p" -derivedDataPath "$dd" -destination "platform=iOS Simulator,$d" \
      -parallel-testing-enabled NO -resultBundlePath "$rb" test-without-building > "$OUT/$e-ios-${d##*OS=}.log" 2>&1
    r=$(xcrun xcresulttool get test-results summary --path "$rb" --format json 2>/dev/null | python3 -I -c "$IOS_SUMMARY")
    record "$e" "iOS ${d##*OS=}" "$r"
  done
done

# ---- Android: one emulator at a time, every example on it ----
PORT=5580; SERIAL=emulator-$PORT
[ ${#AVDS[@]} -eq 0 ] || for avd in "${AVDS[@]}"; do
  echo "== Android: $avd"
  adb -s "$SERIAL" emu kill > /dev/null 2>&1; sleep 2
  "$SDK/emulator/emulator" -avd "$avd" -port $PORT -no-window -no-audio -no-snapshot-save -no-boot-anim > "$OUT/emulator-$avd.log" 2>&1 &
  booted=
  for _ in $(seq 1 120); do
    [ "$(adb -s "$SERIAL" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && { booted=1; break; }
    sleep 3
  done
  api=$(adb -s "$SERIAL" shell getprop ro.build.version.sdk 2>/dev/null | tr -d '\r')
  for e in "${EXAMPLES[@]}"; do
    [ -z "$booted" ] && { record "$e" "Android $avd" "emulator did not boot"; continue; }
    cd "$ROOT/examples/$e" || continue
    res=native/android/app/build/outputs/androidTest-results/connected
    rm -rf "$res"
    log=$OUT/$e-android-$avd.log
    ANDROID_SERIAL=$SERIAL realnative build android > "$log" 2>&1 &&
      (cd native/android && ANDROID_SERIAL=$SERIAL ./gradlew -q connectedDebugAndroidTest >> "$log" 2>&1)
    r=$(python3 -I - "$res" <<'EOF'
import glob, sys, xml.etree.ElementTree as ET
t = f = s = 0
for p in glob.glob(sys.argv[1] + "/**/*.xml", recursive=True):
    r = ET.parse(p).getroot()
    for x in ([r] if r.tag == "testsuite" else r.iter("testsuite")):
        t += int(x.get("tests", 0)); f += int(x.get("failures", 0)) + int(x.get("errors", 0)); s += int(x.get("skipped", 0))
print(f"{t - f - s}/{t} passed" + (f", {f} failed" if f else "") + (f", {s} skipped" if s else "") if t else "no result")
EOF
)
    record "$e" "Android $api ($avd)" "$r"
  done
  adb -s "$SERIAL" emu kill > /dev/null 2>&1
done

echo; echo "| Example | Platform | Result |"; echo "|---|---|---|"
while IFS=$'\t' read -r e p r; do echo "| $e | $p | $r |"; done < "$RESULTS"
echo; echo "Logs and result bundles: $OUT"
grep -qE "failed|no result|did not boot" "$RESULTS" && exit 1 || exit 0
