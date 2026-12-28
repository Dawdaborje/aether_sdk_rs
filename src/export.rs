//! Records out to a file: the records of a model the caller may see, written to an xlsx, CSV, gzipped CSV or
//! JSON file in the plugin's own storage, under the same record and field rules as a read.
//!
//! Values are written as stored (ISO dates, decimals as plain text) and the headers are field names, so the
//! file can be imported again with [`crate::import`]. At most `export.max_rows` records (10 000 000); narrow
//! the filter for more. Above `export.sync_max_rows` (100 000) an export started by a signed-in person runs
//! in the background as a job; follow it with [`status`].
//!
//! Needs `export::run` in `capabilities`.

use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::transport::call;

/// Write matching records to a file. `payload` is `{ model, filter?, fields?, format?, include_id?, notation?,
/// locale?, preview?, on_done?, ref? }`. `notation` (`{ decimal_comma, date_order: "dmy" | "mdy" | "ymd" }`) or
/// `locale` (`"fr"`, `"en-US"`, ...), not both, writes the numbers and dates of csv and csv.gz as people there do,
/// with `;` between values where the comma is the decimal mark; such a file imports back with the same `notation`.
/// Without them values are written as stored. `format` is `csv` (the default, with a byte order mark so spreadsheet programs read it as
/// UTF-8), `xlsx`, `csv.gz`, `json`, `pdf` (with `template` and `title`) or `auto` (picked by the `export.xlsx_max_rows` and `export.csv_max_rows`
/// tiers). A format that cannot hold that many rows is switched to the next one, and `switched_from` names the
/// format asked for.
///
/// Answers `{ storage_key, rows, bytes, format, switched_from, job, download }` when the file is written now;
/// read it with `storage::read(storage_key)`. A background export answers `{ job, status: "queued", count,
/// format, switched_from }` and calls `on_done` (with `ref`) when it ends. With `preview: true` nothing is
/// written: `{ preview, count, format, switched_from, rows, totals }` (the first 50 rows, and the numeric totals
/// over every matching record).
pub fn run(payload: &impl Serialize) -> Result<Value> {
    let reply = call("export::run", &serde_json::to_value(payload)?)?;
    reply.get("data").cloned().ok_or_else(|| Error::Kernel("the kernel did not return an export".into()))
}

/// An export job: `{ job, status, format, rows, bytes, storage_key, download, error }`. `status` is `queued`,
/// `running`, `done` or `failed`. Another person's job, an unknown one and an expired one (24 hours after the
/// file was written) all fail with "no such export".
pub fn status(job: &str) -> Result<Value> {
    let reply = call("export::status", &serde_json::json!({ "job": job }))?;
    reply.get("data").cloned().ok_or_else(|| Error::Kernel("the kernel did not return an export".into()))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;
    use serde_json::json;

    #[test]
    fn run_sends_the_request_and_returns_the_file() -> Result<()> {
        let kernel = MockKernel::new().reply("export::run", |_| json!({ "ok": true, "data": { "storage_key": "exports/lead-1.csv", "rows": 3 } }));
        let _installed = kernel.install();
        let out = run(&json!({ "model": "lead", "filter": { "status": "won" } }))?;
        assert_eq!(out["storage_key"], "exports/lead-1.csv");
        assert_eq!(kernel.calls()[0].1["filter"]["status"], "won");
        Ok(())
    }
    #[test]
    fn run_passes_the_locale_on() -> Result<()> {
        let kernel = MockKernel::new().reply("export::run", |_| json!({ "ok": true, "data": { "rows": 0 } }));
        let _installed = kernel.install();
        run(&json!({ "model": "lead", "locale": "fr" }))?;
        assert_eq!(kernel.calls()[0].1["locale"], "fr");
        Ok(())
    }
    #[test]
    fn status_asks_for_the_job() -> Result<()> {
        let kernel = MockKernel::new().reply("export::status", |_| json!({ "ok": true, "data": { "job": "01J9", "status": "running" } }));
        let _installed = kernel.install();
        let out = status("01J9")?;
        assert_eq!(out["status"], "running");
        assert_eq!(kernel.calls()[0].0, "export::status");
        assert_eq!(kernel.calls()[0].1, json!({ "job": "01J9" }));
        Ok(())
    }
}
