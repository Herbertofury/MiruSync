"""Offline first-use checks. Run with Python Playwright and optional local axe.min.js."""
import argparse
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import sync_playwright

from check_hub import ASSETS, COMMIT, PORTABLE, RELEASE, REPO, SETUP, links, temp_site

BUILD = "https://github.com/Herbertofury/MiruSync/actions/runs/49127948973"
# Pinned to the public v0.1.1 SHA256SUMS, not the manifest inside the ZIP.
PACKAGES = {
    "installer": ("Windows installer", SETUP, "99ae11a565fafe7dde866b0cae7463611e0673b67b66a0aa1f00b34dd36f5edd"),
    "portable": ("Portable ZIP", PORTABLE, "4a0edcb4ace2d247b145839c01cbca644f7c211487f76ba35690072190388a3f"),
}
COMMANDS = {
    "portable-command": r".\mirusync.exe --db .\preview.sqlite",
    "sample-command": r".\miru-bridge.exe snapshot-preview .\watchlist-review.json",
}


def layout(page, width):
    overflow = page.evaluate("""() => {
      const overflowing = Array.from(document.querySelectorAll(
        '#downloads, #downloads a, #downloads pre, .packages, .release-hashes dd, .release-checks, '
        + '#start, #start a, #start pre, #start .steps, '
        + '#source, #source pre, #anime, .anime-demo, .anime-choices, .anime-choices label'
      )).filter(el => el.clientWidth && el.scrollWidth > el.clientWidth + 1);
      return [document.documentElement.scrollWidth, overflowing.map(el => el.outerHTML.slice(0, 80))];
    }""")
    assert overflow == [width, []], (width, overflow)


def keyboard(page, fallback):
    page.locator(".intro .primary").focus()
    page.keyboard.press("Enter")
    page.wait_for_url("**#downloads")
    assert page.locator("#downloads:focus").count()
    for control in [
        "#release-notes", "#releases", "#installer", "#portable", "#backup", "#windows-guide",
        "#review-link", "#downloads a[href='#source']", "#install-evidence", "#windows-checks", "#candidate-evidence", ".verification summary",
    ]:
        page.keyboard.press("Tab")
        assert page.locator(control + ":focus-visible").count(), control
    page.keyboard.press("Space")
    assert page.locator(".verification[open]").count()
    page.keyboard.press("Tab")
    assert page.locator("#release-hashes:focus-visible").count()
    page.keyboard.press("Tab")
    assert page.locator('[data-copy="hash-command"]:focus-visible').count()
    page.keyboard.press("Enter")
    page.wait_for_function("() => document.getElementById('hash-command-state').textContent")
    copied = page.evaluate("getSelection().toString()" if fallback else "navigator.clipboard.readText()")
    assert copied == page.locator("#hash-command").inner_text()
    assert "Get-FileHash -Algorithm SHA256 -LiteralPath" in copied
    assert "extracted folder" not in page.locator("#hash-command-state").inner_text()
    page.locator("#review-link").press("Enter")
    page.wait_for_url("**#start")
    assert page.locator("#start:focus").count()
    page.keyboard.press("Tab")
    assert page.locator("#build:focus-visible").count()
    for name, command in COMMANDS.items():
        button = page.locator(f'button[data-copy="{name}"]')
        button.focus()
        page.keyboard.press("Enter")
        page.wait_for_function("id => document.getElementById(id).textContent", arg=name + "-state")
        state = page.locator("#" + name + "-state").inner_text()
        if fallback:
            assert "selected" in state and page.evaluate("getSelection().toString()") == command
        else:
            assert "extracted folder" in state and page.evaluate("navigator.clipboard.readText()") == command
    assert not page.locator("#portable-command-state").inner_text()
    assert not page.locator("#hash-command-state").inner_text()
    assert not page.locator("#copy-state").inner_text()
    page.keyboard.press("/")
    for query, href in [
        ("windows zip", "#downloads"),
        ("windows installer", "#downloads"),
        ("portable releases", "#downloads"),
        ("v0.1.1", "#downloads"),
        ("stable status", "#downloads"),
        ("0b4dfdb installer", "#downloads"),
        ("windows preview", "#start"),
        ("review d1c45fa", "#start"),
        ("anime sync", "#anime"),
        ("episode remake", "#anime"),
        ("SIMKL website", "wiki/SIMKL.html#three-separate-states"),
        ("windows checksum", "wiki/Windows-Preview.html"),
        ("compatibility lookup", "wiki/Compatibility.html"),
        ("SIMKL watchlist", "wiki/SIMKL.html"),
        ("browser replay", "wiki/Connect.html"),
    ]:
        page.locator("#search").fill(query)
        assert page.locator(".topics a:visible").first.get_attribute("href") == href, query
    page.keyboard.press("Escape")
    assert page.locator(".topics a:visible").count() == page.locator(".topics a").count()


