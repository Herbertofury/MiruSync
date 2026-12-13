# MiruSync field guide pipeline

Edit [the Markdown pages](../../wiki/Home.md) once. The same files power the GitHub Wiki candidate and [the static guide](../../site/wiki/index.html). The hub and guide work from disk with relative links and no remote scripts, fonts or search APIs. Search with **/** or **Ctrl/⌘ K**; arrow keys select a result and Escape closes the dialog. A task ID such as **T067** jumps directly to its original requirement, not a completion claim. Markdown and no-JavaScript readers retain the article links and navigation.

## Regenerate and verify

Run at the repository root. Python 3.10+ and Pandoc (tested with 3.1.11.1) are **maintainer tools**, not dependencies of MiruSync or the rendered pages. Browser QA also uses Python Playwright and Chromium.

```sh
python3 docs/wiki/build.py
python3 -B -m unittest discover -s docs/wiki -v
python3 docs/wiki/build.py --check --with-hub
python3 docs/wiki/check_browser.py
```

Use `--chromium /path/to/chromium` for a local browser build, `--site /path/to/site` for a packaged site, and `--screenshots /new/preview/folder` for manual review. The browser test stays offline, with disposable state, and checks all guides at 320, 390 and 1440 CSS pixels, link destinations and fragments, keyboard search, light mode, Copy, mobile navigation and no-script fallback. Optional `--axe /trusted/path/to/axe.min.js` adds automated WCAG checks on all pages in dark/390 px and light/1440 px modes (tested with axe-core 4.14.1). Extra asset preloading is disabled so the local-only content security policy stays enforced. This does not replace manual keyboard or screen-reader verification.

- Use simple inline Markdown links with relative `.md` destinations. Keep one plain H1 per page and use uncomplicated H2 headings for predictable GitHub fragments.
- Update the sidebar and `NAV` in the renderer together. Newly added tasks need exactly one placement in the readiness index. The [acceptance ledger](../../project/STATUS.md) is authoritative; guide membership is not a pass.
- Check in updated generated HTML and `site/wiki/index.js`. The CSS, interactive behavior and template are maintained separately. Review the diff before publication. The static guide also renders the referenced source documents in `site/wiki/sources/`. Rerun generation after changing those documents, including the acceptance ledger. The standalone site does not depend on an unpublished branch.

## Qualify a specific combination

Edit [the compatibility register](../../project/COMPATIBILITY.json), not the generated [evidence lookup](../../wiki/Compatibility.md). The offline site reuses those tables, with local-only filtering by name, scope and evidence level, and a direct link to the same JSON. Use Save As in your browser to keep a copy. All rows and qualification notes work without scripts. Only include public-safe evidence. Never put user paths, tokens, account IDs or live activity in this register.

- Keep separate rows for operating systems, account operations, embedded provider websites, browser integrations and individual streaming sites. Generic language in the brief is a research direction, not a certified target.
- A **designed** row describes a goal. **Fixture-tested** requires a concrete observation with verifiable test references and explicit limitations. **Verified-target** requires a run on the named target and evidence checked by a purpose-built verifier. One platform, file, account operation or version does not certify another.
- Update the verifier and tests when adding or changing a qualification. The build checks named lists against the brief, gate IDs, required evidence files and markers, and the five Linux mpv trials including the serialized receipt hashes and checkpoint range. These are consistency checks, not a rerun of player tests or proof of live provider access. Include the actual run details and redacted evidence in review.
- Regenerate and run the checks above. Inspect the guide and its source JSON together before packaging. Review the stale-output check if the developer checkout and bundled site differ.

## Stage a native Wiki candidate

```sh
python3 docs/wiki/build.py --export-wiki ../MiruSync-wiki-candidate
```

This writes only to a **new** directory. By default, referenced source documents accompany the native Wiki under `Reference-*.md`. To point the native Wiki to an already published source commit instead, supply its SHA via `--ref`. It expands repository-relative links into [full Wiki URLs](https://docs.github.com/en/communities/documenting-your-project-with-wikis/editing-wiki-content) and includes [the sidebar and footer](https://docs.github.com/en/communities/documenting-your-project-with-wikis/creating-a-footer-or-sidebar-for-your-wiki). It does not clone, replace a checkout, commit or push anything. GitHub renders its own layout; custom search and themes are features of the static guide only.

The source preserves the original greeting from GitHub Wiki `14dbe32bf4ff73eb1691bf082c3b36bc92357b43`. Compare the candidate against the **current** [separate Wiki repository](https://docs.github.com/en/communities/documenting-your-project-with-wikis/adding-or-editing-wiki-pages) before any authorized publication. Keep newer edits and unrelated files. Before calling it live, verify the linked project ref exists, then read back each hosted page and its navigation.

## Check a Windows tracking candidate

[The Windows preview guide](../../wiki/Windows-Preview.md) has a local consistency check on the static site. Open `site/wiki/Windows-Preview.html#check-package` and select the **nine original files**, not a ZIP or user library. Only the expected names are read. The browser reads the manifest, hashes each member, then shows the source revision in the verified `BUILD.md`. No files are run or transmitted. The Markdown and no-script instructions also describe a separate comparison with a trusted ZIP hash.

The checker covers the flat tracking-preview layout in [the workflow](../../.github/workflows/windows-preview.yml). A prior or different build may not have these members. A manifest supplied with the files cannot authenticate the publisher or attest to Windows launch, playback, account delivery or release status.

The Chromium test uses inert fixture bytes for LF/CRLF manifests, tampering, missing, unexpected and duplicate members, invalid metadata and clearing a pending check. To also exercise the real package, extract only its original files to a clean directory. Never point this at a library or general Downloads folder.

```sh
python3 docs/wiki/check_browser.py --package-only --package /path/to/freshly-extracted-preview
```

Compare the printed build label to the approved commit and verify the ZIP separately. Omit `--package-only` and pass `--axe`, `--screenshots` and `--chromium` as above for the full visual checks. Keep the package inputs in `check-package.js` and the independent test fixture in `check_package.py` in sync with intentional packaging changes.
