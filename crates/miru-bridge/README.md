# MiruBridge · SIMKL

Read your SIMKL watchlist, transfer a reviewed event, or supervise one
explicitly mapped first watch on Windows. Outside that interactive command,
playing a file, opening the app, inspecting the queue or staging a match does
**not** contact SIMKL. No default account or credentials retained in files.

## Review without an account

Run from the repository root. Substitute your existing MiruCore SQLite
path, the event number shown by `events`, the exact numeric SIMKL movie
or series ID, and your own numeric account ID. Values below are examples;
**never send a fixture event to a live account**.

```sh
cargo run -p miru-bridge -- events library.sqlite3
cargo run -p miru-bridge -- preview library.sqlite3 2 101
cargo run -p miru-bridge -- stage library.sqlite3 42 2 101 --confirmed
cargo run -p miru-bridge -- status library.sqlite3 42
cargo run -p miru-bridge -- cancel library.sqlite3 42 2
```

Review the local title, catalog, year, season and episode against the actual
SIMKL page before confirming. There is **no automatic matching by title**.
The preview shows the outgoing body. The `events` and preview commands display
private information locally; do not redirect their output to shared logs.
Back up the private database and its adjacent `.simkl.sqlite3` queue together
when the tracker is closed. Never put either in a public issue or commit.

### Correct a match before sending

If you mistyped a SIMKL ID, preview the right one, then use the old and new
IDs together. For example, to replace #102 with #101 on event 2:

```sh
cargo run -p miru-bridge -- preview library.sqlite3 2 101
cargo run -p miru-bridge -- rematch library.sqlite3 42 2 102 101 --confirmed
```

This only changes the local match for one account. It requires **Pending**
with **zero attempts**, an unchanged local title and event, and the expected
old ID. If someone changed the match first, check `status` again. It never
reopens a cancelled event or retargets a delivery that may have reached SIMKL.

## Read your SIMKL watchlist without importing it

