"""Exercise the offline Windows checker with inert files, never execute a selection."""
import hashlib
from pathlib import Path
import re

from playwright.sync_api import expect


MEMBERS = ('BUILD.md', 'LICENSE-GPUI', 'miru-bridge.exe', 'miru-tool.exe',
           'mirusync.exe', 'README.md', 'STATUS.md', 'watchlist-review.json')
COMMIT = '12ab' * 10


def package_files(*, build=None, eol='\r\n'):
    data = {name: name.encode() for name in MEMBERS}
    data['BUILD.md'] = build or f'Source commit: {COMMIT}\r\nTarget: Windows x64\r\n'.encode()
    data['SHA256SUMS'] = ''.join(
        f'{hashlib.sha256(body).hexdigest()}  {name}{eol}' for name, body in data.items()
    ).encode()
    return data


def payload(data):
    return [{'name': name, 'mimeType': 'application/octet-stream', 'buffer': body}
            for name, body in data.items()]


def verify_package(page, folder: Path | None):
    chooser = page.locator('#package-files')
    clear = page.locator('#package-clear')
    result = page.locator('#package-status')
    expect(chooser).to_be_visible()
    original = package_files()
    for eol in ('\r\n', '\n'):
        chooser.set_input_files(payload(package_files(eol=eol)))
        expect(result).to_have_attribute('data-state', 'match')
        expect(result).to_contain_text(COMMIT)
        expect(result).to_contain_text('does not verify the publisher')
        clear.click()
        expect(result).to_be_empty()
        expect(chooser).to_be_focused()

    manifest = original['SHA256SUMS']
    repeat = manifest + manifest.splitlines(keepends=True)[0]
    partial = b''.join(manifest.splitlines(keepends=True)[1:])
    cases = [
        ({**original, 'mirusync.exe': b'changed'}, 'Checksum mismatch: mirusync.exe'),
        ({**original, 'miru-tool.exe': b''}, 'Empty file'),
        ({**original, 'SHA256SUMS': repeat}, 'duplicate entry'),
        ({**original, 'SHA256SUMS': partial}, 'Incomplete SHA256SUMS'),
        ({**original, 'SHA256SUMS': manifest.replace(b'STATUS.md', b'../STATUS.md')}, 'Invalid'),
        ({**original, 'SHA256SUMS': b'A' * 4097}, 'unexpected build metadata'),
        ({**original, 'SHA256SUMS': b'no hash'}, 'Invalid'),
        ({k: v for k, v in original.items() if k != 'miru-bridge.exe'}, 'Missing: miru-bridge.exe'),
        ({**original, 'private-sample.db': b'hidden'}, 'Unexpected'),
        (package_files(build=b'not a build'), 'ambiguous source commit'),
        (package_files(build=original['BUILD.md'] * 2), 'ambiguous source commit'),
    ]
    for files, expected in cases:
        chooser.set_input_files(payload(files))
        expect(result).to_have_attribute('data-state', 'error')
        expect(result).to_contain_text(expected)
        expect(result).not_to_contain_text('private-sample.db')
        expect(result).not_to_contain_text(COMMIT)
    chooser.set_input_files(payload(original) + payload({'mirusync.exe': b'duplicate'}))
    expect(result).to_contain_text('duplicate file')

    # A previous async check must not overwrite Reset or a more recent error.
    page.evaluate('''() => {
        const input = document.getElementById('package-files');
        const change = input.onchange;
        input.onchange = () => {
            input.onchange = change;
            window.pendingCheck = change();
        };
        const text = File.prototype.text;
        File.prototype.text = function () {
            File.prototype.text = text;
            return new Promise(resolve => { window.finishCheck = () => resolve(text.call(this)); });
        };
    }''')
    chooser.set_input_files(payload(original))
    clear.click()
    chooser.set_input_files(payload({'miru-tool.exe': b'only one'}))
    expect(result).to_contain_text('Missing:')
    page.evaluate('''async () => {
        window.finishCheck();
        await window.pendingCheck;
        delete window.finishCheck;
        delete window.pendingCheck;
    }''')
    expect(result).to_contain_text('Missing:')
    clear.click()

    if folder:
        assert folder.is_dir() and not folder.is_symlink()
        members = sorted(folder.iterdir())
        assert {p.name for p in members} == {*MEMBERS, 'SHA256SUMS'}
        assert all(p.is_file() and not p.is_symlink() for p in members)
        source = (folder / 'BUILD.md').read_text(encoding='utf-8-sig')
        commit = re.findall(r'^Source commit: ([0-9a-f]{40})$', source, flags=re.M)
        assert len(commit) == 1
        chooser.set_input_files(members)
        expect(result).to_have_attribute('data-state', 'match', timeout=60000)
        expect(result).to_contain_text(commit[0])
        print('Selected package: 8 matching hashes; build label ' + commit[0] + ' (not launched)')
        clear.click()
    print('Windows checker: LF and CRLF, 12 negative cases and pending reset')
