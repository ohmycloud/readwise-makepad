#!/usr/bin/env python3
"""Subset LXGWWenKaiRegular.ttf to Simplified Chinese + app/vocab symbols.

Drops Traditional-only CJK, Japanese Kana/Kanji, Korean Hangul, and CJK Ext-A..F
(~36.5k -> ~8.1k glyphs; 19.1 MB -> ~3.5 MB raw / 11.8 MB -> ~2.2 MB compressed)
while preserving full GB2312 Simplified Chinese, Chinese punctuation, IPA
phonetics, and every character present in ReadWise's built-in vocabularies and UI.
"""

from __future__ import annotations

import glob
import hashlib
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path


def is_japanese_or_korean(cp: int) -> bool:
    return (
        0x3040 <= cp <= 0x30FF  # Hiragana & Katakana
        or 0x31F0 <= cp <= 0x31FF  # Katakana Phonetic Extensions
        or 0x1100 <= cp <= 0x11FF  # Hangul Jamo
        or 0x3130 <= cp <= 0x318F  # Hangul Compatibility Jamo
        or 0xA960 <= cp <= 0xA97F  # Hangul Jamo Extended-A
        or 0xAC00 <= cp <= 0xD7FF  # Hangul Syllables & Jamo Extended-B
        or 0x3100 <= cp <= 0x312F  # Bopomofo
    )


def collect_codepoints(project_dir: Path) -> list[int]:
    keep: set[int] = set()

    # ASCII, Latin-1/Extended, IPA Extensions, Spacing Modifiers, Combining Marks
    keep.update(range(0x0020, 0x007F))
    keep.update(range(0x00A0, 0x0370))
    # General Punctuation, Arrows, Dingbats (✓ etc.)
    keep.update(range(0x2000, 0x2070))
    keep.update(range(0x2190, 0x2200))
    keep.update(range(0x2700, 0x27C0))

    # GB2312 Simplified Chinese (6,763 hanzi) + standard Chinese punctuation/fullwidth
    for b1 in range(0xA1, 0xF8):
        for b2 in range(0xA1, 0xFF):
            try:
                ch = bytes([b1, b2]).decode("gb2312")
            except UnicodeDecodeError:
                continue
            cp = ord(ch)
            if is_japanese_or_korean(cp):
                continue
            if (
                0x4E00 <= cp <= 0x9FFF
                or 0x3000 <= cp <= 0x303F
                or 0xFF00 <= cp <= 0xFFEF
                or 0x2000 <= cp <= 0x206F
            ):
                keep.add(cp)

    # Guarantee 100% coverage for built-in dictionaries/glosses and UI strings
    for vocab_file in sorted(glob.glob(str(project_dir / "core/src/vocab/data/*.json"))):
        with open(vocab_file, encoding="utf-8") as f:
            for ch in f.read():
                cp = ord(ch)
                if 0x0020 <= cp <= 0xFFFF and not is_japanese_or_korean(cp):
                    keep.add(cp)

    for src_root in ("app/src", "core/src", "web/src"):
        root_path = project_dir / src_root
        if not root_path.is_dir():
            continue
        for dirpath, _, filenames in os.walk(root_path):
            for fn in filenames:
                if not (fn.endswith(".rs") or fn.endswith(".ftl")):
                    continue
                with open(os.path.join(dirpath, fn), encoding="utf-8", errors="ignore") as f:
                    for ch in f.read():
                        cp = ord(ch)
                        # Only add non-CJK symbols/IPA from source; keep CJK strictly
                        # Simplified (GB2312 + vocab dictionaries) so test fixtures with
                        # Traditional characters don't pull them back in.
                        if (
                            0x0020 <= cp <= 0xFFFF
                            and not (0x4E00 <= cp <= 0x9FFF)
                            and not is_japanese_or_korean(cp)
                        ):
                            keep.add(cp)

    return sorted(keep)