Use a [V2 desktop registration](https://api.simkl.org/api-reference/auth-v2)
with the loopback redirect `http://127.0.0.1/auth/simkl`. Use the **public
client ID**, not a secret or a token. Run these commands in an interactive
terminal. For the second command, replace `42` with the numeric API account
from the first command.

```sh
cargo run --locked -p miru-bridge -- account PUBLIC_CLIENT_ID
cargo run --locked -p miru-bridge -- watchlist-preview 42 PUBLIC_CLIENT_ID
```

1. Open each command's temporary link in your system browser on this
   computer. Approve **read only**. This is SIMKL API authorization, not
   sign-in to the SIMKL website in MiruBrowse. Neither the website's account
   nor the profile name can authorize access to the watchlist.
2. If [the API account](https://api.simkl.org/api-reference/simkl/get-user-settings)
   matches, the second command reads shows, movies and anime in order.
   Review your **private titles** in the terminal. The preview never opens
   your on-disk library or sends media changes.
3. Type `refresh` to check for changes. Press Enter to finish, discard the
   in-memory preview and request revocation of this one grant. If authorization
   expires during a read, type `reconnect` to retry from the last good
   watermark with a new read-only grant for the same account. No polling,
   background refresh, retained credentials or persistent import. Do not run
   the command on a timer: each new process starts with a fresh baseline.

The [sync sequence](https://api.simkl.org/guides/sync) reads activities
first. Manual refreshes fetch only changed watchlist rows using the previous
watermark, or audit IDs after removals. A missing ID is flagged, never
deleted. Oversized list responses (`400 max_items` or above the 32 MiB
per-response memory guard) are split by type and then status. Nothing is
silently truncated. If even one bucket is too large or a read otherwise
fails, the command stops without showing a partial result. Respect any
[cooldown](https://api.simkl.org/resources/rate-limits) before restarting.

For native callers, `miru_bridge::import::Watchlist::new(&library, account)`
performs no network access. Call `refresh(&mut session)` on a worker with an
explicit read-only session. On a failed refresh, `view()` still holds the
last complete result. After authorization fails, disconnect and pass a fresh
grant for the same API account to that same watchlist. A write-capable or
mismatched grant is rejected before any list reads. These summaries do not
establish individual episode watches, ratings, rewatches or playback.

## Optional one-shot transfer

1. Use a [SIMKL AUTH V2](https://api.simkl.org/api-reference/auth-v2)
   **Mobile, desktop & browser apps** registration with the loopback redirect
   `http://127.0.0.1/auth/simkl`. Only its **public client ID** is needed.
   Never supply a password, cookie, secret or user token.
2. If you need your account number, run
   `cargo run -p miru-bridge -- account PUBLIC_CLIENT_ID`. Open the short-lived
   local link in your system browser on the same computer. SIMKL's consent
   screen requests read access only. MiruBridge reads the numeric
   [account ID](https://api.simkl.org/api-reference/simkl/get-user-settings).
3. Stage a **real**, reviewed event as above. Do not cancel it if you want to send it.
4. Only if you intend to write this one event, use
   `cargo run -p miru-bridge -- send LIBRARY ACCOUNT EVENT SIMKL_ID PUBLIC_CLIENT_ID`.
   Sign in to the matching account; this time the consent screen includes
   `media:write`. Review again, then type the exact confirmation. Press Enter
   instead to leave the event pending. A noninteractive pipeline cannot send.
5. Read `status`. A local watch flag and queue acceptance are **not** proof
   of remote completion. Check the exact episode or movie on SIMKL.
6. For an **Acknowledged** or **Unknown** history delivery, run
   `cargo run -p miru-bridge -- verify LIBRARY ACCOUNT EVENT SIMKL_ID PUBLIC_CLIENT_ID`.
   This optional [one-title lookup](https://api.simkl.org/api-reference/simkl/get-watched)
   requests only the approved movie or series, with episode detail for series.
   SIMKL requires [write scope on POST](https://api.simkl.org/api-reference/oauth2-scopes),
   including this status lookup. It does not add, edit, remove or retry history.
   Wait until the account cooldown ends. If a process was interrupted while
   sending, this may take 30 seconds.

A movie requires matching IDs and Completed status. For episodes, the exact
season and episode must have an explicit watch flag; a completed series or
a nearby episode is insufficient. A matching timestamp means the same UTC
second, **not** attribution to MiruBridge. Verification leaves the original
delivery state untouched, even when the remote title is watched.

[OAuth](https://api.simkl.org/api-reference/oauth2-authorization-code) uses a
different private loopback port, random state and S256 PKCE verifier for each
attempt. The callback checks issuer, state, path and host. CLI sign-in times
out after five minutes. A grant lasts only in process memory here; the CLI
requests revocation after each online command. That request is **not proof**
of revocation. For interrupted commands, check
[Connected Apps](https://simkl.com/settings/connected-apps/).

## Supervise one exact first anime watch on Windows

Use a player whose Windows media session exposes the correct title and timing.
Open the player but keep the episode paused while you confirm the match. Pick
its exact ID from `miru-tool players`. For the library media ID, `miru-bridge
events` prints `media=...` beside the catalog and episode when an event exists;
the library listing also gives the ID. This flow requires a fresh unwatched
first pass: if local viewing or a manual watch was already recorded, use the
ordinary reviewed send path instead.

Look up the parent SIMKL anime ID on its exact cour's page. Compare the local
episode with the provider's **native sequential episode within that entry**.
For example, a TV database's third-season thirteenth episode can be the first
episode of a separate SIMKL cour. The public catalog check takes only your
app's public client ID and the numeric catalog coordinates; it does not send
your account, filenames or local history.
If you independently know the TVDB coordinates, use `anime-catalog-tvdb
SIMKL_ID TVDB_SEASON TVDB_EPISODE PUBLIC_CLIENT_ID` to inspect the selected
cour's cross-reference. Missing or ambiguous mappings are held for review.
The command never changes the local entry or sends watch history.

```powershell
miru-bridge anime-catalog SIMKL_ID EPISODE PUBLIC_CLIENT_ID
miru-bridge anime-watch LIBRARY ACCOUNT MEDIA SIMKL_ID EPISODE PUBLIC_CLIENT_ID PLAYER_ID
```

Review both entries, type the exact one-shot confirmation and approve the
temporary SIMKL API grant in your system browser. Then start playback. The
observer follows only the named player and tracks only an exact matching
local episode. Unmatched titles, ranges, specials and guessed remaps are
not eligible. Ctrl+C ends the supervised watch; changes that are already in
flight cannot be retracted. Startup does not enable this feature. Neither
MiruBrowse nor the SIMKL website supplies its API identity.

One proven first completion is staged before one send attempt. A transport
failure never triggers a blind resend. The queue can retain a resulting
pending, deferred, or uncertain row for the ordinary reviewed queue tools;
restarting does not resume live-watch consent. If a process was interrupted,
`anime-dismiss LIBRARY ACCOUNT MEDIA` clears abandoned consent without
changing the delivery row. An accepted receipt does not
independently verify the watched episode: use `verify` or check that
episode on SIMKL. This is not unattended background sync, historical
backfill, unwatch mirroring, or rewatch sync.

## What is actually sent?

| Local event | SIMKL consequence |
| --- | --- |
| Watching, still actively playing | [Start](https://api.simkl.org/api-reference/simkl/scrobble-start) with current playhead. SIMKL can auto-complete an eligible **previous** session. No automatic pause, resume or stop yet. |
| Watched, latest completion, including manual marks | [Add to History](https://api.simkl.org/api-reference/simkl/add-to-history) for **one** movie or numbered episode with the original UTC timestamp. This is not a fabricated 80% stop. No season-wide completion or rewatch flag. |
| Unwatched | Local only. No remote removal. |
| Paused tracking, excluded title, missing type, range or ambiguous numbering | Blocked. Correct locally before staging. Anime here uses confirmed sequential numbering, not TVDB remapping. |

## Queue states

- **Pending**: staged locally. **Cancelled**: permanently stopped for that event.
- **Acknowledged**: SIMKL's response passed ID, count, catalog and/or live
  session checks. This is an acknowledgement, not a separate library readback.
- **Deferred**: wait until the displayed Unix-millisecond deadline, then explicitly
  retry. [SIMKL limits](https://api.simkl.org/resources/rate-limits) distinguish
  a write lock, burst limits and daily quotas. **NeedsAuth**: reconnect.
- **Rejected**: the request failed; inspect the match and client registration.
- **Unknown**: the write might have landed. Inspect SIMKL directly. A crash,
  timeout, unexpected response or partial write never triggers a blind retry.

The sidecar keeps separate records by local library, account and event, plus
a fingerprint of the approved identity. It records uncertainty **before**
network I/O. It stores neither raw titles nor response bodies. Retry pressure
is shared per account within this sidecar. No bulk import, unattended automatic retry,
account vault, bidirectional sync or other provider support is claimed here.

## Verification

```sh
cargo fmt -p miru-bridge --check
cargo test -p miru-bridge
cargo clippy -p miru-bridge --all-targets --no-deps -- -D warnings
```

Tests use real MiruCore observations and databases, the CLI, a loopback-only
callback, and synthetic provider responses modeled on the official contract.
No SIMKL account or user history was accessed. Live sign-in, writes and remote
readback still need an approved account and app registration.

## Offline watchlist preview (CLI and library API, not live sync)

`miru_bridge::import::Preview` stages **item-level summaries only** from
already available SIMKL-shaped JSON. It has no network client, scheduler,
credential access or write path to MiruCore. The account number labels the
source; it does not authenticate anyone. Data lives only in this preview.
This is not persistent or bidirectional sync.

1. Create one preview with `Preview::new(&library, account)`. Pass its matching
   library, account and the **pre-read** [activities](https://api.simkl.org/api-reference/simkl/get-activities)
   object to `begin`.
2. Use `next_read` to identify the required fixture. Supply that ticket and
   its matching response to `accept`; keep the returned batch. Baselines run
   shows, movies, anime in order. Later watchlist changes request a combined
   delta using the **previous** unmodified `all` timestamp. A fresh account
   with a null timestamp never gets a fabricated `date_from`.
3. Call `finish` only after all steps. Failed, stale, out-of-order, incomplete
   and interrupted batches leave the last preview intact. A `max_items`
   response needs narrower requests; this planner does not retry or split it.
4. Review `items`, `possible_removals` and `missing_details` separately.
   [IDs-only audits](https://api.simkl.org/guides/sync#detecting-deletions)
   never delete an item. A missing row in a delta means nothing on its own.
   Matching uses catalog and numeric ID, not titles.

No episode watches are inferred from counts. Ratings, playback, settings,
custom-list changes, rewatch sessions and per-episode imports are outside
this watchlist preview. Do not combine an eventual full-library cache with
redundant per-item lookups. Run the isolated tests with
`cargo test --locked --offline -p miru-bridge --lib import::tests` after
dependencies are cached.

### Run the local snapshot fixture

From the repository root, with Rust dependencies already cached:

```sh
cargo run --locked --offline -p miru-bridge -- snapshot-preview crates/miru-bridge/fixtures/watchlist-review.json
```

The sample contains a complete baseline, a later update, and an IDs-only
audit. Its output keeps the previous film under `possible_removals` and
lists the newly observed ID under `missing_details`. It does not delete
anything or mark a watch. No account sign-in, network request, SQLite file,
or bridge outbox is involved. The command prints JSON only after validating
the complete fixture.

Use a regular JSON file under or equal to 8 MiB with `schema: 1`, a positive
`account` label, and a nonempty ordered `batches` array. Each batch contains
`activities` and `responses`. Each response includes the same account label,
a `read` object, HTTP `status` (recorded in the fixture, never requested), and
the JSON `body`. Read kinds are `baseline` and `audit_ids` with `catalog`,
or `delta` with the exact previous `date_from`. Keep the response order the
planner expects. Use synthetic or deliberately sanitized snapshots; the
review output includes item titles but does not include the account label.
