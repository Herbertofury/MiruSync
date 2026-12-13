"""Guard the offline preview against stale release instructions, not runtime claims."""
import json
import re
from unittest import TestCase

if __package__:
    from . import build
else:
    import build


def read(path):
    return (build.ROOT / path).read_text(encoding='utf-8')


class WindowsPreviewTests(TestCase):
    def setUp(self):
        self.guide = read('wiki/Windows-Preview.md')

    def test_walkthrough_uses_real_windows_controls(self):
        root = build.ROOT / 'crates/miru-desktop/src'
        view = '\n'.join(path.read_text(encoding='utf-8') for path in root.rglob('*.rs')
                         if path.name != 'tests.rs')
        # Ctrl+C stops a separate console, not the desktop.
        keys = set(re.findall(r'Ctrl\+([A-Z])\b', self.guide)) - {'C'}
        self.assertTrue({'N', 'H', 'F', 'Q', 'P', 'O'} <= keys)
        for key in keys:
            self.assertIn(f'KeyBinding::new("ctrl-{key.lower()}"', view)
        for label in ('Add media', 'Add to library', 'Mark watched', 'Watch history',
                      'Marked watched', 'Mark unwatched', 'Find players', 'Track selected apps',
                      'Stop tracking', 'Desktop tracking off', 'Add selected to library'):
            self.assertIn('**' + label + '**', self.guide)
            self.assertIn('"' + label + '"', view)

    def test_preview_matches_package_and_offline_report(self):
        workflow = read('.github/workflows/windows-preview.yml')
        for name in ('MiruSync-Windows-x64-preview.zip', 'mirusync.exe', 'miru-bridge.exe',
                     'miru-tool.exe', 'SHA256SUMS', 'BUILD.md', 'README.md', 'STATUS.md',
                     'LICENSE-GPUI', 'watchlist-review.json'):
            self.assertIn(name, workflow)
            self.assertIn(name, self.guide)
        self.assertIn(r'.\miru-bridge.exe snapshot-preview .\watchlist-review.json', self.guide)
        expected = json.loads(read('crates/miru-bridge/fixtures/watchlist-review.expected.json'))
        self.assertIn(expected['mode'], self.guide)
        for item in expected['items']:
            self.assertIn(item['title'], self.guide)

    def test_search_links_cover_each_section_exactly_once(self):
        script = read('site/wiki/index.js')
        index = json.loads(script.removeprefix('window.miruGuide = ').removesuffix(';\n'))
        indexed = [href for href, *_ in index if not href.startswith('sources/')]
        expected = []
        for slug in build.SLUGS:
            filename = build.route(slug)
            html = read(f'site/wiki/{filename}')
            expected.append(filename)
            expected.extend(filename + '#' + anchor for anchor in re.findall(r'<h2 id="([^"]+)"', html))
        self.assertEqual(indexed, expected)
        self.assertEqual(len(set(indexed)), len(indexed))
        self.assertIn('Windows-Preview.html#check-package', indexed)
        self.assertIn('Windows-Preview.html#first-run', indexed)
        self.assertIn('SIMKL.html#three-separate-states', indexed)
        self.assertIn('Readiness.html#windows-checks', indexed)

    def test_native_export_contains_no_local_or_script_dependencies(self):
        for slug in ('Home', '_Sidebar', 'Windows-Preview', 'Readiness', 'SIMKL'):
            doc = build.rewrite(read(f'wiki/{slug}.md'), None, native=True)
            for url in build.LINK.findall(doc):
                self.assertTrue(url.startswith('https://'), url)
            self.assertNotIn('check-package.js', doc)
            if slug in ('Home', '_Sidebar'):
                self.assertIn(f'{build.REPO}/wiki/Windows-Preview', doc)
