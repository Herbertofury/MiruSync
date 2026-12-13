"""Run python site/qa/check_hub.py with Playwright and its Chromium installed.

Use --chromium /path/to/chromium to select a local build. Temporary test data
only: no access to a personal browser profile or external network is required.
"""
import argparse
from contextlib import contextmanager
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from shutil import copytree
from tempfile import TemporaryDirectory
from threading import Thread
from urllib.parse import urlsplit

from playwright.sync_api import sync_playwright

SITE = Path(__file__).resolve().parents[1]
REPO = "https://github.com/Herbertofury/MiruSync"
RELEASE = "v0.1.1"
COMMIT = "0b4dfdb8f2c0670fff0daf42d99c6bc8d8a5a692"
ASSETS = f"{REPO}/releases/download/{RELEASE}/"
SETUP = "MiruSync-0.1.1-Windows-x64-Setup.exe"
PORTABLE = "MiruSync-0.1.1-Windows-x64-Portable.zip"


class LocalOnly(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


@contextmanager
def temp_site(wiki):
    with TemporaryDirectory() as directory:
        path = Path(directory) / "MiruSync"
        copytree(SITE, path)
        if wiki:
            copytree(wiki, path / "wiki", dirs_exist_ok=True)
        handler = partial(LocalOnly, directory=directory)
        with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            thread = Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                yield path, "http://127.0.0.1:%d/MiruSync/" % server.server_port
            finally:
                server.shutdown()
                thread.join()


def links(page, path):
    # Check every hub link against the local static export, not a guessed public URL.
    anchors = page.locator("a").evaluate_all("links => links.map(a => a.getAttribute('href'))")
    ids = page.locator("[id]").evaluate_all("elements => elements.map(el => el.id)")
    assert len(ids) == len(set(ids)), "Duplicate IDs"
    local = set()
    for href in anchors:
        url = urlsplit(href)
        if url.scheme:
            assert href in {
                REPO, f"{REPO}/releases", f"{REPO}/releases/tag/{RELEASE}", f"{REPO}/archive/{COMMIT}.zip",
                ASSETS + SETUP, ASSETS + PORTABLE, ASSETS + "SHA256SUMS", ASSETS + "windows-install-evidence.json",
                "https://github.com/Herbertofury/MiruSync/actions/runs/49127948973",
                "https://github.com/Herbertofury/MiruSync/archive/d1c45fa605a381eabface34edb3a123200ea354d.zip",
            }, href
        elif not url.path:
            assert url.fragment in ids, href
        else:
            target = path / url.path
            assert target.is_file(), href
            if url.fragment:
                assert f'id="{url.fragment}"' in target.read_text(encoding="utf-8"), href
            if url.path.endswith(".html"):
                local.add(href)
            elif url.path.endswith(".png"):
                assert page.locator(f'img[src="{url.path}"]').evaluate("el => el.naturalWidth > 0"), href
            else:
                raise AssertionError(href)
    return sorted(local)


def anime_review(page):
    # Change only the synthetic match. Coverage, consent and delivery are distinct.
    requests = []

    def record(request):
        requests.append(request.url)

    page.on("request", record)
    text = lambda name: page.locator("#anime-" + name).inner_text()
    page.locator('#rule-note a[href="#anime"]').press("Enter")
    page.wait_for_url("**#anime")
    page.locator("#anime:focus").wait_for()
    assert text("local") == "Watched" and text("coverage") == "50% viewed · 50% rule"
    assert text("result") == "Held for review" and "Season 2" in text("reason")
    for target in [".anime-intro a", ".anime-time a", '#anime-cases input[value="split"]']:
        page.keyboard.press("Tab")
        assert page.locator(target + ":focus-visible").count(), target
    page.keyboard.press("ArrowRight")
    assert text("result") == "Held for review" and "remake" in text("reason")
    page.keyboard.press("ArrowRight")
    assert text("result") == "Episode identified" and "permission" in text("reason")
    assert page.locator("#viewed").inner_text() == "12:00"
    page.locator('.anime-time a').press("Enter")
    page.wait_for_url("**#lab")
    assert not requests, "The episode demo must not make requests"
    page.remove_listener("request", record)


def check_history_restore(page):
    # Restored radios/range can arrive after the deferred script read the defaults.
    page.locator('[data-example="half"]').click()
    page.locator("#threshold").press("End")
    page.locator('#anime-cases input[value="exact"]').check()
    assert page.locator("#anime-result").inner_text() == "Still in progress"
    page.locator(".anime-demo .caption a").press("Enter")
    page.locator("#watching-versus-history").wait_for()
    page.go_back()
    page.locator("#anime-cases").wait_for()
    # Engines may restore or reset a form. Either way its controls and results must agree.
    page.wait_for_function("""() => {
      const text = id => document.getElementById(id).textContent;
      const rule = document.getElementById('threshold').valueAsNumber;
      const exact = document.querySelector('#anime-cases :checked').value === 'exact';
      return text('rule') === rule + '%' && text('anime-local') === (rule <= 50 ? 'Watched' : 'In progress')
        && text('anime-result') === (!exact ? 'Held for review' : rule <= 50 ? 'Episode identified' : 'Still in progress');
    }""")


def exercise(page, url, width):
    page.goto(url)
    page.locator("#lab").wait_for(state="visible")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), width
    text = lambda name: page.locator("#" + name).inner_text()
    page.locator("#theme").click()
    assert page.locator("html").get_attribute("data-theme") == "light"
    page.reload()
    assert page.locator("html").get_attribute("data-theme") == "light"
    assert text("percent") == "50%" and text("decision") == "Watched"
    assert text("viewed") == "12:00" and text("position") == "18:00"
    anime_review(page)
    page.locator("#threshold").press("ArrowRight")
    assert text("decision") == "In progress" and text("reason") == "00:15 more needed"
    assert text("anime-local") == "In progress" and text("anime-result") == "Still in progress"
    assert text("anime-coverage") == "50% viewed · 51% rule"
    page.locator("[data-example=skip]").click()
    assert text("viewed") == "04:00" and text("position") == "24:00"
    assert text("anime-local") == "In progress" and text("anime-result") == "Still in progress"
    page.locator("[data-example=repeat]").click()
    assert text("viewed") == "08:00" and text("rule") == "51%"
    page.locator("#reset").click()
    assert text("viewed") == "08:00" and text("rule") == "50%"
    page.locator("#edit").click()
    assert page.locator("#editor").evaluate("el => el.scrollWidth <= el.clientWidth")
    page.locator("#length").fill("00:00")
    page.locator("#editor [type=submit]").click()
    assert page.locator("#error").is_visible()
    page.locator("#length").fill("1:00:00")
    page.get_by_label("Interval 1 end").fill("30:60")
    page.locator("#editor [type=submit]").click()
    assert "Interval 1" in text("error")
    page.get_by_label("Interval 1 end").fill("30:00")
    page.locator("#append").click()
    page.get_by_label("Interval 3 start").fill("29:00")
    page.get_by_label("Interval 3 end").fill("60:00")
    page.get_by_label("Remove interval 2").click()
    page.locator("#editor [type=submit]").click()
    page.locator("#editor").wait_for(state="hidden")
    assert text("viewed") == "1:00:00" and text("percent") == "100%"
    assert text("anime-local") == "Watched" and text("anime-result") == "Episode identified"
    page.locator('#anime-cases input[value="split"]').check()
    assert text("anime-result") == "Held for review" and text("anime-local") == "Watched"
    assert "Nothing is queued or sent" in page.locator(".anime-demo").inner_text()
    page.locator("#edit").click()
    page.locator("#length").fill("01:00")
    page.keyboard.press("Escape")
    assert text("duration") == "1:00:00"
    desktop = text("command")
    assert desktop == "cargo run --locked -p miru-desktop -- --db mirusync-preview.sqlite"
    page.locator("[data-task=help]").click()
    assert text("command") == "cargo run --locked -p miru-tool -- --help"
    page.locator("[data-task=connect]").click()
    assert 'replay "$db" "$events"' in text("command") and "PowerShell" in text("command-note")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), width
    page.locator("#copy").click()
    page.wait_for_function("""() => /selected|Copied/.test(document.getElementById("copy-state").innerText)""")
    assert "selected" in text("copy-state") or "Copied" in text("copy-state")
    if "selected" in text("copy-state"):
        assert page.evaluate("getSelection().toString()") == text("command")
    else:
        assert page.evaluate("navigator.clipboard.readText()") == text("command")
    page.locator("[data-task=desktop]").click()
    assert text("command") == desktop and not text("copy-state")
    page.locator(".capture img").evaluate("el => el.decode()")
    page.keyboard.press("/")
    assert page.locator("#search").evaluate("el => el === document.activeElement")
    page.locator("#search").fill("coverage unrecognized")
    assert page.locator(".topics a:visible").count() == 0
    page.locator("#search").fill("browser replay")
    assert page.locator(".topics a:visible").first.get_attribute("href") == "wiki/Connect.html"
    page.locator("#search").fill("watched")
    assert page.locator(".topics a:visible").first.get_attribute("href") == "wiki/Coverage.html"
    page.keyboard.press("Escape")
    assert page.locator(".topics a:visible").count() == page.locator(".topics a").count()
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), width


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--chromium")
    parser.add_argument("--wiki", type=Path, help="Overlay a separate static wiki build for integration checks")
    parser.add_argument("--timeout-ms", type=int, default=5000, help="Per-action timeout for busy runners")
    args = parser.parse_args()
    if args.timeout_ms < 1:
        parser.error("--timeout-ms must be positive")
    with temp_site(args.wiki) as (path, base), sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=args.chromium)
        try:
            for width in [320, 390, 1024, 1440]:
                context = browser.new_context(
                    viewport={"width": width, "height": 880}, reduced_motion="reduce",
                    permissions=["clipboard-read", "clipboard-write"] if width != 390 else [],
                )
                errors = []

                def guard(route):
                    request = route.request.url
                    if request.startswith(("file://", base)):
                        route.continue_()
                    else:
                        errors.append(request)
                        route.abort()

                page = context.new_page()
                page.set_default_timeout(args.timeout_ms)
                page.on("pageerror", lambda e: errors.append(str(e)))
                page.on("response", lambda r: errors.append(r.url) if r.status >= 400 else None)
                page.route("**/*", guard)
                url = (path / "index.html").as_uri() if width in (320, 1024) else base
                if width == 390:
                    page.add_init_script("Object.defineProperty(navigator, 'clipboard', {value: undefined})")
                exercise(page, url, width)
                if width in (390, 1024):
                    check_history_restore(page)
                handoffs = links(page, path)
                page.locator('.topics a[href="wiki/Coverage.html"]').click()
                assert urlsplit(page.url).path.endswith("/wiki/Coverage.html")
                page.locator('a[href="../index.html"]').first.click()
                page.locator("#lab").wait_for(state="visible")
                if width == 1440:
                    for href in handoffs:
                        page.goto(base + href)
                        assert page.locator("h1").count() and page.title(), href
                assert not errors, errors
                print(f"{width}px · {urlsplit(url).scheme} · interactions and {len(handoffs)} wiki targets passed")
                context.close()
        finally:
            browser.close()


if __name__ == "__main__":
    main()
