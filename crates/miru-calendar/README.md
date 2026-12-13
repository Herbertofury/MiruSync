# MiruCalendar

Build an agenda from **local files**, then export only the releases you want to a private iCalendar file. This Rust crate makes no network requests. It does not sign in to a provider, monitor feeds, install a background task, or send system notifications.

## Try the offline fixtures

Run these from `crates/miru-calendar`. The sample names, IDs and schedules are synthetic. Neither command contacts SIMKL.

```sh
cargo run -- fixtures/releases.json --zone America/Denver
cargo run -- fixtures/releases.json --zone America/Denver --audience followed --ics my-calendar.ics --alarm 30
cargo run -- fixtures/simkl-tv.json --simkl television --zone America/Denver
```

The first fixture has five reports but four releases. Two providers identify the same anime episode using an explicit numeric link. The second fixture shows two distinct broadcasts during the repeated 1:30 a.m. hour at the end of daylight saving time.

- Filter by inclusive local dates (`--from`, `--through`), category (`--kind`), provider (`--source`), title or episode (`--search`), `--confirmed`, or `--audience watching|watchlist|followed`.
- `--season 2027-winter` shows anime **releases** in January–March in the selected zone, not necessarily new series. Spring, summer and fall use the next calendar quarters. `--returning` selects explicitly numbered season 2+ premieres only.
- `--ics` requires a new filename in an existing directory. An empty result does not create a file. The output includes titles, IDs and schedules. `CLASS:PRIVATE` is a calendar-client hint, not encryption.
- `--alarm 30` emits a display alarm only when its trigger is still in the future and the release is followed, confirmed and precisely timed. Opt in to provider-reported times with `--alarm-reported`, or to titles outside personal lists with `--alarm-unfollowed`. Conflicts, dates without times and estimates never trigger alarms. Delivery after import depends on the calendar client.

## Local API

```rust
use miru_calendar::{Audience, Calendar, Filter, Snapshot};

let data = br#"{
  "reports":[{"source":"local","id":1,"kind":"movie",
              "title":"An Example","when":"2027-06-01","confidence":"confirmed"}],
  "follows":[{"source":"local","id":1,"kind":"movie","interest":"watchlist"}]
}"#;
let calendar = Calendar::new(Snapshot::from_json(data)?)?;
let filter = Filter { audience: Audience::Followed, ..Filter::default() };
let agenda = calendar.agenda("Asia/Tokyo", &filter)?;
assert_eq!(agenda.items()[0].day.to_string(), "2027-06-01");
assert!(agenda.items()[0].local.is_none());
# Ok::<(), miru_calendar::Error>(())
```

`Calendar::replace_feed` validates and replaces **one complete provider/category snapshot** without losing other sources or follows. Do not pass a partial page. On failure the previous snapshot stays intact. A caller can persist the normalized snapshot with Serde; the CLI never edits its input.

### Identity, timing and corrections

- A title is identified by category, provider and positive numeric media ID. `links` contains explicit title-level provider mappings. Never infer links from name, timing or number alone. Conflicting IDs in one connected component reject the replacement rather than merging the wrong shows.
- Each release also distinguishes episode, seasonal vs absolute numbering, edition and territory. Season zero means a special. A missing episode is a title-level release.
- The preferred schedule favors confirmed, then reported, then estimated records, with precise times preferred within each level. Equal-rank conflicting times are flagged and retained for review. All source reports remain available through `Release::reports`. The source filter includes only actual reports, not IDs mentioned in a link.
- `when` is either `YYYY-MM-DD` or a whole-second timestamp with explicit `Z` or `±HH:MM`. The original offset is retained; conversion uses bundled IANA zone rules. A date-only release always remains that date. The [RFC 5545](https://www.rfc-editor.org/rfc/rfc5545.html) export uses UTC instants or DATE, CRLF, escaped text and UTF-8-safe folding.
- Calendar UIDs use the canonical title key and release identity, not the mutable date, spelling or confidence. If an identity correction changes the canonical provider key, it may yield a new UID. These files are snapshots, not hosted subscription URLs.

### Provider boundary and verification

The [SIMKL v2 calendar-file format](https://api.simkl.org/api-reference/calendar) is supported offline for television, anime and movies. Join each airing to the metadata map by SIMKL ID. Use the event date, not the work's original release or DVD date. SIMKL report times are labeled **reported**, never automatically confirmed. Anime metadata does not turn a TV franchise ID into an anime season ID.

Validation used the three rolling-file examples from the local SIMKL OpenAPI reference (SHA-256 `b7b82783ebcfe1b9c113f8b5eb705b4627af451a0bb50346765a1b1061954caa`) and the synthetic fixtures here. No live feed, account synchronization, desktop-calendar UI, calendar-client import or native notification delivery is claimed. Other provider names represent normalized source IDs, not live adapters.