def subset_font(src_ttf: Path, dst_ttf: Path, project_dir: Path) -> None:
    codepoints = collect_codepoints(project_dir)
    unicodes_str = ",".join(f"U+{cp:04X}" for cp in codepoints)

    hasher = hashlib.sha256()
    hasher.update(src_ttf.read_bytes())
    hasher.update(unicodes_str.encode("ascii"))
    cache_key = hasher.hexdigest()[:16]

    cache_dir = project_dir / "target/font-cache"
    cache_dir.mkdir(parents=True, exist_ok=True)
    cached_ttf = cache_dir / f"{src_ttf.stem}-sc-{cache_key}{src_ttf.suffix}"

    if not cached_ttf.is_file():
        hb_subset = shutil.which("hb-subset")
        pyftsubset = shutil.which("pyftsubset")
        if not hb_subset and not pyftsubset:
            raise SystemExit(
                "Error: neither 'hb-subset' (harfbuzz) nor 'pyftsubset' (fonttools) "
                "was found in PATH. Install harfbuzz (`brew install harfbuzz`) or fonttools."
            )

        with tempfile.NamedTemporaryFile(
            dir=cache_dir, prefix=f".{cached_ttf.name}.", suffix=".tmp", delete=False
        ) as tmp:
            tmp_path = Path(tmp.name)

        try:
            if hb_subset:
                subprocess.check_call(
                    [
                        hb_subset,
                        str(src_ttf),
                        f"--output-file={tmp_path}",
                        f"--unicodes={unicodes_str}",
                    ]
                )
            else:
                subprocess.check_call(
                    [
                        pyftsubset,
                        str(src_ttf),
                        f"--output-file={tmp_path}",
                        f"--unicodes={unicodes_str}",
                        "--layout-features=*",
                        "--name-IDs=*",
                        "--notdef-glyph",
                        "--notdef-outline",
                    ]
                )

            header = tmp_path.read_bytes()[:4]
            if header not in (b"\x00\x01\x00\x00", b"OTTO", b"true"):
                raise SystemExit(f"Invalid subset font output header: {header!r}")
            # Verify maxp glyph count is sensible
            out_bytes = tmp_path.read_bytes()
            _, num_tables = struct.unpack(">IH", out_bytes[:6])
            glyphs = 0
            for i in range(num_tables):
                tag, _, off, _ = struct.unpack(
                    ">4sIII", out_bytes[12 + i * 16 : 12 + (i + 1) * 16]
                )
                if tag == b"maxp":
                    _, glyphs = struct.unpack(">IH", out_bytes[off : off + 6])
                    break
            if glyphs < 6700:
                raise SystemExit(f"Unexpectedly low glyph count in subset font: {glyphs}")

            tmp_path.replace(cached_ttf)
        finally:
            if tmp_path.exists():
                tmp_path.unlink()

    shutil.copyfile(cached_ttf, dst_ttf)
    src_mb = src_ttf.stat().st_size / 1e6
    dst_mb = dst_ttf.stat().st_size / 1e6
    print(
        f"Subsetted {src_ttf.name} (Simplified Chinese only, {len(codepoints)} codepoints): "
        f"{src_mb:.2f} MB -> {dst_mb:.2f} MB"
    )


def main() -> None:
    if len(sys.argv) not in (3, 4):
        raise SystemExit(f"Usage: {sys.argv[0]} <src.ttf> <dst.ttf> [project_dir]")
    src_ttf = Path(sys.argv[1]).resolve()
    dst_ttf = Path(sys.argv[2]).resolve()
    project_dir = (
        Path(sys.argv[3]).resolve()
        if len(sys.argv) == 4
        else Path(__file__).resolve().parent.parent
    )
    if not src_ttf.is_file():
        raise SystemExit(f"Source font not found: {src_ttf}")
    subset_font(src_ttf, dst_ttf, project_dir)


if __name__ == "__main__":
    main()
