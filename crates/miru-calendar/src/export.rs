use crate::{Agenda, Confidence, Error, Release, Result, TimeZone, Timestamp};
use std::{io::Write, num::NonZeroU16, path::Path, time::Duration};
use tempfile::NamedTempFile;

/// No reminder is emitted unless the caller explicitly supplies a policy.
#[derive(Copy, Clone, Debug)]
pub struct ReminderPolicy {
    pub minutes_before: NonZeroU16,
    /// By default, only watchlist/currently-watching titles qualify.
    pub include_unfollowed: bool,
    /// A provider-reported time is not the same as explicit confirmation.
    pub include_reported: bool,
}

#[derive(Debug)]
pub struct Reminder<'a> {
    pub release: &'a Release,
    pub at: Timestamp,
}

impl ReminderPolicy {
    pub fn new(minutes_before: u16) -> Result<Self> {
        Ok(Self {
            minutes_before: NonZeroU16::new(minutes_before)
                .ok_or(Error::Invalid("reminder lead time"))?,
            include_unfollowed: false,
            include_reported: false,
        })
    }

    fn trigger(&self, release: &Release, after: Timestamp) -> Option<Timestamp> {
        let r = release.preferred();
        if release.conflict()
            || (!self.include_unfollowed && release.interests().is_empty())
            || r.confidence == Confidence::Estimated
            || (r.confidence == Confidence::Reported && !self.include_reported)
        {
            return None;
        }
        let lead = Duration::from_secs(u64::from(self.minutes_before.get()) * 60);
        let at = r.when.instant()?.checked_sub(lead).ok()?;
        (at > after).then_some(at)
    }
}

impl<'a> Agenda<'a> {
    /// A pure plan. No notification service, thread or timer is started.
    pub fn reminders(&self, after: Timestamp, policy: ReminderPolicy) -> Vec<Reminder<'a>> {
        self.items
            .iter()
            .filter_map(|item| {
                let at = policy.trigger(item.release, after)?;
                Some(Reminder {
                    release: item.release,
                    at,
                })
            })
            .collect()
    }

    /// RFC 5545. An event with just a DATE start occupies one calendar day.
    /// Timed starts and DTSTAMP are UTC; no floating wall times or made-up durations.
    pub fn icalendar(
        &self,
        generated: Timestamp,
        alarms: Option<ReminderPolicy>,
    ) -> Result<String> {
        if self.items.is_empty() {
            return Err(Error::Invalid("no releases to export"));
        }
        if generated.to_zoned(TimeZone::UTC).year() < 1 {
            return Err(Error::Invalid("calendar generation timestamp"));
        }
        let mut text = String::new();
        let stamp = generated.strftime("%Y%m%dT%H%M%SZ").to_string();
        let mut line = |s: &str| fold(&mut text, s);
        line("BEGIN:VCALENDAR");
        line("VERSION:2.0");
        line("PRODID:-//MiruSync//MiruCalendar 1.0//EN");
        line("CALSCALE:GREGORIAN");
        for item in &self.items {
            let release = item.release;
            let report = release.preferred();
            let timing = match (release.conflict(), report.confidence) {
                (true, _) => "Conflicting schedules",
                (_, Confidence::Confirmed) => "Confirmed",
                (_, Confidence::Reported) => "Reported",
                (_, Confidence::Estimated) => "Estimated",
            };
            let title = report.label();
            let confirmed = !release.conflict() && report.confidence == Confidence::Confirmed;
            let summary = if confirmed {
                title
            } else {
                format!("[{timing}] {title}")
            };
            let mut description = format!("{timing} · {:?}", report.kind);
            for r in release.reports() {
                description.push_str(&format!(
                    "\n{} #{}: {} ({:?})",
                    r.source.name(),
                    r.id,
                    r.when.reported(),
                    r.confidence
                ));
            }
            line("BEGIN:VEVENT");
            line(&format!("UID:{}", release.uid()));
            line(&format!("DTSTAMP:{stamp}"));
            if let Some(ts) = report.when.instant() {
                line(&format!("DTSTART:{}", ts.strftime("%Y%m%dT%H%M%SZ")));
            } else {
                line(&format!(
                    "DTSTART;VALUE=DATE:{}",
                    item.day.strftime("%Y%m%d")
                ));
            }
            line(&format!("SUMMARY:{}", escape(&summary)));
            line(&format!("DESCRIPTION:{}", escape(&description)));
            line(if confirmed {
                "STATUS:CONFIRMED"
            } else {
                "STATUS:TENTATIVE"
            });
            line("CLASS:PRIVATE");
            line("TRANSP:TRANSPARENT");
            if let Some(policy) = alarms
                && policy.trigger(release, generated).is_some()
            {
                line("BEGIN:VALARM");
                line("ACTION:DISPLAY");
                line(&format!("DESCRIPTION:{}", escape(&summary)));
                line(&format!("TRIGGER:-PT{}M", policy.minutes_before));
                line("END:VALARM");
            }
            line("END:VEVENT");
        }
        line("END:VCALENDAR");
        Ok(text)
    }

    /// A private sibling file prevents exposing incomplete exports or replacing
    /// any user file, even when another writer creates the target concurrently.
    pub fn export_new(
        &self,
        path: impl AsRef<Path>,
        generated: Timestamp,
        alarms: Option<ReminderPolicy>,
    ) -> Result<()> {
        let path = path.as_ref();
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut stage = NamedTempFile::new_in(dir)?;
        let output = self.icalendar(generated, alarms)?;
        stage.write_all(output.as_bytes())?;
        stage.as_file().sync_all()?;
        stage.persist_noclobber(path).map_err(|err| err.error)?;
        Ok(())
    }
}

fn escape(s: &str) -> String {
    s.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace(',', "\\,")
        .replace(';', "\\;")
}

// RFC 5545 §3.1: fold on octets without breaking UTF-8; continuation whitespace
// is part of the 75-octet budget of the next physical line.
fn fold(out: &mut String, s: &str) {
    let mut used = 0;
    for c in s.chars() {
        if used + c.len_utf8() > 75 {
            out.push_str("\r\n ");
            used = 1;
        }
        out.push(c);
        used += c.len_utf8();
    }
    out.push_str("\r\n");
}
