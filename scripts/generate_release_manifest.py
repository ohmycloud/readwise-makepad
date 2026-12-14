#!/usr/bin/env python3
"""Generate SHA256SUMS.txt, latest.json (self-update manifest), and RELEASE-NOTES.md."""

from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import pathlib
from urllib.parse import quote

PACKAGE_SUFFIXES = (".zip", ".tar.gz", ".apk", ".aab", ".ipa")


def sha256_file(path: pathlib.Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def is_package_file(path: pathlib.Path) -> bool:
    return path.is_file() and any(path.name.endswith(s) for s in PACKAGE_SUFFIXES)


def format_size(num_bytes: int) -> str:
    if num_bytes >= 1024 * 1024:
        return f"{num_bytes / (1024 * 1024):.1f} MB"
    if num_bytes >= 1024:
        return f"{num_bytes / 1024:.1f} KB"
    return f"{num_bytes} B"


def build_manifest(
    dist_dir: pathlib.Path,
    repo: str,
    tag: str,
    version: str,
    published_at: str,
    allow_partial: bool = False,
) -> tuple[dict, list[tuple[str, str]], str]:
    repo = repo.strip("/")
    tag_q = quote(tag, safe="")
    download_base = f"https://github.com/{repo}/releases/download/{tag_q}"
    release_url = f"https://github.com/{repo}/releases/tag/{tag_q}"

    package_files = sorted(
        (p for p in dist_dir.iterdir() if is_package_file(p)),
        key=lambda p: p.name,
    )
    if not package_files:
        raise SystemExit(f"No release packages found in {dist_dir}")

    file_meta: dict[str, tuple[str, int]] = {}
    checksums: list[tuple[str, str]] = []
    for path in package_files:
        size = path.stat().st_size
        if size == 0:
            raise SystemExit(f"Release package is empty: {path}")
        digest = sha256_file(path)
        file_meta[path.name] = (digest, size)
        checksums.append((digest, path.name))

    ios_signed_name = f"ReadWise-iOS-arm64-{version}-signed.ipa"
    ios_unsigned_name = f"ReadWise-iOS-arm64-{version}-unsigned.ipa"
    if ios_signed_name in file_meta:
        ios_file = ios_signed_name
        ios_signed = True
    else:
        ios_file = ios_unsigned_name
        ios_signed = False

    platform_specs = [
        (
            "windows-x64",
            f"ReadWise-windows-x64-{version}.zip",
            {"os": "windows", "arch": "x86_64", "format": "zip", "label": "Windows (x64)"},
        ),
        (
            "linux-x86_64",
            f"ReadWise-linux-x86_64-{version}.tar.gz",
            {"os": "linux", "arch": "x86_64", "format": "tar.gz", "label": "Linux (x86_64)"},
        ),
        (
            "macos-arm64",
            f"ReadWise-macOS-arm64-{version}.zip",
            {"os": "macos", "arch": "aarch64", "format": "zip", "label": "macOS (Apple Silicon)"},
        ),
        (
            "macos-x86_64",
            f"ReadWise-macOS-x86_64-{version}.zip",
            {"os": "macos", "arch": "x86_64", "format": "zip", "label": "macOS (Intel)"},
        ),
        (
            "android-aarch64",
            f"ReadWise-android-aarch64-{version}.apk",
            {"os": "android", "arch": "aarch64", "format": "apk", "label": "Android (arm64)"},
        ),
        (
            "ios-arm64",
            ios_file,
            {
                "os": "ios",
                "arch": "aarch64",
                "format": "ipa",
                "signed": ios_signed,
                "label": "iOS (arm64)",
            },
        ),
    ]

    platforms: dict[str, dict] = {}
    missing: list[str] = []
    table_rows: list[str] = []

    for key, filename, info in platform_specs:
        if filename not in file_meta:
            missing.append(f"{key} ({filename})")
            continue
        digest, size = file_meta[filename]
        url = f"{download_base}/{quote(filename, safe='')}"
        entry: dict = {
            "file": filename,
            "format": info["format"],
            "os": info["os"],
            "arch": info["arch"],
            "url": url,
            "sha256": digest,
            "size": size,
        }
        if "signed" in info:
            entry["signed"] = info["signed"]
        platforms[key] = entry
        table_rows.append(
            f"| {info['label']} | `{filename}` | {format_size(size)} |"
        )

    if missing and not allow_partial:
        raise SystemExit(
            "Missing expected release packages:\n  - " + "\n  - ".join(missing)
        )

    manifest = {
        "schema_version": 1,
        "version": version,
        "tag": tag,
        "published_at": published_at,
        "release_url": release_url,
        "checksums_url": f"{download_base}/SHA256SUMS.txt",
        "platforms": platforms,
    }

    notes_lines = [
        f"## ReadWise {tag}",
        "",
        "| 平台 | 安装包 | 大小 |",
        "| --- | --- | --- |",
        *table_rows,
        "",
        "### 说明",
        "",
        "- **自更新清单**：`latest.json` 包含各平台下载地址、文件大小与 SHA-256 校验值，供后续应用内自更新使用。",
        "- **校验文件**：可使用 `SHA256SUMS.txt` 核验所有下载包完整性。",
        "- **Linux**：基于 Ubuntu 22.04 构建，需要兼容的 OpenSSL 3、X11/OpenGL 与音频运行库；解压后可直接运行 `./ReadWise` 或执行 `./install-user.sh`。",
        "- **Windows / macOS**：默认 Windows 未签名，macOS 为临时签名（ad-hoc）且未经公证。",
        "- **Android**：APK 默认使用 Makepad 开发签名，仅用于测试分发。",
        "- **iOS**：默认输出未签名真机 IPA，安装前需使用个人或团队 Apple 证书与描述文件重签名，不可直接提交 App Store / TestFlight。",
        "",
    ]
    return manifest, checksums, "\n".join(notes_lines)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist-dir", required=True, type=pathlib.Path)
    parser.add_argument("--repo", required=True)
    parser.add_argument("--tag", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--published-at", default="")
    parser.add_argument("--allow-partial", action="store_true")
    parser.add_argument("--notes-out", type=pathlib.Path, default=None)
    args = parser.parse_args()

    published_at = args.published_at or datetime.datetime.now(
        datetime.timezone.utc
    ).strftime("%Y-%m-%dT%H:%M:%SZ")

    manifest, checksums, notes = build_manifest(
        dist_dir=args.dist_dir,
        repo=args.repo,
        tag=args.tag,
        version=args.version,
        published_at=published_at,
        allow_partial=args.allow_partial,
    )

    sums_path = args.dist_dir / "SHA256SUMS.txt"
    sums_path.write_text(
        "".join(f"{digest}  {name}\n" for digest, name in checksums),
        encoding="utf-8",
    )

    manifest_path = args.dist_dir / "latest.json"
    manifest_path.write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )

    if args.notes_out is not None:
        args.notes_out.write_text(notes, encoding="utf-8")

    print(
        f"Generated {sums_path.name} ({len(checksums)} files) and "
        f"{manifest_path.name} ({len(manifest['platforms'])} platforms) for {args.tag}"
    )


if __name__ == "__main__":
    main()
