"""Package only the reviewed unpacked extension files, never tests or user data."""
import argparse
import hashlib
import json
from pathlib import Path
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

SOURCE = Path(__file__).resolve().parent / "extension"
FILES = (
    "document.js", "manifest.json", "miru.svg", "observer.js",
    "popup.css", "popup.html", "popup.js"
)


def package(destination):
    if SOURCE.is_symlink() or any(item.is_symlink() for item in SOURCE.iterdir()):
        raise ValueError("The extension must not contain symlinks.")
    if {item.name for item in SOURCE.iterdir()} != set(FILES):
        raise ValueError("Unexpected or missing extension files. Check the allowlist.")
    payload = {name: (SOURCE / name).read_bytes() for name in FILES}
    manifest = json.loads(payload["manifest.json"])
    if sorted(manifest["permissions"]) != ["activeTab", "scripting"] or any(
        key in manifest for key in ("host_permissions", "content_scripts", "background", "optional_host_permissions")
    ):
        raise ValueError("Review the permission boundary before packaging.")
    if destination.resolve().is_relative_to(SOURCE.resolve()):
        raise ValueError("Choose an output file outside the unpacked extension.")
    with ZipFile(destination, "x") as archive:
        for name, data in payload.items():
            info = ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.external_attr = 0o100644 << 16
            archive.writestr(info, data, compress_type=ZIP_DEFLATED, compresslevel=9)
    with ZipFile(destination) as archive:
        if archive.namelist() != list(FILES) or any(archive.read(k) != v for k, v in payload.items()):
            raise RuntimeError("The saved package did not match its source.")
    print(f"{hashlib.sha256(destination.read_bytes()).hexdigest()}  {destination.name}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("destination", type=Path, help="New .zip file for local preview")
    package(parser.parse_args().destination)
