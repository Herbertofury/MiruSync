# Local status and SIMKL

**Watched** means MiruSync recorded a local watch. To check an anime episode, [review the match](SIMKL.md#review-an-anime-episode) before you authorize anything. To check a previous attempt, [read the queue](SIMKL.md#what-counts-as-success) before trying again.

## Three separate states

| Where you look | What it tells you |
| --- | --- |
| **Local tracking** | **Watched** and **Watch history** refer to this library. Playback, bookmarks and manual edits need no account. |
| **SIMKL API** | Off by default. A pending event is local. An account lookup or watchlist read does not authorize sending history. Live sign-in, delivery and readback are unverified. |
| **SIMKL website** | [MiruBrowse](SIMKL.md#open-a-public-page) opens public pages in supported builds. Signing in through your system browser does not select a bridge account or change its queue. |

The site and API can have different accounts. Stop if either identity is unexpected. [MiruSync Connect](Connect.md) records browser video observations, not SIMKL credentials.

## Review an anime episode

Match **one SIMKL anime title ID plus one regular episode number**. Check the release year, edition and episode title or air date. On a public address like `simkl.com/anime/ID/title/episode-13`, `ID` identifies the anime entry and `13` is the episode. Neither is your account number, a local row number or the ID of an individual episode.

| What you see | What to do |
| --- | --- |
| `Aerial River - 13` | If the chosen entry actually lists this episode as 13, review that pair. The filename alone proves nothing. |
| `Aerial River S02E01` | Keep it local. A new run may start at 1 under another ID, or continue the prior count. Never add 12 or strip the season to force a match. |
| `13-14`, `OVA 1`, `SP 1` or no episode | Don't split one watch into two, count a special as regular episode 1 or mark the entire series. |
| Two editions both have episode 13 | Compare release dates and titles. If the exact entry is still unclear, leave both unlinked. |

These are invented examples. [SIMKL’s anime guide](https://api.simkl.org/guides/anime) separates native numbering from TVDB season mapping. The [episode list](https://api.simkl.org/api-reference/simkl/get-anime-episodes) uses the parent **anime** ID. Regular episodes are sequential within that entry; specials use season zero. A number from another catalog isn't a substitute. [Check this match before playing](SIMKL.md#opt-in-to-an-anime-queue).

## Open a public page

MiruBrowse is **experimental**. In-app browsing needs a network connection and Microsoft Edge WebView2 on Windows. The earlier `d1c45fa` ZIP has no panel. Local library edits need neither a browser nor a connection.

1. Select a card. Choose **SIMKL** or press Ctrl+B.
2. Paste a public `https://simkl.com/` movie, anime or TV link without query strings, fragments or sign-in codes. Alternatively choose **Visit in MiruBrowse** under **SIMKL home**, navigate to the title and choose **Use page**.
3. Compare the destination with your selection. For anime, use a single sequential episode. Stop if the numbers differ. This panel won’t convert seasons or ranges. An unnumbered anime title can open its title page only.
4. Choose **Open in MiruBrowse** or **Open in system browser**. Use **Back to library** (or **Library** in a narrow window) to return. **Forget link** clears the card link.

In v0.1.1, **Local: Absolute episode** means the card has one sequential number, not that the show is correct. **Title only** accepts just the anime title page. **Special**, **Season numbering**, **Episode range** and **Check numbering** don't give you a regular episode link.

Card links last only until you quit. They don't enable sync. If WebView2 is unavailable, choose the system browser or [check the runtime](Troubleshooting.md#webview2). Keep website sign-in in your system browser.

## Inspect local events

In PowerShell beside the extracted tools, use the disposable `$db` from [First run](Windows-Preview.md#first-run). Close the desktop after marking a test episode watched. These commands inspect your build and local library; they do not contact SIMKL.

```powershell
.\miru-bridge.exe --help
.\miru-tool.exe list "$db"
.\miru-bridge.exe events "$db"
```

`MEDIA` identifies a library item. `EVENT` identifies an action on that item. A title can have several events. If you can't distinguish two rows, stop rather than choosing the first. Adding a title without playing it or changing its watch state can leave the events list empty. Keep this output private.

In PowerShell, use `.\miru-bridge.exe` and `.\miru-tool.exe` for the shorter commands below when you’re in their folder. From a [source checkout](Getting-Started.md#windows-quick-start), inspect events with:

```powershell
cargo run --locked -p miru-bridge -- events "$db"
```

## Opt in to an anime queue

**Windows v0.1.1 · One supervised episode.** Check `miru-bridge --help` first. The v0.1.0 package has the [manual bridge](SIMKL.md#manual-transfer) only. Live delivery is unverified. For testing, use only an approved test account with explicit write permission. Never send a replay or fictional title.

1. **Choose a fresh episode.** Add one real, not-yet-watched anime episode before playback. Check its category and number. Use `miru-bridge anime-items LIBRARY` to find `media=` beside the right title and episode. Check `miru-tool list LIBRARY` for zero credit and `miru-bridge events LIBRARY` for prior watches. Stop if this isn't a fresh first watch. A manual mark, replay import or rewatch doesn’t qualify.
2. **Check the catalog.** For a separate read-only check, run `miru-bridge anime-catalog SIMKL_ID EPISODE PUBLIC_CLIENT_ID` in an interactive terminal. Use your registered app’s public client ID. This online lookup checks the [parent title](https://api.simkl.org/api-reference/simkl/get-anime) and a single aired regular episode. It sends no local filename and doesn't sign in, save a mapping or write history. If you know the TVDB coordinates, `miru-bridge anime-catalog-tvdb SIMKL_ID TVDB_SEASON TVDB_EPISODE PUBLIC_CLIENT_ID` checks a cross-reference only. It doesn't convert the file.
3. **Check the account.** `miru-bridge account PUBLIC_CLIENT_ID` requests read-only access in your system browser. Use its numeric `ACCOUNT`, not your username. Check the exact episode is unwatched on that same account before the trial. If you can't establish a baseline, stop. See [registration and permissions](../crates/miru-bridge/README.md).
4. **Choose one player.** Stop other trackers, including desktop tracking. Open the intended player with the clip paused at the start. Use `miru-tool players` to find the exact current `PLAYER_ID`. If it isn’t listed, [stop here](Troubleshooting.md#missing-or-wrong-episode).

Run this from the folder containing the new tools. Replace `LIBRARY` with the existing database path and the other capitals with the values above. Never substitute a secret or token for the public client ID.

```text
.\miru-bridge.exe anime-watch "LIBRARY" ACCOUNT MEDIA SIMKL_ID EPISODE PUBLIC_CLIENT_ID "PLAYER_ID"
```

**Before pressing Play:** compare the local and SIMKL titles, edition, episode, account and player. Press Enter without typing the confirmation to decline. Only type the displayed `WATCH` phrase if you want **one history write at completion**. Approve the same API account in your system browser. Wait for “Watching the confirmed episode” before you play.

Keep this terminal open. A seek doesn't earn credit. Ctrl+C stops the listener but cannot undo a write in flight. A qualifying event is staged locally before one delivery attempt. The queued record can survive interruption. A restart never authorizes another send. Check [status](SIMKL.md#what-counts-as-success) before any manual recovery.

**After a crash:** confirm the watcher is no longer running. If an abandoned opt-in blocks the library, `miru-bridge anime-dismiss LIBRARY ACCOUNT MEDIA` clears that one local consent. Use the original **media** ID, not the event number. It makes no SIMKL request and leaves delivery records unchanged. Check `status` separately.

This command doesn't run at startup, save a token, send on reconnect, or approve the next episode. It doesn't cover movies, TV or rewatches.

## Manual transfer

For a single event, the [bridge guide](../crates/miru-bridge/README.md) explains `preview`, `stage`, `status` and `cancel`. Preview the **event** against the exact provider title ID. Staging records your decision in the local `.simkl.sqlite3` file beside your library. [Back up both files](Privacy.md#keep-a-separate-archive). Don't stage the same watch twice.

`send` starts the manual write flow. Confirm the exact account, episode and action before agreeing. Press Enter instead of confirming to leave the event pending. For an incorrect provider ID on an unattempted **Pending** manual item, review `rematch` first. A local **Mark unwatched** does not remove remote history.

## What counts as success

Run `miru-bridge status LIBRARY ACCOUNT` locally. Find the same **event**, SIMKL title and attempt count. A missing row isn’t a receipt. A server can acknowledge one episode without echoing its number.

| Queue state | Next step |
| --- | --- |
| Pending | Staged locally. No delivery confirmed. |
| Cancelled | Stopped locally. This doesn't delete anything on SIMKL. |
| NeedsAuth | Obtain a new grant for the correct account. |
| Deferred | Respect the retry deadline. No automatic retry is implied. |
| Rejected | Check the match and registration before retrying. |
| Unknown | The request may have arrived. Check the exact account and episode. Don't resend blindly. |
| Acknowledged | The response passed the bridge's checks. Verify the episode independently. |

For an interrupted **Pending** event, review the original ID and action before using the [manual send flow](SIMKL.md#manual-transfer). Never restage an uncertain write. [Check the exact episode](SIMKL.md#check-the-exact-episode) instead.

## Check the exact episode

For **Unknown** or **Acknowledged** history, `miru-bridge verify LIBRARY ACCOUNT EVENT SIMKL_ID PUBLIC_CLIENT_ID` checks the selected item online without retrying the write. This [watched lookup](https://api.simkl.org/api-reference/simkl/get-watched) needs another grant with [write scope](https://api.simkl.org/api-reference/oauth2-scopes) because it uses POST. It does not edit history or change the delivery state.

Check the same account, catalog ID and **that episode's own watched flag**. A series marked completed, an episode count or a neighboring episode doesn't prove this watch. Missing or contradictory details are inconclusive. Even the same UTC second cannot tell you which client recorded it.

**For a supervised trial**, note these results separately: one local completion, one queue event and attempt, response state, then the exact episode's change from unwatched to watched. Check neighboring episodes are unchanged. An already watched episode can't demonstrate a new change. If the response is **Unknown**, keep that uncertainty even if the remote flag now says watched. Never resend just to test.

## Watching versus history

**Watching** can report a current playhead through `/scrobble/start`. Starting presence can finish an eligible previous SIMKL session. The [scrobble guide](https://api.simkl.org/guides/scrobble) describes player actions, not timer or seek updates. Its default **80%** stop threshold is not MiruSync's [50% local viewing rule](Coverage.md#a-24-minute-episode). The manual bridge doesn't send automatic pause or stop calls.

**Watched** uses [Add to History](https://api.simkl.org/api-reference/simkl/add-to-history) for one reviewed item with the watch time. For anime, check for one explicitly numbered episode. Never substitute a whole season, a series completion or a made-up stop percentage. See [how the Windows trackers differ](Benchmarks.md#compare-anime-tracking).

## Two watchlist previews

- **`snapshot-preview`** reads a [synthetic file offline](Windows-Preview.md#preview-a-watchlist). No login, network request or library import.
- **`watchlist-preview`** reads a private list online after separate, read-only system-browser authorization for the matching numeric API account. It displays a temporary list. It doesn't import items, prove an episode was watched or send changes.

## Account safety

Use a registered [SIMKL Auth V2](https://api.simkl.org/api-reference/auth-v2) public desktop client with an approved redirect. Follow the system-browser prompt for account operations. Never share tokens, passwords, authorization URLs, callback URLs or an installer containing a personal key.

Use only an explicitly approved test account for a live check. Confirm the original state and intended direction first. After a timeout or account switch, inspect the provider before retrying.

[Protect your library](Privacy.md) · [Troubleshoot a missing update](Troubleshooting.md#local-only)
