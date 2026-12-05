#!/usr/bin/env python3
"""Puts an app icon into an app's iOS and Android projects (the RealNative logo by default).

    scripts/app-icon.py <app dir> [icon.png]

icon.png: a square image, at least 1024 px, full bleed (the platforms round it). Without it the
RealNative logo is drawn (needs ImageMagick and the site's Onest font, see FONT). Writes the iOS
`AppIcon` asset catalog and Android launcher icons (adaptive from Android 8, a plain one before),
and points the Xcode project and the Android manifest at them.
"""
import json, os, pathlib, re, subprocess, sys

BG, FG = "#12142A", "#EEEEFB"
FONT = os.environ.get("RN_ICON_FONT", "")

def run(*a):
    subprocess.run(a, check=True)

def logo(out, size, scale=1.0, transparent=False):
    run("magick", "-size", f"{size}x{size}", "xc:none" if transparent else f"xc:{BG}", "-font", FONT, "-fill", FG,
        "-pointsize", str(int(size * 0.51 * scale)), "-gravity", "center", "-annotate", "+0+0", "Rn", out)

def main():
    app = pathlib.Path(sys.argv[1])
    src = sys.argv[2] if len(sys.argv) > 2 else None
    ios = app / "native/ios"
    proj = next(ios.glob("*.xcodeproj"))
    name = proj.stem
    # iOS: one 1024 image, the system makes the sizes.
    cat = ios / name / "Assets.xcassets"
    icon = cat / "AppIcon.appiconset"
    icon.mkdir(parents=True, exist_ok=True)
    (cat / "Contents.json").write_text(json.dumps({"info": {"author": "xcode", "version": 1}}, indent=2) + "\n")
    (icon / "Contents.json").write_text(json.dumps({
        "images": [{"filename": "AppIcon.png", "idiom": "universal", "platform": "ios", "size": "1024x1024"}],
        "info": {"author": "xcode", "version": 1}}, indent=2) + "\n")
    if src:
        run("magick", src, "-resize", "1024x1024!", "-alpha", "off", str(icon / "AppIcon.png"))
    else:
        logo(str(icon / "AppIcon.png"), 1024)
    pbx = proj / "project.pbxproj"
    s = pbx.read_text()
    if "ASSETCATALOG_COMPILER_APPICON_NAME" not in s:
        s = re.sub(r"(\n(\t+)INFOPLIST_KEY_CFBundleDisplayName = [^\n]*;)", r"\n\2ASSETCATALOG_COMPILER_APPICON_NAME = AppIcon;\1", s)
        pbx.write_text(s)
    # Android: adaptive (foreground on a 108 dp canvas, the logo in its 66 dp safe zone) and plain.
    res = app / "native/android/app/src/main/res"
    for dpi, k in [("mdpi", 1), ("hdpi", 1.5), ("xhdpi", 2), ("xxhdpi", 3), ("xxxhdpi", 4)]:
        d = res / f"mipmap-{dpi}"
        d.mkdir(parents=True, exist_ok=True)
        if src:
            run("magick", src, "-resize", f"{int(48 * k)}x{int(48 * k)}", str(d / "ic_launcher.png"))
            run("magick", src, "-resize", f"{int(72 * k)}x{int(72 * k)}", "-gravity", "center", "-background", "none",
                "-extent", f"{int(108 * k)}x{int(108 * k)}", str(d / "ic_launcher_foreground.png"))
        else:
            logo(str(d / "ic_launcher.png"), int(48 * k))
            logo(str(d / "ic_launcher_foreground.png"), int(108 * k), scale=0.62, transparent=True)
    v26 = res / "mipmap-anydpi-v26"
    v26.mkdir(parents=True, exist_ok=True)
    (v26 / "ic_launcher.xml").write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
        '    <background android:drawable="@color/ic_launcher_background" />\n'
        '    <foreground android:drawable="@mipmap/ic_launcher_foreground" />\n</adaptive-icon>\n')
    values = res / "values"
    values.mkdir(parents=True, exist_ok=True)
    (values / "ic_launcher_background.xml").write_text(
        f'<?xml version="1.0" encoding="utf-8"?>\n<resources>\n    <color name="ic_launcher_background">{BG}</color>\n</resources>\n')
    man = app / "native/android/app/src/main/AndroidManifest.xml"
    m = man.read_text()
    if "android:icon=" not in m:
        m = m.replace("<application", '<application\n        android:icon="@mipmap/ic_launcher"', 1)
        man.write_text(m)
    print(f"{app}: icon for {name}")

if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    if len(sys.argv) < 3 and not FONT:
        sys.exit("set RN_ICON_FONT to the Onest Bold font file (or pass an icon.png)")
    main()