def check(browser, path, base, width, scripts, axe):
    offline = width in (320, 768, 1440) or not scripts
    url = (path / "index.html").as_uri() if offline else base
    errors = []
    context = browser.new_context(
        viewport={"width": width, "height": 850}, reduced_motion="reduce",
        java_script_enabled=scripts, offline=offline,
        permissions=[] if offline else ["clipboard-read", "clipboard-write"],
    )
    try:
        page = context.new_page()
        page.set_default_timeout(45000)

        def guard(route):
            if route.request.url.startswith((base, path.as_uri() + "/")):
                route.continue_()
            else:
                errors.append(route.request.url)
                route.abort()

        page.route("**/*", guard)
        page.on("pageerror", lambda err: errors.append(str(err)))
        page.on("response", lambda r: errors.append(r.url) if r.status >= 400 else None)
        if scripts and offline:
            page.add_init_script("Object.defineProperty(navigator, 'clipboard', {value: undefined})")
        page.goto(url)
        assert page.locator("nav a").first.get_attribute("href") == "#downloads"
        assert page.locator(".packages a").count() == 2
        for name, (heading, filename, digest) in PACKAGES.items():
            card = page.locator("#" + name)
            assert card.is_visible() and card.get_attribute("href") == ASSETS + filename
            assert card.get_attribute("download") is None
            assert card.locator("h3").inner_text() == heading
            assert card.locator(":scope > code").inner_text() == filename
            assert page.locator(f"#{name}-hash").text_content() == digest
        assert page.locator("#release-notes").get_attribute("href") == f"{REPO}/releases/tag/{RELEASE}"
        assert page.locator("#releases").get_attribute("href") == f"{REPO}/releases"
        assert page.locator("#install-evidence").get_attribute("href") == ASSETS + "windows-install-evidence.json"
        assert page.locator("#release-hashes").get_attribute("href") == ASSETS + "SHA256SUMS"
        assert "unsigned prerelease, not a stable build" in page.locator(".release-summary").inner_text()
        assert "Windows installer checks passed" in page.locator(".release-checks").inner_text()
        assert "Not covered by that test" in page.locator(".release-checks").inner_text()
        assert page.locator("#candidate-evidence").get_attribute("href") == "wiki/Readiness.html#v012-candidate"
        assert "It is not a stable release" in page.locator(".release-checks").inner_text()
        assert "Live delivery is unverified" in page.locator(".anime-intro").inner_text()
        assert page.locator("#review-link").get_attribute("href") == "#start"
        assert "Source code" in page.locator("#downloads").inner_text()
        assert page.locator("#backup").get_attribute("href") == "wiki/Privacy.html#keep-a-separate-archive"
        assert page.locator("#windows-guide").get_attribute("href") == "wiki/Windows-Preview.html"
        assert page.locator("#build").get_attribute("href") == BUILD
        assert page.locator("#source-zip").get_attribute("href") == f"{REPO}/archive/{COMMIT}.zip"
        assert page.locator("#review-source").get_attribute("href").endswith(
            "/archive/d1c45fa605a381eabface34edb3a123200ea354d.zip"
        )
        assert page.locator("#start").is_visible() and page.locator("#source").is_visible()
        assert "unsigned" in page.locator(".steps").inner_text()
        assert page.locator(".paths a > span:first-child").all_text_contents() == [
            "Local library", "SIMKL API", "SIMKL website"
        ]
        assert page.locator(".paths a").evaluate_all("els => new Set(els.map(e => e.href)).size") == 3
        for name, command in COMMANDS.items():
            assert page.locator("#" + name).inner_text() == command
        layout(page, width)
        handoffs = links(page, path)
        if scripts:
            keyboard(page, offline)
            if axe:
                page.evaluate(axe)
            for theme in ("dark", "light"):
                if theme == "light":
                    page.locator("#theme").click()
                assert page.locator("html").get_attribute("data-theme") == theme
                layout(page, width)
                if axe:
                    issues = page.evaluate("""async () => (await axe.run(document, {
                      runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa']}
                    })).violations.map(v => [v.id,v.nodes.map(n => n.target)])""")
                    assert not issues, (width, theme, issues)
        else:
            assert not page.locator("[data-copy]:visible").count()
            page.locator('.intro a[href="#anime"]').click()
            page.wait_for_url("**#anime")
            assert page.locator("#anime-cases").is_hidden() and page.locator(".anime-time").is_hidden()
            assert "episode 13" in page.locator("#anime-reason").inner_text()
            assert "Nothing is queued or sent" in page.locator(".anime-demo").inner_text()
            page.locator(".intro .primary").click()
            page.wait_for_url("**#downloads")
            page.locator(".verification summary").click()
            assert page.locator("#hash-command").is_visible()
            layout(page, width)
            page.locator("#review-link").click()
            page.wait_for_url("**#start")
        if scripts and width in (390, 768):
            # Follow the actual keyboard handoff, both offline and from a subpath.
            page.locator('.steps a[href$="#check-package"]').press("Enter")
            page.locator("#check-package").wait_for(state="visible")
            assert page.url.endswith("/wiki/Windows-Preview.html#check-package")
            page.go_back()
            page.locator("#lab").wait_for(state="visible")
            assert page.url == url + "#start"
        assert not errors, errors
        print(f"{width}px · {urlsplit(url).scheme} · JS={scripts} · {len(handoffs)} wiki targets · passed")
    finally:
        context.close()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--chromium", help="Path to an installed Chromium build")
    parser.add_argument("--wiki", type=Path, help="Optional static Wiki export to test in combination")
    parser.add_argument("--axe", type=Path, help="Optional local axe-core bundle for WCAG A/AA checks")
    args = parser.parse_args()
    axe = args.axe.read_text(encoding="utf-8") if args.axe else None
    with temp_site(args.wiki) as (path, base), sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=args.chromium)
        try:
            for width in (320, 390, 568, 768, 1024, 1440):
                check(browser, path, base, width, True, axe)
            check(browser, path, base, 390, False, None)
        finally:
            browser.close()


if __name__ == "__main__":
    main()
