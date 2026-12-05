#!/usr/bin/env python3
"""Renames an app's Xcode project from the old template name `App` to the app's name.

    scripts/rename-ios-project.py <app dir> [Name]

Name defaults to `[app] name` in realnative.toml. Renames native/ios/App.xcodeproj, its shared
scheme, the app and UI test targets and their folders (App/ → Name/, AppUITests/ → NameUITests/),
and every reference to them in the project and scheme. File names inside the folders stay
(App.swift, App.entitlements). Run it with Xcode closed; the app's sources are not touched.
"""
import pathlib
import re
import sys


def main() -> None:
    root = pathlib.Path(sys.argv[1]).resolve()
    name = sys.argv[2] if len(sys.argv) > 2 else None
    if name is None:
        m = re.search(r'^name\s*=\s*"([^"]+)"', (root / "realnative.toml").read_text(), re.M)
        if not m:
            sys.exit("no [app] name in realnative.toml: pass the name")
        name = m.group(1)
    if not re.fullmatch(r"[A-Z][A-Za-z0-9]*", name) or name == "App":
        sys.exit(f"`{name}`: a PascalCase name other than App")
    ios = root / "native/ios"
    old = ios / "App.xcodeproj"
    if not old.is_dir():
        sys.exit(f"{old}: not there (already renamed?)")
    for p in [ios / f"{name}.xcodeproj", ios / name, ios / f"{name}UITests"]:
        if p.exists():
            sys.exit(f"{p} already exists")

    def rename(text: str) -> str:
        text = re.sub(r"\bAppUITests\b", f"{name}UITests", text)
        text = re.sub(r"\bApp\.(app|xcodeproj)\b", rf"{name}.\1", text)
        # `App` as a name or a path component (not RealNativeApp, App.swift, UIApplication).
        return re.sub(r"(?<![A-Za-z_])App(?![A-Za-z_.])", name, text)

    files = [old / "project.pbxproj", *(old / "xcshareddata/xcschemes").glob("*.xcscheme")]
    for f in files:
        f.write_text(rename(f.read_text()))
    scheme = old / "xcshareddata/xcschemes/App.xcscheme"
    if scheme.exists():
        scheme.rename(scheme.with_name(f"{name}.xcscheme"))
    old.rename(ios / f"{name}.xcodeproj")
    for folder, new in [("App", name), ("AppUITests", f"{name}UITests")]:
        if (ios / folder).is_dir():
            (ios / folder).rename(ios / new)
    # User data of the old project (window layout, breakpoints) is not worth carrying over.
    print(f"renamed: native/ios/{name}.xcodeproj (scheme and target {name}, tests {name}UITests)")


if __name__ == "__main__":
    main()
