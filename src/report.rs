//! Grouped reports and a table export of those rows.
//!
//! [`query`] reads one model the plugin may read: its own, or `dependency.model` when that
//! plugin is listed in `dependencies`. The kernel applies that model's filters, record rules
//! and hidden fields. [`export`] turns rows the plugin already holds into an Excel or PDF
//! table; it does not read the database again.
//!
//! Needs `report::query` and `report::export` in `plugin.toml`.

use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::transport::call;

/// Run a report. `payload` is the kernel's `report::query` object: `model`, `filter`,
/// `dimensions`, `measures`, and optionally `fill`, `order`, `limit` and `preview`.
///
/// The answer is `{ rows, total, shown, total_groups, preview_rows? }`. `total` is the
/// ungrouped measures, so a preview can shorten `rows` without changing the headline.
/// `preview: true` asks the kernel to keep only the organization's `ui.report.preview_rows`
/// groups (5, 10, 25 or 50; the default is 10).
pub fn query(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("report::query", &payload)?)
}

/// The models this plugin may report on, with the fields the caller may see: the plugin's own
/// and those of its dependencies. A plugin that lists `"*"` under `optional_dependencies` sees
/// every installed plugin's models that have record rules. The answer is
/// `{ sources: [{ name, plugin, model, fields: [{ name, label, type, target, scale, options }] }] }`.
///
/// `model` limits the answer to one source; `fields: false` lists names only.
pub fn sources(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("report::sources", &payload)?)
}

/// Render `rows` as an Excel (`xlsx`) or PDF table. At most 1000 rows and 32 columns.
/// The answer is `{ filename, content_type, data }` with `data` base64-encoded.
pub fn export(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("report::export", &payload)?)
}

fn data(reply: Value) -> Result<Value> {
    reply
        .get("data")
        .cloned()
        .ok_or_else(|| Error::Kernel("the kernel did not return a report".into()))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;
    use serde_json::json;

    #[test]
    fn query_and_export_send_their_commands() -> Result<()> {
        let kernel = MockKernel::new()
            .reply("report::query", |_| json!({ "ok": true, "data": { "rows": [], "total": { "n": 0 } } }))
            .reply("report::export", |_| json!({ "ok": true, "data": { "filename": "funnel.xlsx", "data": "" } }));
        let _installed = kernel.install();
        let report = query(&json!({
            "model": "crm_deal.deal",
            "measures": { "n": "count" },
            "preview": true
        }))?;
        assert!(report.get("rows").unwrap().is_array());
        let file = export(&json!({
            "format": "xlsx",
            "title": "Funnel",
            "columns": [{ "field": "n", "label": "Deals" }],
            "rows": []
        }))?;
        assert_eq!(file["filename"], "funnel.xlsx");
        assert_eq!(kernel.calls()[0].0, "report::query");
        assert_eq!(kernel.calls()[1].0, "report::export");
        Ok(())
    }
}
