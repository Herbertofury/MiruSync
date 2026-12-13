//! Run with: cargo run --release -p miru-core --example core_baseline -- 10000
//! Local synthetic measurements, not a desktop, OS-detection or network benchmark.
use miru_core::{Library, Observation, Playback};
use std::{env, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let count = env::args()
        .nth(1)
        .map(|n| n.parse::<usize>())
        .transpose()?
        .unwrap_or(10_000);
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("bench.sqlite");
    let t = Instant::now();
    let library = Library::open(&path)?;
    let open = t.elapsed();
    let mut sample = Observation {
        source: "example".into(),
        session: "bench".into(),
        title: "Sample Show S02E07.mkv".into(),
        duration_ms: 1_440_000,
        state: Playback::Playing,
        ..Observation::default()
    };
    let t = Instant::now();
    let initial = library.observe(&sample)?.unwrap();
    let start = t.elapsed();
    assert!(initial.playing && initial.watching && !initial.watched);
    let mut times = Vec::new();
    for n in 1..=288 {
        sample.position_ms = n * 5000;
        sample.at_ms = sample.position_ms as i64;
        let t = Instant::now();
        let entry = library.observe(&sample)?.unwrap();
        times.push(t.elapsed());
        assert_eq!(entry.watched, n >= 144);
        assert_eq!(entry.viewed_ms, sample.position_ms);
    }
    times.sort_unstable();
    assert_eq!(library.events(0)?.len(), 2);
    let titles = (0..count)
        .map(|n| format!("Fixture #{n} (2025)"))
        .collect::<Vec<_>>();
    let names = titles.iter().map(String::as_str).collect::<Vec<_>>();
    let t = Instant::now();
    let added = library.add_many(&names)?;
    let import = t.elapsed();
    assert_eq!(added.len(), count);
    drop(library);
    let t = Instant::now();
    let reader = Library::open(&path)?;
    let reopen = t.elapsed();
    let t = Instant::now();
    let loaded = reader.list()?;
    let list = t.elapsed();
    assert_eq!(loaded.len(), count + 1);
    let size = path.metadata()?.len();
    println!(
        "target={}/{} debug_assertions={} bundle_bytes={size}",
        env::consts::OS,
        env::consts::ARCH,
        cfg!(debug_assertions)
    );
    println!(
        "fresh_open={open:?} first_play={start:?} samples={} p50={:?} p95={:?} max={:?}",
        times.len(),
        times[times.len() / 2],
        times[times.len() * 95 / 100],
        times.last().unwrap()
    );
    println!(
        "add={count} import={import:?} reopen={reopen:?} full_list={} list={list:?}",
        loaded.len()
    );
    Ok(())
}
