#!/usr/bin/env python3
"""Patches generated Dioxus Android Gradle project manifest, FileProvider, versioning, and launcher icons."""

import os
import re
import shutil
import sys
from pathlib import Path
from PIL import Image


def find_project_root(manifest: Path) -> Path:
    cur = manifest.parent
    while cur != cur.parent:
        if (cur / "gradlew").is_file():
            return cur
        cur = cur.parent
    raise RuntimeError(f"Could not locate gradlew above {manifest}")


def patch_manifest(manifest: Path) -> None:
    text = manifest.read_text(encoding="utf-8")

    # Strip old icon/roundIcon/label on <application ...> and reapply canonical attributes
    if 'android:name="android.permission.INTERNET"' not in text:
        text = text.replace(
            "<application",
            '    <uses-permission android:name="android.permission.INTERNET" />\n    <application',
            1,
        )

    if 'android:name="android.permission.REQUEST_INSTALL_PACKAGES"' not in text:
        text = text.replace(
            "<application",
            '    <uses-permission android:name="android.permission.REQUEST_INSTALL_PACKAGES" />\n    <application',
            1,
        )

    # Ensure <application ...> carries clean icon, roundIcon, label, and cleartext flag
    app_tag_match = re.search(r"<application\b([^>]*)>", text, flags=re.DOTALL)
    if not app_tag_match:
        raise RuntimeError("Missing <application> tag in AndroidManifest.xml")

    attrs = app_tag_match.group(1)
    attrs = re.sub(r'\s*android:icon\s*=\s*"[^"]*"', "", attrs)
    attrs = re.sub(r'\s*android:roundIcon\s*=\s*"[^"]*"', "", attrs)
    if "usesCleartextTraffic" not in attrs:
        attrs += '\n        android:usesCleartextTraffic="true"'
    attrs += '\n        android:icon="@mipmap/ic_launcher"'
    attrs += '\n        android:roundIcon="@mipmap/ic_launcher_round"'

    text = text[: app_tag_match.start()] + f"<application{attrs}>" + text[app_tag_match.end() :]

    if "androidx.core.content.FileProvider" not in text:
        provider_xml = (
            '        <provider\n'
            '            android:name="androidx.core.content.FileProvider"\n'
            '            android:authorities="${applicationId}.fileprovider"\n'
            '            android:exported="false"\n'
            '            android:grantUriPermissions="true">\n'
            '            <meta-data\n'
            '                android:name="android.support.FILE_PROVIDER_PATHS"\n'
            '                android:resource="@xml/file_paths" />\n'
            '        </provider>\n'
            '    </application>'
        )
        text = text.replace("</application>", provider_xml, 1)

    # Normalize label unless pointing to @string/app_name (which we also update)
    if 'android:label="' in text and 'android:label="@string/app_name"' not in text:
        text = re.sub(r'android:label="[^"]*"', 'android:label="TG Downloader"', text)

    manifest.write_text(text, encoding="utf-8")


def patch_strings_and_file_paths(res_dir: Path) -> None:
    strings_xml = res_dir / "values" / "strings.xml"
    if strings_xml.is_file():
        s_text = strings_xml.read_text(encoding="utf-8")
        s_text = re.sub(
            r"<string name=\"app_name\">[^<]*</string>",
            '<string name="app_name">TG Downloader</string>',
            s_text,
        )
        strings_xml.write_text(s_text, encoding="utf-8")

    xml_dir = res_dir / "xml"
    xml_dir.mkdir(parents=True, exist_ok=True)
    (xml_dir / "file_paths.xml").write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<paths xmlns:android="http://schemas.android.com/apk/res/android">\n'
        '    <files-path name="internal_updates" path="." />\n'
        '    <cache-path name="internal_cache" path="." />\n'
        '    <external-files-path name="external_updates" path="." />\n'
        "</paths>\n",
        encoding="utf-8",
    )


def patch_gradle_files(proj_dir: Path, version_code: int, version_name: str) -> None:
    for gradle_name in ("build.gradle", "build.gradle.kts"):
        gf = proj_dir / "app" / gradle_name
        if not gf.is_file():
            continue
        g_text = gf.read_text(encoding="utf-8")
        g_text = re.sub(
            r"versionCode\s*=?\s*\d+",
            f"versionCode = {version_code}",
            g_text,
        )
        g_text = re.sub(
            r'versionName\s*=?\s*"[^"]+"',
            f'versionName = "{version_name}"',
            g_text,
        )
        if "androidx.core:core" not in g_text:
            g_text = re.sub(
                r"dependencies\s*\{",
                'dependencies {\n    implementation("androidx.core:core:1.13.1")',
                g_text,
                count=1,
            )
        gf.write_text(g_text, encoding="utf-8")


