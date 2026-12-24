"""Exercise the release verifier with disposable, non-executable PE-shaped fixtures."""
from importlib.util import module_from_spec, spec_from_file_location
import hashlib
import io
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
import zipfile

VERIFY = Path(__file__).resolve().parents[1] / "verify-windows-preview.py"
BUILD = "1" * 40
PORTABLE = "MiruSync-Windows-x64-preview.zip"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def zipped(files):
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w", zipfile.ZIP_DEFLATED) as z:
        for name, content in files.items():
            z.writestr(name, content)
    return data.getvalue()


def pe(machine=0x8664):
    data = bytearray(160)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 60, 80)
    data[80:84] = b"PE\0\0"
    struct.pack_into("<H", data, 84, machine)
    struct.pack_into("<H", data, 104, 0x20B)
    return bytes(data)


spec = spec_from_file_location("verify_preview", VERIFY)
preview = module_from_spec(spec)
spec.loader.exec_module(preview)


class WindowsPreviewIntegrity(unittest.TestCase):
    def test_fixture_comparison_preserves_json_types_and_rejects_ambiguous_keys(self):
        self.assertEqual(
            preview.strict_json(b'{"id":1,"followed":true,"entries":[]}'),
            preview.strict_json(b'{ "entries": [], "followed": true, "id": 1 }'),
        )
        self.assertNotEqual(
            preview.strict_json(b'{"id":1,"followed":true}'),
            preview.strict_json(b'{"id":true,"followed":1}'),
        )
        for malformed in (b'{"id":1,"id":1}', b'{"id":NaN}', b'{"id":Infinity}'):
            with self.subTest(malformed=malformed), self.assertRaises(preview.VerificationError):
                preview.strict_json(malformed)

    def test_preview_accepts_exact_package_and_refuses_unsafe_or_unproven_bytes(self):
        for condition in [
            "good", "wrong-commit", "x86", "wrong-fixture",
            "extra-path", "manifest-byte", "wrong-outer",
            "wrong-json-type", "duplicate-json-key",
        ]:
            with self.subTest(condition=condition), tempfile.TemporaryDirectory() as path:
                root = Path(path)
                (root / "fixture.json").write_bytes(b'{"media": [], "followed": true}\n')
                files = {
                    "BUILD.md": b"Source commit: " + (b"0" * 40 if condition == "wrong-commit" else BUILD.encode()),
                    "LICENSE-GPUI": b"fixture", "README.md": b"fixture", "STATUS.md": b"fixture",
                    "miru-bridge.exe": pe(), "miru-tool.exe": pe(),
                    "mirusync.exe": pe(0x14C if condition == "x86" else 0x8664),
                    "watchlist-review.json": {
                        "wrong-fixture": b"{}",
                        "wrong-json-type": b'{"media":[],"followed":1}',
                        "duplicate-json-key": b'{"media":[],"followed":false,"followed":true}',
                    }.get(condition, b'{"media":[],"followed":true}'),
                }
                files["SHA256SUMS"] = "".join(f"{digest(v)}  {k}\n" for k,v in files.items()).encode()
                if condition == "manifest-byte":
                    files["README.md"] = b"unexpected content"
                if condition == "extra-path":
                    files["../outside.txt"] = b"test-only sentinel"
                outer = zipped({PORTABLE: zipped(files)})
                (root / "actions.zip").write_bytes(outer)
                sha = "0" * 64 if condition == "wrong-outer" else digest(outer)
                args = [sys.executable, "-O", str(VERIFY), "actions.zip", sha, BUILD, "fixture.json"]
                result = subprocess.run(args, cwd=root, capture_output=True, text=True, check=False)
                self.assertEqual(result.returncode, 0 if condition == "good" else 1, result.stderr)
                self.assertEqual((root / PORTABLE).exists(), condition == "good")
                if condition == "good":
                    receipt = json.loads(result.stdout)
                    original = (root / PORTABLE).read_bytes()
                    self.assertEqual(receipt["portable_sha256"], digest(original))
                    self.assertEqual(receipt["verified_pe_x64"], 3)
                    again = subprocess.run(args, cwd=root, capture_output=True, text=True, check=False)
                    self.assertEqual(again.returncode, 1)
                    self.assertEqual((root / PORTABLE).read_bytes(), original)


if __name__ == "__main__":
    unittest.main()
