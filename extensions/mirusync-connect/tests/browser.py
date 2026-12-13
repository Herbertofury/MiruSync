"""Real HTML5 playback -> Connect popup export -> Rust CLI -> disposable SQLite.

A test-only Chrome transport boundary connects the production popup and recorder.
This checks observed playback, not an installed extension, a provider or an account.
"""
import argparse
import json
import sqlite3
import subprocess
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from shutil import copytree
from tempfile import TemporaryDirectory
from threading import Thread

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
TITLE = "Tidal Archive S02E05"


class LocalSite(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def end_headers(self):
        if self.path == "/popup.html":
            self.send_header("Content-Security-Policy", self.policy)
        super().end_headers()


def fixture(directory):
    site = directory / "fixture"
    copytree(ROOT / "extension", site)
    LocalSite.policy = json.loads((site / "manifest.json").read_text())["content_security_policy"]["extension_pages"]
    (site / "index.html").write_text(
        """<!doctype html><html lang="en"><head><title>Private title sentinel</title></head>
        <body>
        <video id="clip" controls muted preload="auto"></video>
        <script>
          // The minimal local server has no Range support. A complete in-memory
          // WebM makes the seek exercise deterministic, without player mocks.
          fetch('fixture.webm?private=never-export').then(r => r.blob()).then(blob => {
            document.querySelector('#clip').src = URL.createObjectURL(blob);
          });
        </script>
        <video controls></video>
        <iframe src="popup.html" width="375" height="620" title="Popup"></iframe>
        </body></html>""", encoding="utf-8"
    )
    subprocess.run([
        "ffmpeg", "-loglevel", "error", "-n", "-f", "lavfi", "-i",
        "testsrc2=size=160x100:rate=12:duration=10", "-c:v", "libvpx",
        "-deadline", "realtime", "-cpu-used", "8", "-threads", "1", str(site / "fixture.webm")
    ], check=True)
    return site


def replay(tool, database, filename):
    def invoke(*args):
        return subprocess.check_output([str(tool), *args], text=True)

    invoke("replay", database, filename)
    first = invoke("list", database)
    invoke("replay", database, filename)
    assert invoke("list", database) == first, "duplicate replay changed library"
    with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True) as db:
        [(title, season, episode, viewed, duration, watched)] = db.execute(
            "SELECT title,season,episode,viewed_ms,duration_ms,watched FROM media"
        )
        assert (title, season, episode) == ("Tidal Archive", 2, 5)
        assert db.execute("SELECT count(*) FROM sessions WHERE playing").fetchone()[0] == 0
        assert db.execute("SELECT count(*) FROM journal WHERE action=1").fetchone()[0] == watched
    return viewed, duration, watched


