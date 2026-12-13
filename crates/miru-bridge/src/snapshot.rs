//! Review a supplied fixture without opening the user's database or a session.
use miru_bridge::import::{Key, Preview, Read as PlannedRead};
use miru_core::Library;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::Read,
    path::Path,
};

const LIMIT: u64 = 8 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    schema: u32,
    account: i64,
    batches: Vec<Batch>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    activities: Value,
    responses: Vec<Response>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Response {
    account: i64,
    read: ReadSpec,
    status: u16,
    body: Value,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum ReadSpec {
    Baseline { catalog: String },
    Delta { date_from: String },
    AuditIds { catalog: String },
}

impl ReadSpec {
    fn matches(&self, expected: &PlannedRead) -> bool {
        match (self, expected) {
            (Self::Baseline { catalog }, PlannedRead::Baseline(c))
            | (Self::AuditIds { catalog }, PlannedRead::AuditIds(c)) => catalog == c.name(),
            (
                Self::Delta { date_from },
                PlannedRead::Delta {
                    date_from: expected,
                },
            ) => date_from == expected,
            _ => false,
        }
    }
}

fn report_key(key: &Key) -> Value {
    json!({"catalog":key.catalog.name(),"simkl_id":key.simkl_id})
}

pub fn report(path: &Path) -> crate::Result<Vec<u8>> {
    let metadata = fs::symlink_metadata(path).map_err(|_| "Cannot read snapshot fixture.")?;
    if !metadata.is_file() {
        return Err("Expected a regular snapshot fixture file, not a link or directory.".into());
    }
    if metadata.len() > LIMIT {
        return Err("Snapshot fixture exceeds 8 MiB.".into());
    }
    let file = File::open(path).map_err(|_| "Cannot open snapshot fixture.")?;
    if !file.metadata()?.is_file() {
        return Err("Expected a regular snapshot fixture file.".into());
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err("Snapshot fixture exceeds 8 MiB.".into());
    }
    // Omit parser diagnostics here: they can contain caller-supplied data.
    let fixture: Fixture =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid snapshot fixture JSON or schema.")?;
    if fixture.schema != 1 || fixture.batches.is_empty() {
        return Err("Expected snapshot schema 1 and at least one batch.".into());
    }
    let library = Library::memory()?;
    let mut preview = Preview::new(&library, fixture.account)?;
    for item in fixture.batches {
        let mut batch = preview.begin(&library, fixture.account, &item.activities)?;
        for response in item.responses {
            let ticket = batch
                .next_read()
                .ok_or("Unexpected extra snapshot response.")?;
            if !response.read.matches(ticket.read()) {
                return Err("Snapshot response does not match the expected operation.".into());
            }
            batch = batch.accept(response.account, &ticket, response.status, &response.body)?;
        }
        batch.finish()?;
    }

    let items: Vec<_> = preview
        .items()
        .iter()
        .map(|(key, item)| {
            json!({
                "catalog":key.catalog.name(),"simkl_id":key.simkl_id,
                "title":item.title,"status":item.status,"year":item.year,
                "reported_episodes":item.reported_episodes
            })
        })
        .collect();
    let report = json!({
        "schema":1,
        "mode":"offline_review",
        "cursor":preview.cursor(),
        "items":items,
        "possible_removals":preview.possible_removals().iter().map(report_key).collect::<Vec<_>>(),
        "missing_details":preview.missing_details().iter().map(report_key).collect::<Vec<_>>()
    });
    // Nothing is emitted until all batches have been validated.
    let mut output = serde_json::to_vec_pretty(&report)?;
    output.push(b'\n');
    Ok(output)
}
