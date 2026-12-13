# MiruBrowse: open a SIMKL episode from a library card

**Review source only.** This is a public-page browser, not an account manager.
The desktop does not know a SIMKL identity from a filename. Choose the correct
show yourself. MiruSync validates the media type and episode numbering, not
the show's name or whether SIMKL lists that particular episode.

1. Select a library title and click **SIMKL** or press **Ctrl+B** (**Cmd+B**
   on macOS). Merely opening this panel does not contact a provider.
2. Paste a public SIMKL show, movie, anime or matching episode URL. On Windows
   you can alternatively visit **SIMKL home** in MiruBrowse, navigate to the
   show's public page, then select **Use page**. Check the preview. No title,
   filename or database ID goes to a remote search.
3. Click **Open in MiruBrowse** on a supported Windows build, or explicitly
   choose **Open in system browser**. The browser is separate from API
   authorization. A failed embedded launch does not open another application.
4. In the embedded view use **Back**, **Forward**, **Reload** or **Links**.
   **Back to library** closes the child, retaining the current edit and filter.
   A card remembers an approved link for this run; use **Forget link** to
   clear it. No link is written into the library or queued for synchronization.

## Check anime numbering

- A card such as `Moon Show E12` uses an **absolute episode**. A SIMKL
  anime title link proposes episode 12. A link ending in `/episode-2`
  shows both numbers and leaves the card launch buttons unavailable.
- **Special**, **Season numbering**, **Episode range** and **Check numbering**
  require review. MiruBrowse never turns a special into a regular episode,
  infers an offset, or silently picks the first episode from a range.
  Check the release using **SIMKL home**. A title-only card accepts only
  the anime title page.
- **Use page** applies the same checks. A rejected page leaves your draft
  intact. A successful preview checks coordinates, not series identity.
  **Forget link** clears the proposed or remembered link, not any provider
  mapping, playback record, or authorization. No sync is configured here.

## Scope

- Uses the [documented SIMKL media URL shapes](https://api.simkl.org/api-reference/redirect)
  directly. No redirect API, authenticated requests or mark-watched actions.
  For a single TV episode, paste a series, matching season or matching episode
  URL. Anime with absolute episode numbering and movies are also supported.
  Episode ranges, ambiguous numbering, different categories and mismatched
  coordinates require correction. Avoid tracking parameters or fragments.
- Windows MSVC uses [Wry](https://docs.rs/wry/0.58.2/wry/struct.WebViewBuilder.html)
  with a statically linked loader and the installed
  [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
  Other builds offer the explicit system-browser path. The Windows GNU test
  target type-checks the same adapter; it is not the distribution target.
- WebView2 keeps its own local site data under
  `%LOCALAPPDATA%\MiruSync\MiruBrowse\SIMKL`. Do not include that folder in
  reports. **Forget link** does not clear website data or external browser
  history. This view admits public media pages and the SIMKL homepage only.
  Use a normal browser for signing in, account settings and off-site links.
  Website authentication, provider API authorization and synchronization are
  separate. No signed-in website behavior or session restoration is certified.

## Reproduction and acceptance (T031 / T032 / T034 / T036)

Use a disposable database and no signed-in accounts. Add
`The Walking Dead (2010) S01E04`. Open its SIMKL panel and paste
`https://simkl.com/tv/2090/the-walking-dead`. The preview must show
`https://simkl.com/tv/2090/the-walking-dead/season-1/episode-4`. Changing
the supplied episode to 5 must remove both media launch controls. A correction
to the same card by another library connection must invalidate the old link.

On an interactive Windows MSVC build, confirm the public episode really renders
inside the native window. Resize across monitors and DPI settings; verify the
toolbar remains usable. Navigate to another allowed media page, try history
and reload, then return to the library. Check that the child and its browser
processes shut down, no watched status or events changed, and the selected card,
search and draft survived. Repeat with a missing runtime on a disposable
machine: the library must launch, a visible fallback must appear, and a system
browser must only open after explicit selection.

From the repository root:

```sh
cargo fmt --all -- --check
cargo test --locked -p miru-desktop --all-targets
cargo clippy --locked -p miru-desktop --all-targets -- -D warnings
```

Linux GPUI/WGPU layout captures (set `MIRUSYNC_SHOTS` to an empty test folder):

```sh
cargo test --locked -p miru-desktop capture_browse -- --ignored --test-threads=1
```

The recording child in tests and the Windows control layout rendered on Linux
are not native WebView2, network, sign-in, process teardown or release evidence.