def exercise(page, base, directory, tool):
    errors = []
    page.on("pageerror", lambda exc: errors.append(str(exc)))
    page.on("console", lambda e: errors.append(e.text) if e.type == "error" else None)

    def restrict(route):
        if route.request.url.startswith((base, "blob:")):
            route.continue_()
        else:
            errors.append(route.request.url)
            route.abort()

    page.route("**/*", restrict)
    page.add_init_script(path=ROOT / "tests" / "transport-fixture.js")
    page.goto(base + "?key=not-for-export")
    page.wait_for_function("document.querySelector('video').readyState === 4")
    popup = page.frame_locator("iframe")

    def ui(name):
        return popup.locator("#" + name)

    def reopen():
        page.evaluate("""() => {
          window.detach?.();
          document.querySelector('iframe').remove();
          const next = document.createElement('iframe');
          next.width = '375'; next.height = '620'; next.src = 'popup.html';
          document.body.appendChild(next);
        }""")

    def begin():
        ui("find").click()
        ui("title").wait_for()
        assert ui("video").locator("option").count() == 1
        ui("title").fill("https://invalid.example/secret")
        ui("start").click()
        ui("error").wait_for()
        ui("title").fill(TITLE)
        ui("start").click()
        ui("stop").wait_for()
        assert ui("count").inner_text() == "0", "paused video should not create playing evidence"

    def export(name):
        with page.expect_download() as pending:
            ui("export").click()
        path = directory / (name + ".jsonl")
        pending.value.save_as(path)
        raw = path.read_text(encoding="utf-8")
        for forbidden in ["Private title sentinel", "not-for-export", "never-export", "127.0.0.1", "://"]:
            assert forbidden not in raw, forbidden
        records = [json.loads(x) for x in raw.splitlines()]
        assert records[0]["state"] == "playing"
        assert all(r["source"] == "mirusync-connect" and r["title"] == TITLE for r in records)
        assert all(a["at_ms"] < b["at_ms"] for a, b in zip(records, records[1:]))
        assert len({r["session"] for r in records}) == 1
        return records, replay(tool, directory / "disposable.sqlite", path)

    popup.locator("#find:visible, #error:visible").first.wait_for()
    assert ui("find").is_visible(), ui("error").inner_text()
    assert ui("origin").inner_text() == base.rstrip("/")
    assert page.evaluate("document.querySelector('#clip').paused")
    page.evaluate("window.testPrivate = true")
    reopen()
    ui("error").wait_for()
    assert not ui("find").is_visible()
    page.evaluate("window.testPrivate = false")
    reopen()
    begin()
    page.evaluate("document.querySelector('#clip').play()")
    page.wait_for_function("document.querySelector('#clip').currentTime > 1.65")
    page.evaluate("document.querySelector('#clip').pause()")
    page.wait_for_function("document.querySelector('#clip').paused")
    page.evaluate("document.querySelector('#clip').currentTime = 8")
    page.wait_for_function("!document.querySelector('#clip').seeking && document.querySelector('#clip').currentTime >= 7.9")
    reopen()
    ui("stop").wait_for()
    assert ui("name").inner_text() == TITLE
    page.evaluate("document.querySelector('#clip').play()")
    page.wait_for_function("document.querySelector('#clip').currentTime > 8.5")
    ui("stop").click()
    records, (viewed, duration, watched) = export("skipped")
    states = [r["state"] for r in records]
    assert "seeking" in states and "paused" in states and states[-1] == "stopped", states
    assert 0 < viewed < duration / 2 and not watched, (viewed, duration, watched)
    print(f"Seek: {len(records)} observations, {viewed}/{duration} ms, not watched")
    first_session = records[0]["session"]
    ui("discard").click()
    ui("cancel").click()
    assert ui("export").is_visible()
    ui("discard").click()
    ui("clear").click()
    popup.locator("#find:visible, #error:visible").first.wait_for()
    assert ui("find").is_visible(), ui("error").inner_text()
    page.evaluate("() => { const v = document.querySelector('#clip'); v.pause(); v.currentTime = 0; }")
    page.wait_for_function("!document.querySelector('#clip').seeking")
    begin()
    page.evaluate("() => { const v = document.querySelector('#clip'); v.playbackRate=1.25; return v.play(); }")
    page.wait_for_function("document.querySelector('#clip').ended", timeout=18000)
    records, (viewed, duration, watched) = export("played")
    assert records[0]["session"] != first_session
    assert records[-1]["state"] == "ended"
    assert any(r["rate"] == 1.25 for r in records)
    assert duration >= viewed >= duration / 2 and watched, (viewed, duration, watched)
    print(f"Playback: {len(records)} observations, {viewed}/{duration} ms, watched once after duplicate replay")
    assert not errors, errors


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--tool", required=True, type=Path, help="Path to local compiled miru-tool")
    args.add_argument("--chromium", help="Optional path to a local Chromium binary")
    cli = args.parse_args()
    with TemporaryDirectory() as tmp, sync_playwright() as runner:
        work = Path(tmp)
        site = fixture(work)
        with ThreadingHTTPServer(("127.0.0.1", 0), partial(LocalSite, directory=site)) as server:
            thread = Thread(target=server.serve_forever, daemon=True)
            thread.start()
            browser = runner.chromium.launch(executable_path=cli.chromium)
            try:
                base = f"http://127.0.0.1:{server.server_port}/"
                page = browser.new_page(accept_downloads=True)
                page.set_default_timeout(8000)
                exercise(page, base, work, cli.tool.resolve())
                print("PASS: HTML5 fixture + popup + JSONL + Rust replay; Chrome extension APIs substituted.")
            finally:
                browser.close()
                server.shutdown()
                thread.join()


if __name__ == "__main__":
    main()
