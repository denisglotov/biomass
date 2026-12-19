#!/usr/bin/env python3
"""Configure IntroActivity launcher, cutout insets, and predictive back for Android builds.

Patches AndroidManifest.xml and MainActivity.java, compiles IntroActivity.java alongside the
patched MainActivity.java into the build obj dir, and regenerates classes.dex.
"""

import glob
import os
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

ANDROID_NS = "http://schemas.android.com/apk/res/android"
ET.register_namespace("android", ANDROID_NS)


def android_attr(name: str) -> str:
    return f"{{{ANDROID_NS}}}{name}"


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
    tree = ET.parse(manifest_path)
    root = tree.getroot()
    package_name = root.attrib.get("package")
    if not package_name:
        sys.exit(f"Could not read package name from {manifest_path}")

    app = root.find("application")
    if app is None:
        sys.exit(f"Missing <application> element in {manifest_path}")

    changed = False

    # Remove launcher intent-filter specifically from MainActivity
    for activity in app.findall("activity"):
        if activity.attrib.get(android_attr("name")) != ".MainActivity":
            continue
        for intent_filter in list(activity.findall("intent-filter")):
            is_launcher = any(
                cat.attrib.get(android_attr("name"))
                in (
                    "android.intent.category.LAUNCHER",
                    "android.intent.category.LEANBACK_LAUNCHER",
                )
                for cat in intent_filter.findall("category")
            )
            if is_launcher:
                activity.remove(intent_filter)
                changed = True

    # Add IntroActivity if absent
    has_intro = any(
        activity.attrib.get(android_attr("name")) == ".IntroActivity"
        for activity in app.findall("activity")
    )
    if not has_intro:
        intro = ET.SubElement(
            app,
            "activity",
            {
                android_attr("name"): ".IntroActivity",
                android_attr("configChanges"): (
                    "orientation|keyboardHidden|screenSize|screenLayout"
                    "|smallestScreenSize|uiMode|density"
                ),
                android_attr("theme"): "@android:style/Theme.Black.NoTitleBar.Fullscreen",
                android_attr("exported"): "true",
            },
        )
        intent_filter = ET.SubElement(intro, "intent-filter")
        ET.SubElement(
            intent_filter, "action", {android_attr("name"): "android.intent.action.MAIN"}
        )
        ET.SubElement(
            intent_filter,
            "category",
            {android_attr("name"): "android.intent.category.LAUNCHER"},
        )
        ET.SubElement(
            intent_filter,
            "category",
            {android_attr("name"): "android.intent.category.LEANBACK_LAUNCHER"},
        )
        changed = True

    if changed:
        ET.indent(tree, space="    ")
        tree.write(manifest_path, encoding="utf-8", xml_declaration=True)
        print(f"==> Patched IntroActivity launcher into {manifest_path}")

    return package_name


