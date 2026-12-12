#!/usr/bin/env python3
"""Documentation drift guard and IE table generator for rs-pfcp.

Usage:
  python3 scripts/check-docs.py --generate-ie-table
  python3 scripts/check-docs.py --check
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:  # Python < 3.11 fallback
    tomllib = None  # type: ignore[assignment]

ROOT = Path(__file__).resolve().parent.parent
CARGO_TOML_PATH = ROOT / "Cargo.toml"
IE_MOD_PATH = ROOT / "src" / "ie" / "mod.rs"
MSG_MOD_PATH = ROOT / "src" / "message" / "mod.rs"
IE_SUPPORT_PATH = ROOT / "docs" / "reference" / "ie-support.md"
MESSAGES_DOC_PATH = ROOT / "docs" / "reference" / "messages.md"

MODULE_OVERRIDES: dict[str, str | None] = {
    "Fteid": "f_teid",
    "UsageReportWithinSessionModificationResponse": "usage_report_smr",
    "UsageReportWithinSessionDeletionResponse": "usage_report_sdr",
    "UsageReportWithinSessionReportRequest": "usage_report_srr",
    "TgppInterfaceType": "three_gpp_interface_type",
    "UeLinkSpecificIpAddress": "link_specific_multipath_ip_address",
    "UserPlaneIpResourceInformation": None,
}

BANNED_TOKENS = [
    "PfcpHeader",
    "PfcpMessage",
    "EnterpriseIe",
    "VendorIeRegistry",
    "IeMarshal",
    "IeError",
    "marshal_to",
    "find_ie(",
    "find_all_ies(",
    "benchmarks/rust",
    "cargo-tarpaulin",
    "display::format_message",
    "CODE_OF_CONDUCT.md",
]

LINK_RE = re.compile(r"\[[^\]]*\]\(([^)]+)\)")


def to_snake(name: str) -> str:
    return re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower()


def parse_ie_types() -> list[tuple[int, str, str | None]]:
    src = IE_MOD_PATH.read_text(encoding="utf-8")
    enum_match = re.search(r"pub enum IeType\s*\{(.*?)\n\}", src, re.S)
    if not enum_match:
        raise RuntimeError("Could not locate `pub enum IeType` in src/ie/mod.rs")

    entries: list[tuple[int, str, str | None]] = []
    for variant, raw_num in re.findall(
        r"^\s+([A-Z][A-Za-z0-9_]*)\s*=\s*(\d+)", enum_match.group(1), re.M
    ):
        if variant == "Unknown":
            continue
        ie_num = int(raw_num)
        mod_name = (
            MODULE_OVERRIDES[variant]
            if variant in MODULE_OVERRIDES
            else to_snake(variant)
        )
        if mod_name is not None:
            mod_file = ROOT / "src" / "ie" / f"{mod_name}.rs"
            if not mod_file.is_file():
                raise RuntimeError(
                    f"Missing IE module file for {variant} ({ie_num}): {mod_file}"
                )
        entries.append((ie_num, variant, mod_name))

    entries.sort(key=lambda item: item[0])
    return entries


def render_ie_table() -> str:
    entries = parse_ie_types()
    lines = [
        "<!-- Auto-generated from src/ie/mod.rs by scripts/check-docs.py --generate-ie-table. Do not edit manually. -->",
        "",
        "# Information Elements (IE) Support",
        "",
        f"rs-pfcp defines **{len(entries)}** 3GPP TS 29.244 Release 18 `IeType` variants (plus `Unknown = 0`) in [`src/ie/mod.rs`](../../src/ie/mod.rs).",
        "",
        "- **Zero-length payload allowlist** (`Ie::unmarshal()`): only `NetworkInstance` (22), `ApnDnn` (159), and `ForwardingPolicy` (41) permit zero-length payloads. All other zero-length IEs are rejected with `PfcpError::InvalidValue`.",
        "- **Vendor-specific IEs**: use `Ie::new_vendor_specific(raw_type, enterprise_id: u16, payload)`.",
        "",
        "| Type | `IeType` Variant | Module |",
        "|---:|---|---|",
    ]
    for ie_num, variant, mod_name in entries:
        if mod_name is None:
            mod_col = "— (enum only; legacy Rel-15)"
        else:
            mod_col = f"[`src/ie/{mod_name}.rs`](../../src/ie/{mod_name}.rs)"
        lines.append(f"| {ie_num} | `{variant}` | {mod_col} |")
    lines.append("")
    return "\n".join(lines)


def parse_msg_types() -> list[str]:
    src = MSG_MOD_PATH.read_text(encoding="utf-8")
    enum_match = re.search(r"pub enum MsgType\s*\{(.*?)\n\}", src, re.S)
    if not enum_match:
        raise RuntimeError("Could not locate `pub enum MsgType` in src/message/mod.rs")
    variants = re.findall(
        r"^\s+([A-Z][A-Za-z0-9_]*)\s*=\s*\d+", enum_match.group(1), re.M
    )
    return [v for v in variants if v != "Unknown"]


def iter_doc_files() -> list[Path]:
    try:
        out = subprocess.run(
            ["git", "ls-files", "*.md", "llms.txt"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        return sorted(
            ROOT / p
            for p in out.splitlines()
            if (ROOT / p).is_file() and not (ROOT / p).is_symlink()
        )
    except (subprocess.CalledProcessError, FileNotFoundError):
        print(
            "note: 'git ls-files' unavailable; falling back to filesystem walk",
            file=sys.stderr,
        )
        skip_dirs = {".git", "target", "node_modules", ".agents"}
        files: list[Path] = []
        for dirpath, dirnames, filenames in os.walk(ROOT):
            dirnames[:] = [
                d for d in dirnames if d not in skip_dirs and not (Path(dirpath) / d).is_symlink()
            ]
            for name in filenames:
                if name == "llms.txt" or name.endswith(".md"):
                    p = Path(dirpath) / name
                    if p.is_file() and not p.is_symlink():
                        files.append(p)
        return sorted(files)


def read_cargo_metadata() -> tuple[str, str, list[str]]:
    raw = CARGO_TOML_PATH.read_text(encoding="utf-8")
    if tomllib is not None:
        data = tomllib.loads(raw)
        version = str(data["package"]["version"])
        msrv = str(data["package"]["rust-version"])
        display_deps = [str(x) for x in data["features"]["display"]]
        return version, msrv, display_deps

    ver_m = re.search(r'^version\s*=\s*"([^"]+)"', raw, re.M)
    msrv_m = re.search(r'^rust-version\s*=\s*"([^"]+)"', raw, re.M)
    disp_m = re.search(r"^display\s*=\s*\[([^\]]*)\]", raw, re.M)
    if not (ver_m and msrv_m and disp_m):
        raise RuntimeError("Could not parse version/rust-version/display from Cargo.toml")
    display_deps = re.findall(r'"([^"]+)"', disp_m.group(1))
    return ver_m.group(1), msrv_m.group(1), display_deps


def check_cargo_metadata() -> list[str]:
    version, msrv, display_deps = read_cargo_metadata()
    ie_count = len(parse_ie_types())
    errors: list[str] = []

    checks: list[tuple[str, list[str]]] = [
        ("AGENTS.md", [version, f"MSRV `{msrv}`", *display_deps]),
        ("llms.txt", [version, f"MSRV `{msrv}`"]),
        ("README.md", [version, f"{ie_count} Information Elements"]),
        ("docs/reference/api-cheatsheet.md", [version, f"MSRV `{msrv}`", *display_deps]),
        ("docs/reference/api-stability.md", [msrv, *display_deps]),
    ]
    for rel_path, expected_tokens in checks:
        p = ROOT / rel_path
        if not p.is_file():
            errors.append(f"Missing expected doc file for Cargo.toml sync check: {rel_path}")
            continue
        text = p.read_text(encoding="utf-8")
        for token in expected_tokens:
            if token not in text:
                errors.append(
                    f"{rel_path}: out of sync with Cargo.toml (missing `{token}`)"
                )
    return errors


def check_links(doc_files: list[Path]) -> list[str]:
    errors: list[str] = []
    for path in doc_files:
        rel_src = path.relative_to(ROOT)
        in_code = False
        for lineno, line in enumerate(
            path.read_text(encoding="utf-8", errors="replace").splitlines(), 1
        ):
            if line.strip().startswith("```"):
                in_code = not in_code
                continue
            if in_code:
                continue
            for target in LINK_RE.findall(line):
                target = target.strip().split()[0]
                if target.startswith(("http://", "https://", "mailto:", "#")):
                    continue
                target_path = target.split("#")[0]
                if not target_path:
                    continue
                resolved = (path.parent / target_path).resolve()
                if not resolved.exists():
                    errors.append(f"{rel_src}:{lineno}: broken link -> {target}")
    return errors


def check_ie_table() -> list[str]:
    if not IE_SUPPORT_PATH.is_file():
        return [f"Missing generated file: {IE_SUPPORT_PATH.relative_to(ROOT)}"]
    expected = render_ie_table()
    actual = IE_SUPPORT_PATH.read_text(encoding="utf-8")
    if actual != expected:
        return [
            f"{IE_SUPPORT_PATH.relative_to(ROOT)} is out of sync with src/ie/mod.rs; "
            "run `python3 scripts/check-docs.py --generate-ie-table`"
        ]
    return []


def check_messages_doc() -> list[str]:
    if not MESSAGES_DOC_PATH.is_file():
        return [f"Missing file: {MESSAGES_DOC_PATH.relative_to(ROOT)}"]
    text = MESSAGES_DOC_PATH.read_text(encoding="utf-8")
    missing = [v for v in parse_msg_types() if v not in text]
    if missing:
        return [
            f"{MESSAGES_DOC_PATH.relative_to(ROOT)} missing MsgType variant(s): {', '.join(missing)}"
        ]
    return []


def check_banned_tokens(doc_files: list[Path]) -> list[str]:
    errors: list[str] = []
    for path in doc_files:
        rel = path.relative_to(ROOT)
        if str(rel) == "CHANGELOG.md":
            continue
        for lineno, line in enumerate(
            path.read_text(encoding="utf-8", errors="replace").splitlines(), 1
        ):
            for tok in BANNED_TOKENS:
                if tok in line:
                    errors.append(f"{rel}:{lineno}: banned stale/fictional token `{tok}`")
    return errors


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument(
        "--generate-ie-table",
        action="store_true",
        help="Generate docs/reference/ie-support.md from src/ie/mod.rs",
    )
    group.add_argument(
        "--check",
        action="store_true",
        help="Verify markdown links, IE table freshness, message coverage, Cargo.toml sync, and banned tokens",
    )
    args = parser.parse_args()

    if args.generate_ie_table:
        content = render_ie_table()
        IE_SUPPORT_PATH.parent.mkdir(parents=True, exist_ok=True)
        IE_SUPPORT_PATH.write_text(content, encoding="utf-8")
        entries = parse_ie_types()
        print(f"Generated {IE_SUPPORT_PATH.relative_to(ROOT)} ({len(entries)} IEs)")
        return 0

    doc_files = iter_doc_files()
    errors: list[str] = []
    errors.extend(check_links(doc_files))
    errors.extend(check_ie_table())
    errors.extend(check_messages_doc())
    errors.extend(check_cargo_metadata())
    errors.extend(check_banned_tokens(doc_files))

    if errors:
        print(f"Documentation check failed with {len(errors)} issue(s):", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    ie_count = len(parse_ie_types())
    msg_count = len(parse_msg_types())
    print(
        f"Docs check passed: {len(doc_files)} doc files, 0 broken links, "
        f"{ie_count} IEs synced, {msg_count}/{msg_count} messages documented, "
        "Cargo.toml metadata synced, 0 banned tokens."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
