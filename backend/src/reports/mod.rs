//! Report generation: the summary report of one person's own numbers.

use auth::Actor;
use shared::modules::dashboard::{metric, Overview, SadaqahSummary};
use shared::query::MetricsRequest;

use crate::core::{App, ServiceResult};
use crate::exports::escape_cell;
use crate::modules::{PRAYERS, SADAQAH};
use crate::services::metrics;

fn line(label: &str, value: String) -> String {
    format!("{},{}\n", escape_cell(label), escape_cell(&value))
}

/// A small CSV: overall prayer completion and the sadaqah plan.
pub async fn summary_csv(app: &App, actor: &Actor) -> ServiceResult<String> {
    let prayers = metrics::compute(app, actor, PRAYERS, &MetricsRequest { metrics: vec![metric::OVERVIEW.into()], filter: None }).await?;
    let sadaqah = metrics::compute(app, actor, SADAQAH, &MetricsRequest { metrics: vec![metric::SADAQAH_SUMMARY.into()], filter: None }).await?;
    let mut out = String::from("Measure,Value\n");
    if let Some(o) = prayers.get::<Overview>(metric::OVERVIEW) {
        out += &line("Tracked days", o.tracked_days.to_string());
        out += &line("Prayers logged", o.total_logged.to_string());
        out += &line("Prayers remaining", o.total_remaining.to_string());
        out += &line("Logged percent", format!("{:.1}", o.logged_percent));
        for s in &o.per_prayer {
            out += &line(&format!("{} completed", s.prayer.name()), s.completed.to_string());
        }
    }
    if let Some(s) = sadaqah.get::<SadaqahSummary>(metric::SADAQAH_SUMMARY) {
        out += &line("Sadaqah months", s.months.to_string());
        out += &line("Planned sadaqah so far", s.planned_so_far.to_string());
        out += &line("Estimated annual sadaqah", s.annual_sadaqah.to_string());
    }
    Ok(out)
}