def patch_main_activity(bin_dir: str, package_name: str) -> str:
    main_path = os.path.join(bin_dir, *package_name.split("."), "MainActivity.java")
    if not os.path.isfile(main_path):
        sys.exit(f"Missing generated MainActivity.java: {main_path}")

    with open(main_path, "r", encoding="utf-8") as f:
        source = f.read()

    changed = False

    # 1. Include display cutout insets alongside system bars on API 30+
    old_insets = "insets.getInsets(WindowInsets.Type.systemBars())"
    new_insets = "insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout())"
    if old_insets in source:
        source = source.replace(old_insets, new_insets)
        changed = True

    # 2. Forward Android Back and API 33+ predictive back to Rust (KeyCode::Back)
    marker = "/* BIOMASS_BACK_PATCH */"
    if marker not in source:
        old_on_create = "QuadNative.activityOnCreate(this);"
        new_on_create = (
            "QuadNative.activityOnCreate(this);\n"
            f"        {marker}\n"
            "        if (Build.VERSION.SDK_INT >= 33) {\n"
            "            backCallbackHandle = Api33Back.register(this);\n"
            "        }"
        )
        if old_on_create not in source:
            sys.exit(f"Unexpected MainActivity.java template (missing {old_on_create})")
        source = source.replace(old_on_create, new_on_create, 1)

        old_destroy = "QuadNative.activityOnDestroy();"
        new_destroy = (
            "if (Build.VERSION.SDK_INT >= 33 && backCallbackHandle != null) {\n"
            "            Api33Back.unregister(this, backCallbackHandle);\n"
            "            backCallbackHandle = null;\n"
            "        }\n"
            "        QuadNative.activityOnDestroy();"
        )
        if old_destroy not in source:
            sys.exit(f"Unexpected MainActivity.java template (missing {old_destroy})")
        source = source.replace(old_destroy, new_destroy, 1)

        old_back = (
            "    @Override\n"
            "    public void onBackPressed() {\n"
            '        Log.w("SAPP", "onBackPressed");\n'
            "\n"
            "        // TODO: here is the place to handle request_quit/order_quit/cancel_quit\n"
            "\n"
            "        super.onBackPressed();\n"
            "    }"
        )
        new_back = (
            "    private Object backCallbackHandle;\n"
            "\n"
            "    private static final class Api33Back {\n"
            "        static Object register(final Activity activity) {\n"
            "            android.window.OnBackInvokedCallback cb = new android.window.OnBackInvokedCallback() {\n"
            "                @Override\n"
            "                public void onBackInvoked() {\n"
            "                    dispatchBackKey();\n"
            "                }\n"
            "            };\n"
            "            activity.getOnBackInvokedDispatcher().registerOnBackInvokedCallback(\n"
            "                    android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, cb\n"
            "            );\n"
            "            return cb;\n"
            "        }\n"
            "\n"
            "        static void unregister(final Activity activity, Object handle) {\n"
            "            activity.getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(\n"
            "                    (android.window.OnBackInvokedCallback) handle\n"
            "            );\n"
            "        }\n"
            "    }\n"
            "\n"
            "    private static void dispatchBackKey() {\n"
            "        QuadNative.surfaceOnKeyDown(KeyEvent.KEYCODE_BACK);\n"
            "        QuadNative.surfaceOnKeyUp(KeyEvent.KEYCODE_BACK);\n"
            "    }\n"
            "\n"
            "    @Override\n"
            "    public void onBackPressed() {\n"
            "        dispatchBackKey();\n"
            "    }"
        )
        if old_back not in source:
            sys.exit("Unexpected MainActivity.java template (missing onBackPressed)")
        source = source.replace(old_back, new_back, 1)
        changed = True

    if changed:
        with open(main_path, "w", encoding="utf-8") as f:
            f.write(source)
        print(f"==> Patched cutout insets and predictive back into {main_path}")

    return main_path


def compile_activities(
    bin_dir: str, package_name: str, repo_root: str, main_activity_src: str
) -> None:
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
        intro_src = os.path.join(pkg_dir, "IntroActivity.java")
        with open(intro_src, "w", encoding="utf-8") as f:
            f.write(source)

        subprocess.run(
            [
                "javac",
                "--release",
                "8",
                "-cp",
                f"{android_jar}:{obj_dir}",
                "-d",
                obj_dir,
                main_activity_src,
                intro_src,
            ],
            check=True,
        )

    class_files = sorted(glob.glob(os.path.join(obj_dir, "**", "*.class"), recursive=True))
    subprocess.run(
        [d8_cmd, "--min-api", "24", "--lib", android_jar, "--output", bin_dir] + class_files,
        check=True,
    )
    print(f"==> Compiled IntroActivity + MainActivity and updated {os.path.join(bin_dir, 'classes.dex')}")


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit("Usage: patch-android-intro.py <path-to-bin-dir>")
    bin_dir = os.path.abspath(sys.argv[1])
    manifest_path = os.path.join(bin_dir, "AndroidManifest.xml")
    if not os.path.isfile(manifest_path):
        sys.exit(f"Missing AndroidManifest.xml in {bin_dir}")

    repo_root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    package_name = patch_manifest(manifest_path)
    main_activity_src = patch_main_activity(bin_dir, package_name)
    compile_activities(bin_dir, package_name, repo_root, main_activity_src)


if __name__ == "__main__":
    main()
