#!/usr/bin/env python3
import sys
import re

if len(sys.argv) < 2:
    print("Usage: patch-android-tv-manifest.py <path-to-AndroidManifest.xml>")
    sys.exit(1)

path = sys.argv[1]
with open(path, "r", encoding="utf-8") as f:
    content = f.read()

# 1. Ensure LEANBACK_LAUNCHER category is in intent-filter
if "android.intent.category.LEANBACK_LAUNCHER" not in content:
    content = re.sub(
        r'(<category\s+android:name="android\.intent\.category\.LAUNCHER"\s*/>)',
        r'\1\n                <category android:name="android.intent.category.LEANBACK_LAUNCHER" />',
        content
    )

# 2. Ensure android:banner is on <application>
if "android:banner" not in content:
    content = re.sub(
        r'<application(\s+)',
        r'<application android:banner="@drawable/tv_banner"\1',
        content,
        count=1
    )

# 3. Ensure TV-critical uses-feature declarations are present
features = [
    '<uses-feature android:name="android.software.leanback" android:required="false" />',
    '<uses-feature android:name="android.hardware.touchscreen" android:required="false" />',
    '<uses-feature android:name="android.hardware.gamepad" android:required="false" />',
]

for feat in features:
    name = re.search(r'android:name="([^"]+)"', feat).group(1)
    if name not in content:
        content = content.replace("</manifest>", f"    {feat}\n</manifest>")

with open(path, "w", encoding="utf-8") as f:
    f.write(content)

print(f"==> Patched Android TV Leanback configurations in {path}")
