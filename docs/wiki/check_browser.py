"""Optional development QA. Exercise the generated guides offline in Chromium."""
import argparse
import json
from pathlib import Path
from urllib.parse import unquote, urlsplit

from playwright.sync_api import sync_playwright, expect

from check_package import verify_package

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--site', type=Path, default=Path(__file__).resolve().parents[2] / 'site')
parser.add_argument('--screenshots', type=Path)
parser.add_argument('--package', type=Path, help='Optional clean folder of nine extracted preview files')
parser.add_argument('--package-only', action='store_true', help='Only test the local Windows checker')
parser.add_argument('--axe', type=Path, help='Optional trusted local axe-core JS for WCAG checks')
parser.add_argument("--chromium", help="Optional path to a local Chromium executable")
args = parser.parse_args()
site = args.site.resolve()
root = site / 'wiki'
pages = sorted(root.rglob('*.html'))
assert len(pages) >= 10
if args.screenshots:
    args.screenshots.mkdir(exist_ok=True, parents=True)


def verify(browser):
    issues = []
    context = browser.new_context(offline=True, reduced_motion='reduce')
    page = context.new_page()
    page.on('pageerror', lambda e: issues.append(str(e)))
    page.on('console', lambda event: issues.append(event.text) if event.type == 'error' else None)
    page.on('request', lambda req: issues.append(req.url) if not req.url.startswith('file:') else None)
    if args.package_only:
        page.goto((root / 'Windows-Preview.html').as_uri() + '#check-package')
        verify_package(page, args.package)
        context.close()
        assert not issues, issues
        return
    register = json.loads((root / 'sources/compatibility.json').read_text(encoding='utf-8'))
    n = sum(len(group['entries']) for group in register['groups'])
    checked = 0
    audit = args.axe.read_text(encoding='utf-8') if args.axe else None
    scanned = 0
    for width in [390, 1440, 320]:
        page.set_viewport_size({'width': width, 'height': 900})
        for path in pages:
            page.goto(path.as_uri())
            expect(page.locator('h1').first).to_be_visible()
            if path.parent == root:
                expect(page.locator('h1')).to_have_count(1)
                expect(page.locator('[aria-current=page]')).to_have_count(2)
                expect(page.locator('#search')).to_be_visible()
                assert page.evaluate('window.miruGuide.length >= 40')
            else:
                expect(page.locator('a.back')).to_be_visible()
            assert page.evaluate('document.documentElement.scrollWidth <= innerWidth'), (path, width)
            if audit and width in {390, 1440}:
                page.evaluate(audit)
                if width == 1440:
                    page.evaluate("document.documentElement.dataset.theme = 'light'")
                violations = page.evaluate('''async () => {
                    // Never ask axe to fetch CSS through the site's network-denying CSP.
                    const result = await axe.run(document, { preload: false, runOnly: {
                        type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']
                    }});
                    return result.violations.map(v => [v.id, v.nodes.map(n => n.target)]);
                }''')
                if violations:
                    issues.append((str(path.relative_to(root)), width, violations))
                scanned += 1
            if args.screenshots and path.stem in {'index', 'Getting-Started', 'Support-Matrix', 'Compatibility', 'Windows-Preview'}:
                page.screenshot(path=args.screenshots / f'{path.stem}-{width}.png')
            if path.stem == 'Windows-Preview':
                expect(page.locator('#package-check')).to_be_visible()
                if args.screenshots:
                    page.evaluate("document.querySelector('#check-package').scrollIntoView()")
                    page.screenshot(path=args.screenshots / f'Package-{width}.png')
            if path.stem in {'Compatibility', 'Readiness', 'SIMKL'}:
                assert page.locator('.table').evaluate_all(
                    'tables => tables.every(t => t.scrollWidth <= t.clientWidth)'), (path, width)
            if path.stem == 'Compatibility':
                if args.screenshots:
                    page.locator('#filters').scroll_into_view_if_needed()
                    page.evaluate("document.querySelector('#filters').scrollIntoView();scrollBy(0, -88)")
                    page.screenshot(path=args.screenshots / f'Filters-{width}.png')
            if width != 390:
                continue
            for href in page.locator('a, link, script[src], img[src]').evaluate_all(
                    'els => els.map(a => a.href || a.src)'):
                url = urlsplit(href)
                if url.scheme == 'https':
                    continue
                target = Path(unquote(url.path)).resolve()
                assert url.scheme == 'file' and site in target.parents and target.is_file(), href
                if url.fragment:
                    assert f'id="{url.fragment}"' in target.read_text(encoding='utf-8'), href
                checked += 1
    page.goto((root / 'index.html').as_uri())
    destinations = page.evaluate("window.miruGuide.map(([href]) => href)")
    assert len(set(destinations)) == len(destinations), 'Duplicate search result destination'
    for href in destinations:
        target, _, fragment = href.partition('#')
        path = (root / target).resolve()
        assert path in pages, href
        if fragment:
            assert f'id="{fragment}"' in path.read_text(encoding='utf-8'), href
    print(f'Search: {len(destinations)} unique local destinations')
    page.locator('.mobile summary').click()
    page.locator('.mobile a[href="Privacy.html"]').click()
    expect(page.locator('h1')).to_have_text('Keep your library private')
    page.locator('#theme').click()
    expect(page.locator('html')).to_have_attribute('data-theme', 'light')
    page.keyboard.press('/')
    query = page.locator('#terms')
    expect(query).to_be_focused()
    query.fill('T067')
    expect(page.locator('#results a')).to_have_count(1)
    page.keyboard.press('Enter')
    expect(page).to_have_url((root / 'sources/Scope.html').as_uri() + '#T067')
    expect(page.locator(':target')).to_contain_text('adjustable completion threshold')
    expect(page.locator('input[type=checkbox]')).to_have_count(0)
    tasks = page.locator('.requirement').evaluate_all('list => list.map(item => item.id)')
    assert len(tasks) == 126 and len(set(tasks)) == 126
    page.locator('.back').click()
    expect(page).to_have_url((root / 'Readiness.html').as_uri())
    indexed = page.evaluate("window.miruGuide.filter(([href]) => href.startsWith('sources/Scope.html#')).map(([url]) => url.split('#')[1])")
    assert indexed == tasks, 'Search index and actual task anchors differ'
    page.keyboard.press('Control+k')
    query.fill('<script>bad</script>')
    expect(page.locator('#results a')).to_have_count(0)
    page.keyboard.press('Escape')
    expect(page.locator('#finder')).not_to_be_visible()
    page.locator('#search').click()
    query.fill('mpv GSMTC')
    page.keyboard.press('ArrowDown')
    expect(page.locator('#results a').first).to_be_focused()
    page.keyboard.press('Enter')
    expect(page).to_have_url((root / 'Support-Matrix.html').as_uri() + '#players')
    for terms, expected in [
        ('unzip', 'Windows-Preview.html#unzip-the-preview'),
        ('three separate states', 'SIMKL.html#three-separate-states'),
        ('windows checks', 'Readiness.html#windows-checks'),
        ('check package', 'Windows-Preview.html#check-package'),
    ]:
        page.keyboard.press('/')
        query.fill(terms)
        page.keyboard.press('Enter')
        expect(page).to_have_url(root.as_uri() + '/' + expected)
        expect(page.locator('h2:target')).to_be_in_viewport()
    verify_package(page, args.package)
    page.goto((root / 'Getting-Started.html').as_uri())
    page.locator('.copy').first.click()
    expect(page.locator('.copy').first).not_to_have_text('Copy')
    page.goto((root / 'Compatibility.html').as_uri())
    rows = page.locator('article tbody tr:visible')
    expect(rows).to_have_count(n)
    search = page.locator('#target')
    search.fill('mpv')
    expect(rows).to_have_count(2)
    expect(page.locator('.table:visible')).to_have_count(1)
    page.locator('#evidence').select_option('verified-target')
    expect(rows).to_have_count(1)
    expect(rows).to_contain_text('Linux')
    rows.locator('a').click()
    expect(page.locator(':target')).to_have_text('Linux mpv')
    page.locator('#clear').click()
    expect(rows).to_have_count(n)
    expect(search).to_be_focused()
    page.keyboard.press('/')
    expect(search).to_have_value('/')
    expect(page.locator('#finder')).not_to_be_visible()
    search.fill('SIMKL')
    expect(rows).to_have_count(2)
    page.locator('#evidence').select_option('fixture-tested')
    expect(rows).to_have_count(1)
    expect(rows).to_contain_text('reviewed event')
    search.fill('unlisted-test-name')
    expect(rows).to_have_count(0)
    expect(page.locator('#matches')).to_contain_text('No matching')
    page.locator('#clear').click()
    expect(page.locator('.table:visible')).to_have_count(len(register['groups']))
    page.locator('a.registry').click()
    expect(page).to_have_url((root / 'sources/compatibility.json').as_uri())
    assert json.loads(page.locator('pre').text_content()) == register
    context.close()
    plain = browser.new_page(java_script_enabled=False, viewport={'width': 390, 'height': 840})
    plain.goto((root / 'index.html').as_uri())
    expect(plain.locator('#search')).not_to_be_visible()
    plain.locator('.paths a').first.click()
    expect(plain.locator('h1')).to_have_text('Open MiruSync on Windows')
    expect(plain.locator('#package-check')).not_to_be_visible()
    expect(plain.locator('article')).to_contain_text('Get-FileHash')
    plain.locator('article a[href="Getting-Started.html"]').click()
    expect(plain.locator('h1')).to_have_text('Try a local library')
    plain.goto((root / 'Compatibility.html').as_uri())
    expect(plain.locator('#filters')).not_to_be_visible()
    expect(plain.locator('article tbody tr:visible')).to_have_count(n)
    plain.close()
    if audit:
        print(f'axe: {scanned} page/theme checks')
    assert not issues, issues
    print(f'OK: {len(pages)} guides/references x 3 widths, {checked} links/assets; mobile, search, {n} combinations, theme, copy, no JS')


with sync_playwright() as api:
    chromium = api.chromium.launch(executable_path=args.chromium, headless=True)
    verify(chromium)
    chromium.close()
