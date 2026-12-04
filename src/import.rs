//! Records in from a spreadsheet: a CSV or XLSX file the plugin names is read and its rows are applied to a
//! model **as the person who asks**, so the model's checks and that person's record and field rules apply to
//! every row.
//!
//! An import is a job. [`start`] with `mode: "dry_run"` (the default) checks every row for real and takes
//! every write back; the report says what a real run would do. Look at it with [`status`] and [`result`],
//! fix the file or the mapping, then [`start`] with `mode: "run"`. A finished real import can be taken
//! back with [`undo`] (records it created are deleted, records it changed get their old values, unless
//! someone changed them since).
//!
//! Needs `import::run` in `capabilities`, and write access to the model.
//!
//! ```no_run
//! use aether_sdk::{import, json, Result};
//!
//! fn rehearse(upload: &str) -> Result<String> {
//!     let started = import::start(&json!({
//!         "model": "lead",
//!         "media_key": upload,                      // or "storage_key": a file in the plugin's own storage
//!         "mapping": { "key": ["email"] },          // rows with a known email update; the others create
//!         "on_done": "import_finished",             // one of this plugin's functions, told when it ends
//!     }))?;
//!     Ok(started["job"].as_str().unwrap_or_default().to_string())
//! }
//! ```

use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::transport::call;

fn data(reply: Value) -> Result<Value> {
    reply.get("data").cloned().ok_or_else(|| Error::Kernel("the kernel did not return an answer".into()))
}

/// Queue an import. `payload` is `{ model, media_key | storage_key, mode?, mapping?, sheet?, stop_on_error?, force?,
/// on_done?, ref? }`. `mode` is `dry_run` (the default) or `run`. `mapping` is optional: without it the columns
/// are matched to fields by their headers; with it, `{ columns: { "Header": "field" | null }, key: [..],
/// defaults: {..}, values: { field: { "text": value } }, link_by: { link_field: "field_to_find_by" },
/// notation: { decimal_comma, date_order: "dmy" | "mdy" | "ymd" } }`. `force` imports a file that was already imported.
///
/// Answers `{ job, status: "queued", mode }`. When it ends, the function named in `on_done` gets
/// `{ event: "import.done", job, status, mode, created, updated, unchanged, errors, error, errors_key, ref }`.
pub fn start(payload: &impl Serialize) -> Result<Value> {
    data(call("import::start", &serde_json::to_value(payload)?)?)
}

/// The job: `status` (`queued`, `running`, `done`, `failed`, `undoing`, `undone`), the counts (`created`,
/// `updated`, `unchanged`, `errors`, `processed` of `total_rows`), the mapping that was used, what the kernel
/// guessed, `errors_key` (a file in the plugin's storage with the rows that failed and a `_error` column) and `error`.
pub fn status(job: &str) -> Result<Value> {
    data(call("import::status", &serde_json::json!({ "job": job }))?)
}

/// What became of each row: `{ job, rows: [{ row, action, record_id, message, problems }], next_offset }`.
/// `action` is `create`, `update`, `unchanged` or `error`; `row` is the row's number in the file (the headers are row 1).
pub fn result(job: &str, offset: u32, limit: u32, only_errors: bool) -> Result<Value> {
    data(call("import::result", &serde_json::json!({ "job": job, "offset": offset, "limit": limit, "only_errors": only_errors }))?)
}

/// Take back a finished real import (only by the person who ran it).
pub fn undo(job: &str) -> Result<Value> {
    data(call("import::undo", &serde_json::json!({ "job": job }))?)
}

/// A CSV header row for the model, and a description of its fields: `{ csv, fields: [{ name, label, type, required, choices }] }`.
pub fn templates(model: &str) -> Result<Value> {
    data(call("import::templates", &serde_json::json!({ "model": model }))?)
}

/// The mapping the kernel would propose for these headers: `{ mapping, matched, unmatched_headers, missing_required }`.
pub fn guess(model: &str, headers: &[&str]) -> Result<Value> {
    data(call("import::guess", &serde_json::json!({ "model": model, "headers": headers }))?)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;
    use serde_json::json;

    #[test]
    fn each_call_sends_its_command() -> Result<()> {
        let kernel = MockKernel::new()
            .reply("import::start", |p| json!({ "ok": true, "data": { "job": "j1", "mode": p["mode"] } }))
            .reply("import::status", |_| json!({ "ok": true, "data": { "status": "done" } }))
            .reply("import::result", |_| json!({ "ok": true, "data": { "rows": [] } }))
            .reply("import::undo", |_| json!({ "ok": true, "data": { "status": "undoing" } }))
            .reply("import::templates", |_| json!({ "ok": true, "data": { "csv": "a,b\n" } }))
            .reply("import::guess", |p| json!({ "ok": true, "data": { "n": p["headers"].as_array().map(Vec::len) } }));
        let _installed = kernel.install();
        assert_eq!(start(&json!({ "model": "lead", "storage_key": "x.csv", "mode": "run" }))?["job"], "j1");
        assert_eq!(status("j1")?["status"], "done");
        assert!(result("j1", 0, 50, true)?["rows"].is_array());
        assert_eq!(undo("j1")?["status"], "undoing");
        assert_eq!(templates("lead")?["csv"], "a,b\n");
        assert_eq!(guess("lead", &["Name", "Email"])?["n"], 2);
        let sent: Vec<String> = kernel.calls().into_iter().map(|c| c.0).collect();
        assert_eq!(sent, ["import::start", "import::status", "import::result", "import::undo", "import::templates", "import::guess"]);
        assert_eq!(kernel.calls()[2].1["only_errors"], true);
        Ok(())
    }
}
