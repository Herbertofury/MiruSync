"""Positive and negative source/receipt fixtures for public release verification."""
from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path
import tempfile
import unittest

from test_windows_preview import BUILD, digest, pe, zipped

spec = spec_from_file_location("verify_release", Path(__file__).resolve().parents[1] / "windows" / "verify-release.py")
release = module_from_spec(spec)
spec.loader.exec_module(release)


class WindowsReleaseVerification(unittest.TestCase):
    def test_enforces_exact_package_and_installer_receipts(self):
        for mode in (
            "good", "bad-digest", "wrong-installed-file", "wrong-commit",
            "wrong-version", "no-launch", "no-preservation", "extra-profile",
            "wrong-arch", "wrong-fixture", "setup-x86", "setup-arm64", "setup-pe32", "receipt-not-object", "duplicate-receipt-key",
            "upgrade-good", "upgrade-missing", "upgrade-downgrade", "upgrade-wrong-baseline", "upgrade-not-verified",
        ):
            with self.subTest(mode=mode), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                fixture = root / "fixture.json"
                fixture.write_bytes(b'{"entries":[]}')
                upgrade = mode.startswith("upgrade-")
                version = "0.1.2" if upgrade and mode != "upgrade-downgrade" else "0.1.0"
                prefix = f"MiruSync-{version}-Windows-x64"
                portable = {
                    "BUILD.md": f"Source commit: {BUILD}\nVersion: {'3.0.0' if mode == 'wrong-version' else version}\n".encode(),
                    "LICENSE-GPUI": b"stub", "README.md": b"stub", "STATUS.md": b"stub",
                    "watchlist-review.json": b"{}" if mode == "wrong-fixture" else fixture.read_bytes(),
                    "mirusync.exe": pe(), "miru-bridge.exe": pe(), "miru-tool.exe": pe(),
                }
                portable[release.MANIFEST] = "".join(f"{digest(v)}  {k}\n" for k, v in portable.items()).encode()
                setup = pe({"setup-x86": 0x14C, "setup-arm64": 0xAA64}.get(mode, 0x8664))
                if mode == "setup-pe32":
                    setup = setup[:104] + b"\x0b\x01" + setup[106:]
                receipt = {
                    "source_commit": "0" * 40 if mode == "wrong-commit" else BUILD,
                    "installer_sha256": "0" * 64 if mode == "wrong-installed-file" else digest(setup),
                    "architecture": "Arm64" if mode == "wrong-arch" else "X64",
                    "installed_files_match": True,
                    "native_window_open_close_reopen": mode != "no-launch",
                    "per_user_shortcut_and_uninstall_entry": True,
                    "uninstalled_files_and_retained_synthetic_library": mode != "no-preservation",
                    "embedded_website_playback_account_tested": False,
                }
                if upgrade and mode != "upgrade-missing":
                    receipt.update(upgraded_from="0.1.1",
                                   baseline_setup_sha256=("0" * 64 if mode == "upgrade-wrong-baseline"
                                                          else release.BASELINE_011_SHA256),
                                   upgrade_reused_location_and_retained_synthetic_library=mode != "upgrade-not-verified")
                outer = {f"{prefix}-Setup.exe": setup, f"{prefix}-Portable.zip": zipped(portable)}
                outer[release.MANIFEST] = "".join(f"{digest(v)}  {k}\n" for k, v in outer.items()).encode()
                outer[release.RECEIPT] = json.dumps([] if mode == "receipt-not-object" else receipt).encode()
                if mode == "duplicate-receipt-key":
                    outer[release.RECEIPT] = b'{"native_window_open_close_reopen":false,' + outer[release.RECEIPT][1:]
                if mode == "extra-profile":
                    outer["session.sqlite-wal"] = b"reject any extra path or private data"
                data = zipped(outer)
                archive = root / "actions.zip"
                archive.write_bytes(data)
                sha = "0" * 64 if mode == "bad-digest" else digest(data)
                if mode in ("good", "upgrade-good"):
                    files, hashes, checked = release.verified_assets(archive, sha, BUILD, version, fixture,
                                                                     require_upgrade=upgrade)
                    self.assertEqual(files, outer)
                    self.assertEqual(hashes[f"{prefix}-Setup.exe"], digest(setup))
                    self.assertEqual(checked, receipt)
                else:
                    with self.assertRaises(release.preview.VerificationError):
                        release.verified_assets(archive, sha, BUILD, version, fixture,
                                                                     require_upgrade=upgrade)
