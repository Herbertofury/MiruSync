#!/usr/bin/env python3
"""Verify an official MiruSync Windows Actions artifact without running it."""
import argparse
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import re
import stat
import struct
import sys
import zipfile


PORTABLE_NAME = "MiruSync-Windows-x64-preview.zip"
EXECUTABLES = {"miru-bridge.exe", "miru-tool.exe", "mirusync.exe"}
PACKAGE_FILES = EXECUTABLES | {
    "BUILD.md", "LICENSE-GPUI", "README.md", "SHA256SUMS", "STATUS.md", "watchlist-review.json"
}
# The complete preview is small; a corrupt or unexpected archive must not exhaust RAM.
MAX_ARCHIVE_BYTES = 128 * 1024 * 1024


class VerificationError(ValueError):
    pass


def require(condition, message):
    if not condition:
        raise VerificationError(message)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def read_package(data, expected_names):
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        entries = archive.infolist()
        require(len(entries) == len(expected_names), "unexpected ZIP entry count")
        require(sum(item.file_size for item in entries) <= MAX_ARCHIVE_BYTES,
                "uncompressed ZIP exceeds verification budget")
        files = {}
        for item in entries:
            name = item.filename
            path = PurePosixPath(name)
            require(name in expected_names and name not in files
                    and len(path.parts) == 1 and path.name == name and not item.is_dir()
                    and not stat.S_ISLNK(item.external_attr >> 16), f"unexpected ZIP entry: {name!r}")
            files[name] = archive.read(item)
        return files


def verify(outer, digest, commit, fixture):
    require(re.fullmatch(r"[0-9a-f]{64}", digest) is not None, "invalid GitHub SHA-256 digest")
    require(re.fullmatch(r"[0-9a-f]{40}", commit) is not None, "expected full source commit")
    require(outer.stat().st_size <= MAX_ARCHIVE_BYTES, "outer ZIP exceeds verification budget")
    outer_data = outer.read_bytes()
    require(sha256(outer_data) == digest, "GitHub artifact checksum mismatch")
    portable = read_package(outer_data, {PORTABLE_NAME})[PORTABLE_NAME]
    verify_portable(portable, commit, fixture)
    return portable


def parse_json(data):
    def unique_object(pairs):
        result = {}
        for key, value in pairs:
            require(key not in result, f"duplicate JSON key: {key!r}")
            result[key] = value
        return result

    def reject_constant(value):
        raise VerificationError(f"invalid JSON constant: {value}")

    return json.loads(data, object_pairs_hook=unique_object, parse_constant=reject_constant)


def strict_json(data):
    # Canonical serialization retains the distinction between booleans and
    # numbers, unlike Python's value equality (True == 1 and False == 0).
    value = parse_json(data)
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False)


def verify_portable(portable, commit, fixture):
    files = read_package(portable, PACKAGE_FILES)
    checks = {}
    for line in files["SHA256SUMS"].decode("ascii").splitlines():
        matched = re.fullmatch(r"([0-9a-f]{64})  ([a-zA-Z0-9_.-]+)", line)
        require(matched is not None and matched[2] not in checks, "invalid checksum manifest")
        checks[matched[2]] = matched[1]
    require(checks.keys() == PACKAGE_FILES - {"SHA256SUMS"}, "incomplete checksum manifest")
    for name, expected in checks.items():
        require(sha256(files[name]) == expected, f"checksum mismatch: {name}")
    build = files["BUILD.md"].decode("utf-8-sig").splitlines()
    require([line for line in build if line.startswith("Source commit: ")] == [f"Source commit: {commit}"],
            "BUILD.md source commit mismatch")
    require(strict_json(files["watchlist-review.json"]) == strict_json(fixture.read_bytes()),
            "offline preview fixture does not match source")
    for name in sorted(EXECUTABLES):
        require_pe_x64(files[name], name)
    return files


def require_pe_x64(binary, name):
    require(len(binary) >= 64 and binary[:2] == b"MZ", f"{name}: missing MZ header")
    offset = struct.unpack_from("<I", binary, 60)[0]
    require(64 <= offset and offset + 26 <= len(binary)
            and binary[offset:offset + 4] == b"PE\0\0"
            and struct.unpack_from("<H", binary, offset + 4)[0] == 0x8664
            and struct.unpack_from("<H", binary, offset + 24)[0] == 0x20B, f"{name}: expected PE32+ x64")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("actions_zip", type=Path)
    parser.add_argument("actions_sha256")
    parser.add_argument("source_commit")
    parser.add_argument("tracked_fixture", type=Path)
    parser.add_argument("--output", type=Path, default=Path(PORTABLE_NAME))
    args = parser.parse_args()
    try:
        digest = args.actions_sha256.removeprefix("sha256:")
        portable = verify(args.actions_zip, digest, args.source_commit, args.tracked_fixture)
        with args.output.open("xb") as output:
            output.write(portable)
    except (ValueError, OSError, zipfile.BadZipFile, RuntimeError) as error:
        print(f"MiruSync package not extracted: {error}", file=sys.stderr)
        return 1
    print(json.dumps({"outer_sha256": digest, "portable_sha256": sha256(portable),
                      "portable_bytes": len(portable), "package_members": sorted(PACKAGE_FILES),
                      "verified_pe_x64": len(EXECUTABLES), "source_commit": args.source_commit}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
