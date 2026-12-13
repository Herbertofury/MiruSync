# MiruSync field guide pipeline

Edit [the Markdown pages](../../wiki/Home.md) once. The same files power the GitHub Wiki candidate and [the static guide](../../site/wiki/index.html). The hub and guide work from disk with relative links and no remote scripts, fonts or search APIs. Search with **/** or **Ctrl/⌘ K**; arrow keys select a result and Escape closes the dialog. Markdown and no-JavaScript readers retain the article links and navigation.

## Regenerate and verify

Run at the repository root. Python 3.10+ and Pandoc (tested with 3.1.11.1) are **maintainer tools**, not dependencies of MiruSync or the rendered pages. Browser QA also uses Python Playwright and Chromium.

```sh
python3 docs/wiki/build.py
python3 docs/wiki/build.py --check --with-hub
python3 docs/wiki/check_browser.py
```

Use `--chromium /path/to/chromium` for a local browser build, `--site /path/to/site` for a packaged site, and `--screenshots /new/preview/folder` for manual review. The browser test stays offline, with disposable state, and checks all guides at 320, 390 and 1440 CSS pixels, link destinations and fragments, keyboard search, light mode, Copy, mobile navigation and no-script fallback.

- Use simple inline Markdown links with relative `.md` destinations. Keep one plain H1 per page and use uncomplicated H2 headings for predictable GitHub fragments.
- Update the sidebar and `NAV` in the renderer together. Newly added tasks need exactly one placement in the readiness index. The [acceptance ledger](../../project/STATUS.md) is authoritative; guide membership is not a pass.
- Check in updated generated HTML and `site/wiki/index.js`. The CSS, interactive behavior and template are maintained separately. Review the diff before publication. For another source branch or an approved stable commit, pass the same `--ref` to generation, checks and export.

## Stage a native Wiki candidate

```sh
python3 docs/wiki/build.py --export-wiki ../MiruSync-wiki-candidate
```

This writes only to a **new** directory. It expands repository-relative links into [full Wiki URLs](https://docs.github.com/en/communities/documenting-your-project-with-wikis/editing-wiki-content) and includes [the sidebar and footer](https://docs.github.com/en/communities/documenting-your-project-with-wikis/creating-a-footer-or-sidebar-for-your-wiki). It does not clone, replace a checkout, commit or push anything. GitHub renders its own layout; custom search and themes are features of the static guide only.

The source preserves the original greeting from GitHub Wiki `14dbe32bf4ff73eb1691bf082c3b36bc92357b43`. Compare the candidate against the **current** [separate Wiki repository](https://docs.github.com/en/communities/documenting-your-project-with-wikis/adding-or-editing-wiki-pages) before any authorized publication. Keep newer edits and unrelated files. Before calling it live, verify the linked project ref exists, then read back each hosted page and its navigation.
