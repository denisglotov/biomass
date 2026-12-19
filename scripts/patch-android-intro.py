#!/usr/bin/env python3
"""Inject IntroActivity as the Android launcher activity before Macroquad's MainActivity.

Patches AndroidManifest.xml, compiles android/IntroActivity.java into the build obj dir,
and regenerates classes.dex so both debug APKs and release AABs include the intro movie.
"""

import glob
import os
import re
import subprocess
import sys
import tempfile


def find_android_home() -> str:
    for var in ("ANDROID_HOME", "ANDROID_SDK_ROOT"):
        val = os.environ.get(var)
        if val and os.path.isdir(val):
            return val
    return "/opt/homebrew/share/android-commandlinetools"


def latest_path(pattern: str) -> str:
    matches = sorted(glob.glob(pattern))
    if not matches:
        sys.exit(f"Could not find required Android SDK file matching: {pattern}")
    return matches[-1]


def patch_manifest(manifest_path: str) -> str:
    with open(manifest_path, "r", encoding="utf-8") as f:
        content = f.read()

    m_pkg = re.search(r'package="([^"]+)"', content)
    if not m_pkg:
        sys.exit(f"Could not read package name from {manifest_path}")
    package_name = m_pkg.group(1)

    if 'android:name=".IntroActivity"' not in content:
        # Remove launcher intent-filter from MainActivity and attach it to IntroActivity
        content = re.sub(
            r'\s*<intent-filter>.*?</intent-filter>',
            "",
            content,
            count=1,
            flags=re.DOTALL,
        )
        intro_activity = (
            '\n        <activity\n'
            '                android:name=".IntroActivity"\n'
            '                android:configChanges="orientation|keyboardHidden|screenSize"\n'
            '                android:theme="@android:style/Theme.Black.NoTitleBar.Fullscreen"\n'
            '                android:exported="true" >\n'
            '            <intent-filter>\n'
            '                <action android:name="android.intent.action.MAIN" />\n'
            '                <category android:name="android.intent.category.LAUNCHER" />\n'
            '                <category android:name="android.intent.category.LEANBACK_LAUNCHER" />\n'
            '            </intent-filter>\n'
            '        </activity>\n'
        )
        content = content.replace("</application>", intro_activity + "    </application>")
        with open(manifest_path, "w", encoding="utf-8") as f:
            f.write(content)
        print(f"==> Patched IntroActivity launcher into {manifest_path}")

    return package_name


def compile_intro_activity(bin_dir: str, package_name: str, repo_root: str) -> None:
    android_home = find_android_home()
    android_jar = latest_path(os.path.join(android_home, "platforms", "android-*", "android.jar"))
    d8_cmd = latest_path(os.path.join(android_home, "build-tools", "*", "d8"))

    template_path = os.path.join(repo_root, "android", "IntroActivity.java")
    with open(template_path, "r", encoding="utf-8") as f:
        source = f.read().replace("__PACKAGE__", package_name)

    obj_dir = os.path.join(bin_dir, "build", "obj")
    if not os.path.isdir(obj_dir):
        sys.exit(f"Missing compiled Java object directory: {obj_dir}")

    with tempfile.TemporaryDirectory() as tmp:
        pkg_dir = os.path.join(tmp, *package_name.split("."))
        os.makedirs(pkg_dir, exist_ok=True)
        src_file = os.path.join(pkg_dir, "IntroActivity.java")
        with open(src_file, "w", encoding="utf-8") as f:
            f.write(source)

        subprocess.run(
            ["javac", "--release", "8", "-cp", f"{android_jar}:{obj_dir}", "-d", obj_dir, src_file],
            check=True,
        )

    class_files = sorted(glob.glob(os.path.join(obj_dir, "**", "*.class"), recursive=True))
    subprocess.run(
        [d8_cmd, "--min-api", "23", "--lib", android_jar, "--output", bin_dir] + class_files,
        check=True,
    )
    print(f"==> Compiled IntroActivity and updated {os.path.join(bin_dir, 'classes.dex')}")


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit("Usage: patch-android-intro.py <path-to-bin-dir>")
    bin_dir = os.path.abspath(sys.argv[1])
    manifest_path = os.path.join(bin_dir, "AndroidManifest.xml")
    if not os.path.isfile(manifest_path):
        sys.exit(f"Missing AndroidManifest.xml in {bin_dir}")

    repo_root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    package_name = patch_manifest(manifest_path)
    compile_intro_activity(bin_dir, package_name, repo_root)


if __name__ == "__main__":
    main()
