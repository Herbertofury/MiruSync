# MiruBridge · SIMKL

A **manual, one-event** bridge from MiruCore's journal to SIMKL. Merely
playing a video, opening the app, inspecting the queue or staging a match
does **not** contact SIMKL. No default account. No account tokens in files.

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

[OAuth](https://api.simkl.org/api-reference/oauth2-authorization-code) uses a
different private loopback port, random state and S256 PKCE verifier for each
attempt. The callback checks issuer, state, path and host. CLI sign-in times
out after five minutes. A grant lasts only in process memory here; the CLI
requests revocation after each online command. That request is **not proof**
of revocation. For interrupted commands, check
[Connected Apps](https://simkl.com/settings/connected-apps/).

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
is shared per account within this sidecar. No bulk import, automatic retry,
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
