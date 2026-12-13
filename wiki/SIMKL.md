# Local status and SIMKL

Seeing **Watched** in MiruSync isn't a receipt from SIMKL. The offline walkthrough never signs in or changes your account. The command-line bridge handles one explicitly selected event at a time. Live authorization and delivery still need account verification.

## Three separate states

| What to check | What it tells you |
| --- | --- |
| **Local tracking** | **Watched** and **Watch history** describe this local library. The [offline sample](Windows-Preview.md#preview-a-watchlist) is a separate file review, not an import. Neither means you’re signed in. |
| **SIMKL API** | No account is connected by default. A read-only identity check is not permission to write. The bridge requires fresh authorization for an online command and separate confirmation to send an event. Live delivery is unverified. |
| **SIMKL website** | The earlier `d1c45fa` ZIP has no MiruBrowse panel. Builds with [MiruBrowse](SIMKL.md#open-a-public-page) can request public media pages. Website sign-in belongs in your system browser. It does not connect the API or change its queue. |

A signed-out website and an authorized API can coexist. If the website shows a different account, don’t send or retry anything. Confirm the intended account and exact episode first. [MiruSync Connect](Connect.md) records browser video observations. It is not the SIMKL website or a login method.

## Open a public page

MiruBrowse is an **experimental** way to visit public SIMKL pages, not an embedded account login. A network connection and the Microsoft Edge WebView2 Runtime are needed for in-app browsing on supported Windows builds. Local library edits don’t need either.

1. Select one title or episode. Choose **SIMKL** on its card or press Ctrl+B to open **MiruBrowse**.
2. Paste the public `https://simkl.com/` link for the movie, anime or TV series, without tracking parameters, fragments or sign-in codes. Alternatively, choose **Visit in MiruBrowse** under **SIMKL home**, navigate to the right title and select **Use page**.
3. Check the destination before continuing. A series link uses the card’s episode number. A valid address does **not** prove it is the right show. Check remakes, numbering and specials yourself. Use one episode, not a range.
4. Choose **Open in MiruBrowse** or **Open in system browser**. Use **Back to library** (or **Library** in a narrow window) to return. **Forget link** clears the card link. Links are remembered only until you quit.

If WebView2 is unavailable, choose the system browser yourself. [Check the runtime](Troubleshooting.md#webview2) if needed. Don’t paste a private login redirect into MiruBrowse. Opening a public page is not a watch event, a list import or evidence of live sync.

## Two watchlist previews

- **`snapshot-preview`** reads the included synthetic JSON file offline. [Try the example](Windows-Preview.md#preview-a-watchlist). No login is needed.
- **`watchlist-preview`**, where included, is an **online, read-only** command. It needs a registered public client, separate system-browser approval and the matching numeric API account. It is designed to display a temporary list, not import it or send changes. Local tests don’t verify a live account. See [MiruBridge](../crates/miru-bridge/README.md) before using real data.

## Inspect local events

From the source checkout, use the separate test database from [Getting started](Getting-Started.md#windows-quick-start). Mark one test title watched in the native app, close it, then run:

```powershell
cargo run --locked -p miru-bridge -- events "$db"
```

Look for the event number, action and intended episode. The listing can reveal private titles. An empty list is normal if you only added a title without starting playback or changing its watched state.

For real items, the [bridge guide](../crates/miru-bridge/README.md) covers previewing the proposed request, staging one confirmed ID, reviewing the queue by account and cancelling a pending item. These steps do **not** send the event. Never send synthetic test events to a live account. The interactive account and send commands are separate online actions.

## What counts as success

| State | Meaning |
| --- | --- |
| Pending | Staged locally. No delivery confirmed. |
| Cancelled | The pending event was cancelled locally. |
| NeedsAuth | Obtain a new grant for the correct account. |
| Deferred | Respect the retry deadline. No automatic retry is implied. |
| Rejected | Check the matching details and registration before retrying. |
| Unknown | The request may have arrived. Check the exact title and account before doing anything else. |
| Acknowledged | The provider response passed the bridge's checks. For a live test, verify the change independently on the same account and episode. |

For a history entry in **Unknown** or **Acknowledged**, the optional `verify` command checks the exact movie or episode without retrying the write. This is an online lookup requiring a fresh grant. A matching timestamp does not prove which client made a change. Verification does not replace the original delivery state.

These are queue states, not desktop controls. A missing queue record doesn't mean success.

## Watching versus history

SIMKL's [scrobble guide](https://api.simkl.org/guides/scrobble) describes reporting playback actions, not constant progress ticks. A now-watching signal is separate from a durable [history addition](https://api.simkl.org/api-reference/simkl/add-to-history). A local completion threshold does not change remote API rules. Starting presence can cause SIMKL to close an earlier session. The bridge does not automatically send pause or stop events.

For a series, confirm the **episode** and its numbering. Season 2, episode 1 might be episode 13 in another catalogue. A matching title alone cannot tell you whether it's a remake, special or different season. Do not send a whole-series change as a shortcut.

## Account safety

A live check requires the correct public client registration, an approved redirect and an explicitly authorized account. [SIMKL Auth V2](https://api.simkl.org/api-reference/auth-v2) describes the browser authorization flow with PKCE. Do not paste a token, password, callback URL or installer containing a personal key into a support report.

Use one disposable item on an authorized test account. Confirm the item ID, direction and original state first. After a timeout or account switch, inspect existing history before retrying. A local correction isn't permission to delete remote history.

[Protect your library](Privacy.md) · [Understand provider failures](Troubleshooting.md#local-only)
