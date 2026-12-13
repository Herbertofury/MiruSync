"""Optional development QA. Exercise the generated guides offline in Chromium."""
import argparse
from pathlib import Path
from urllib.parse import unquote, urlsplit

from playwright.sync_api import sync_playwright, expect

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--site', type=Path, default=Path(__file__).resolve().parents[2] / 'site')
parser.add_argument('--screenshots', type=Path)
parser.add_argument("--chromium", help="Optional path to a local Chromium executable")
args = parser.parse_args()
site = args.site.resolve()
root = site / 'wiki'
pages = sorted(root.glob('*.html'))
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
    checked = 0
    for width in [390, 1440, 320]:
        page.set_viewport_size({'width': width, 'height': 900})
        for path in pages:
            page.goto(path.as_uri())
            expect(page.locator('h1')).to_have_count(1)
            expect(page.locator('[aria-current=page]')).to_have_count(2)
            expect(page.locator('#search')).to_be_visible()
            assert page.evaluate('document.documentElement.scrollWidth <= innerWidth'), (path, width)
            assert page.evaluate('window.miruGuide.length >= 40')
            if args.screenshots and path.stem in {'index', 'Getting-Started', 'Support-Matrix'}:
                page.screenshot(path=args.screenshots / f'{path.stem}-{width}.png')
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
    expect(page).to_have_url((root / 'Readiness.html').as_uri() + '#evidence')
    page.keyboard.press('Control+k')
    query.fill('<script>bad</script>')
    expect(page.locator('#results a')).to_have_count(0)
    page.keyboard.press('Escape')
    expect(page.locator('#finder')).not_to_be_visible()
    page.locator('#search').click()
    query.fill('mpv')
    page.keyboard.press('ArrowDown')
    expect(page.locator('#results a').first).to_be_focused()
    page.keyboard.press('Enter')
    expect(page).to_have_url((root / 'Support-Matrix.html').as_uri() + '#players')
    page.goto((root / 'Getting-Started.html').as_uri())
    page.locator('.copy').first.click()
    expect(page.locator('.copy').first).not_to_have_text('Copy')
    context.close()
    plain = browser.new_page(java_script_enabled=False, viewport={'width': 390, 'height': 840})
    plain.goto((root / 'index.html').as_uri())
    expect(plain.locator('#search')).not_to_be_visible()
    plain.locator('.paths a').first.click()
    expect(plain.locator('h1')).to_have_text('Try a local library')
    plain.close()
    assert not issues, issues
    print(f'OK: {len(pages)} guides x 3 widths, {checked} links/assets; mobile, search, theme, copy, no JS')


with sync_playwright() as api:
    chromium = api.chromium.launch(executable_path=args.chromium, headless=True)
    verify(chromium)
    chromium.close()