def install_icons(res_dir: Path, icon_path: Path) -> None:
    if not icon_path.is_file():
        print(f"Warning: {icon_path} not found, skipping icon generation")
        return

    print("Existing res/ launcher files before patch:")
    for p in sorted(res_dir.rglob("ic_launcher*")):
        print(f"  removing {p.relative_to(res_dir)}")
        if p.is_file():
            p.unlink()

    for d in list(res_dir.glob("mipmap-*")):
        if d.is_dir():
            shutil.rmtree(d)

    img = Image.open(icon_path).convert("RGBA")
    w, h = img.size
    side = min(w, h)
    if w != h:
        left = (w - side) // 2
        top = (h - side) // 2
        img = img.crop((left, top, left + side, top + side))

    # Sample background tint inside dark slate backdrop so adaptive icon mask blends seamlessly
    sample_x = min(20, img.width - 1)
    sample_y = min(20, img.height - 1)
    bg_r, bg_g, bg_b, _ = img.getpixel((sample_x, sample_y))
    bg_hex = f"#{bg_r:02x}{bg_g:02x}{bg_b:02x}"

    densities = {
        "mipmap-mdpi": 48,
        "mipmap-hdpi": 72,
        "mipmap-xhdpi": 96,
        "mipmap-xxhdpi": 144,
        "mipmap-xxxhdpi": 192,
    }
    for folder, px in densities.items():
        d_dir = res_dir / folder
        d_dir.mkdir(parents=True, exist_ok=True)
        resized = img.resize((px, px), Image.Resampling.LANCZOS)
        resized.save(d_dir / "ic_launcher.png", format="PNG", optimize=True)
        resized.save(d_dir / "ic_launcher_round.png", format="PNG", optimize=True)

    # Adaptive Icon (API 26+): centered inside 432x432 with soft outer fade so edges blend seamlessly
    fg_size = 340
    fg_inner = img.resize((fg_size, fg_size), Image.Resampling.LANCZOS)
    # Apply subtle 20px smooth alpha feather near outer boundary of fg_inner
    mask = Image.new("L", (fg_size, fg_size), 255)
    feather = 22
    px_mask = mask.load()
    for y in range(fg_size):
        dy = min(y, fg_size - 1 - y)
        for x in range(fg_size):
            dx = min(x, fg_size - 1 - x)
            edge_dist = min(dx, dy)
            if edge_dist < feather:
                px_mask[x, y] = int(255 * (edge_dist / feather))
    fg_inner.putalpha(mask)

    fg_canvas = Image.new("RGBA", (432, 432), (bg_r, bg_g, bg_b, 0))
    offset = (432 - fg_size) // 2
    fg_canvas.paste(fg_inner, (offset, offset), fg_inner)

    drawable_dir = res_dir / "drawable-nodpi"
    drawable_dir.mkdir(parents=True, exist_ok=True)
    fg_canvas.save(drawable_dir / "ic_launcher_foreground.png", format="PNG", optimize=True)

    values_dir = res_dir / "values"
    values_dir.mkdir(parents=True, exist_ok=True)
    (values_dir / "ic_launcher_background.xml").write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        "<resources>\n"
        f'    <color name="ic_launcher_background">{bg_hex}</color>\n'
        "</resources>\n",
        encoding="utf-8",
    )

    anydpi_dir = res_dir / "mipmap-anydpi-v26"
    anydpi_dir.mkdir(parents=True, exist_ok=True)
    adaptive_xml = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
        '    <background android:drawable="@color/ic_launcher_background" />\n'
        '    <foreground android:drawable="@drawable/ic_launcher_foreground" />\n'
        "</adaptive-icon>\n"
    )
    (anydpi_dir / "ic_launcher.xml").write_text(adaptive_xml, encoding="utf-8")
    (anydpi_dir / "ic_launcher_round.xml").write_text(adaptive_xml, encoding="utf-8")
    print(f"Installed PNG mipmaps + Adaptive icon (background={bg_hex})")


def main() -> None:
    if len(sys.argv) < 5:
        print("Usage: patch_android.py <manifest_path> <icon_path> <version_code> <version_name>")
        sys.exit(1)

    manifest = Path(sys.argv[1]).resolve()
    icon_path = Path(sys.argv[2]).resolve()
    version_code = int(sys.argv[3])
    version_name = sys.argv[4]

    proj_dir = find_project_root(manifest)
    res_dir = manifest.parent / "res"

    patch_manifest(manifest)
    patch_strings_and_file_paths(res_dir)
    patch_gradle_files(proj_dir, version_code, version_name)
    install_icons(res_dir, icon_path)
    print(f"Patched Android project at {proj_dir} (versionCode={version_code}, versionName={version_name})")


if __name__ == "__main__":
    main()
