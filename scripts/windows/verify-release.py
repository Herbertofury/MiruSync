#!/usr/bin/env python3
"""Verify and extract an exact MiruSync installer/portable Actions artifact."""
import argparse
from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path
import re
import sys
import zipfile

spec = spec_from_file_location("verify_preview", Path(__file__).resolve().parents[1] / "verify-windows-preview.py")
preview = module_from_spec(spec)
spec.loader.exec_module(preview)
MANIFEST = "SHA256SUMS"
RECEIPT = "windows-install-evidence.json"
BASELINE_011_SHA256 = "99ae11a565fafe7dde866b0cae7463611e0673b67b66a0aa1f00b34dd36f5edd"


def verified_assets(path, digest, commit, version, fixture, *, require_upgrade=False):
    preview.require(re.fullmatch(r"[0-9a-f]{64}", digest) is not None, "expected official Actions SHA-256")
    preview.require(re.fullmatch(r"[0-9a-f]{40}", commit) is not None, "expected full source commit")
    preview.require(re.fullmatch(r"(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)", version) is not None, "expected major.minor.patch")
    preview.require(path.stat().st_size <= preview.MAX_ARCHIVE_BYTES, "outer ZIP exceeds verification budget")
    data = path.read_bytes()
    preview.require(preview.sha256(data) == digest, "Actions artifact digest mismatch")
    prefix = f"MiruSync-{version}-Windows-x64"
    setup, portable = f"{prefix}-Setup.exe", f"{prefix}-Portable.zip"
    files = preview.read_package(data, {setup, portable, MANIFEST, RECEIPT})
    hashes = {name: preview.sha256(files[name]) for name in (setup, portable)}
    lines = files[MANIFEST].decode("ascii").splitlines()
    preview.require(len(lines) == 2 and set(lines) == {f"{digest}  {name}" for name, digest in hashes.items()}, "asset checksum manifest mismatch")
    embedded = preview.verify_portable(files[portable], commit, fixture)
    build = embedded["BUILD.md"].decode("utf-8-sig").splitlines()
    preview.require([line for line in build if line.startswith("Version: ")] == [f"Version: {version}"], "portable version mismatch")
    preview.require_pe_x64(files[setup], setup)
    receipt = preview.parse_json(files[RECEIPT])
    preview.require(isinstance(receipt, dict), "Windows installer smoke receipt must be a JSON object")
    claimed = receipt.get("source_commit") == commit and receipt.get("installer_sha256") == hashes[setup]
    preview.require(claimed and receipt.get("architecture") == "X64", "installer smoke receipt does not match the commit/digest/architecture")
    for item in ("installed_files_match", "native_window_open_close_reopen", "per_user_shortcut_and_uninstall_entry", "uninstalled_files_and_retained_synthetic_library"):
        preview.require(receipt.get(item) is True, f"missing Windows installer smoke evidence: {item}")
    preview.require(receipt.get("embedded_website_playback_account_tested") is False, "unexpected expanded Windows smoke claim")
    if require_upgrade:
        preview.require(tuple(map(int, version.split("."))) > (0, 1, 1), "release version must be newer than upgrade baseline")
        preview.require(receipt.get("upgraded_from") == "0.1.1"
                        and receipt.get("baseline_setup_sha256") == BASELINE_011_SHA256
                        and receipt.get("upgrade_reused_location_and_retained_synthetic_library") is True,
                        "missing exact Windows upgrade evidence from v0.1.1")
    return files, hashes, receipt


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("actions_zip", type=Path)
    p.add_argument("actions_sha256")
    p.add_argument("commit")
    p.add_argument("version")
    p.add_argument("fixture", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--require-upgrade", action="store_true", help="require a native v0.1.1 upgrade receipt")
    args = p.parse_args()
    try:
        files, hashes, receipt = verified_assets(
            args.actions_zip, args.actions_sha256.removeprefix("sha256:"), args.commit, args.version, args.fixture,
            require_upgrade=args.require_upgrade,
        )
        args.output.mkdir(exist_ok=False)
        for name, data in files.items():
            with (args.output / name).open("xb") as handle:
                handle.write(data)
    except (ValueError, OSError, zipfile.BadZipFile, RuntimeError) as error:
        print(f"MiruSync release artifact was not approved: {error}", file=sys.stderr)
        return 1
    print(json.dumps({"assets": hashes, "windows_install_evidence": receipt}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
