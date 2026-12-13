# Why a seek isn't a watch

The default target is **50% of the distinct media you played**. A bookmark records where to resume. Those two numbers can be very different.

## A 24-minute episode

| Action | Position | Unique time |
| --- | --- | --- |
| Play the first 8 minutes | 08:00 | 8 min |
| Replay minutes 4 through 8 | 08:00 | 8 min |
| Jump from minute 8 to minute 20 | 20:00 | 8 min |
| Play the final 4 minutes | 24:00 | 12 min |

Only the last step reaches 50%. The intervals **0–8** and **20–24** count. The replay overlaps the first interval, so it adds nothing. Jumping to 20:00 skips twelve minutes; it doesn't earn them.

## Three independent questions

- **Playing now?** A player is actively reporting playback. Pause or stop changes that.
- **Watching this title?** An identified movie or episode started. The 50% rule isn't a delay before watching starts.
- **Watched this episode?** Distinct played intervals reached the configured percentage, or you marked it manually. You can keep playing after this point. It does not mean the whole series is complete.

A player must provide enough evidence to distinguish a real span from a seek. Missing duration, buffering, a paused timestamp and repeated samples aren't grounds to infer completion. A bookmark alone isn't evidence of a new span.

## Change the threshold

For the disposable Windows library in [Getting started](Getting-Started.md), try 75%:

```powershell
cargo run --locked -p miru-tool -- threshold "$db" 75
```

For that same 24-minute episode, the target would be **18 distinct minutes**. The global setting accepts whole percentages from 1 to 100. If configured in the core, a source-specific setting takes precedence over a category setting, which takes precedence over the global value. A new observation, not editing the setting, triggers evaluation. Use 50 to restore the default. Don't assume that changing this value rewrites an earlier decision or changes a provider's own threshold.

## Local versus remote

In the example above, the bookmark reaches **100%** and the local credit reaches **50%**. Neither tells you what SIMKL recorded. Local **Watching** is not a remote scrobble. Local **Watched** is not a provider receipt. [Compare the two actions](SIMKL.md#watching-versus-history) and [check the exact episode](SIMKL.md#check-the-exact-episode).

## What to verify

A real player test should cover repeated intervals, a large forward seek, a pause, a restart, a switch to another episode and two players. A fixture replay checks the local rule; it can't verify how a specific player reports progress.

[Player evidence](Support-Matrix.md#players) · [Local status versus SIMKL](SIMKL.md)
