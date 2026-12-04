//! Reading text out of a stored file: a PDF, an Office document or an image, with OCR for scans.
//!
//! The plugin names a file in the organization's media (the `key` an uploaded `file` or `image` field
//! holds). The kernel reads it from whatever storage the organization uses and runs the configured
//! engine in a separate process; the plugin never holds the engine's settings. Every limit is a kernel
//! setting (`ocr.*`, with an organization override): whether parsing is on, the largest file, the most
//! pages, the most text kept, how long a call may wait and how many parses run at once.
//!
//! A plugin call may only wait a few seconds (the `ocr.sync_ceiling_secs` setting, at most 9): [`parse`] is for
//! files that are quick or already parsed. For the rest, [`submit`] queues a job and tells the plugin's own
//! function when it ends; [`result`] fetches the text. A file parsed once is not parsed again.
//!
//! Needs `ocr::parse` in `capabilities`.
//!
//! ```no_run
//! use aether_sdk::{json, ocr, Result};
//!
//! fn resume_text(media_key: &str) -> Result<String> {
//!     let parsed = ocr::parse(&json!({ "media_key": media_key, "language": "eng" }))?;
//!     Ok(parsed["text"].as_str().unwrap_or_default().to_string())
//! }
//! ```

use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::transport::call;

/// Parse a stored file. `payload` is `{ media_key, name?, language?, pages?, ocr? }`, with `storage_key` (a file in
/// this plugin's own storage, such as a receipt) in place of `media_key`.
///
/// The answer is `{ text, pages: [{ page, width, height, text, blocks: [{ kind, text, bbox? }], confidence? }],
/// total_pages, language, engine, ocr_used, truncated, warnings }`. Boxes are `[x1, y1, x2, y2]` in points
/// from the page's top-left corner.
pub fn parse(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("ocr::parse", &payload)?)
}

/// Queue a parse that may take longer than a call can wait. `payload` is as for [`parse`] plus
/// `on_done` (one of this plugin's functions, run when the parse ends) and `ref` (given back unchanged).
///
/// Answers at once with `{ status, cache_key, cached }`; the function named in `on_done` gets
/// `{ event: "ocr.done", cache_key, media_key, status, error, pages, ocr_used, ref }`, and fetches the text
/// with [`result`]. A file already parsed answers `done` and calls `on_done` straight away.
pub fn submit(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("ocr::submit", &payload)?)
}

/// The state, and when `done` the result, of a parse: `{ cache_key }` as `submit` returned it, or the
/// `media_key` and the options. `status` is `none`, `pending`, `running`, `done` or `failed`.
pub fn result(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("ocr::result", &payload)?)
}

/// Whether the engine is there and which limits apply: `{ found, version, identity_ok, enabled, limits }`.
pub fn status() -> Result<Value> {
    data(call("ocr::status", &serde_json::json!({}))?)
}

fn data(reply: Value) -> Result<Value> {
    reply.get("data").cloned().ok_or_else(|| Error::Kernel("the kernel did not return a parse".into()))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;
    use serde_json::json;

    #[test]
    fn parse_and_status_send_their_commands() -> Result<()> {
        let kernel = MockKernel::new()
            .reply("ocr::parse", |_| json!({ "ok": true, "data": { "text": "hello", "pages": [] } }))
            .reply("ocr::status", |_| json!({ "ok": true, "data": { "found": true, "enabled": true } }));
        let _installed = kernel.install();
        let parsed = parse(&json!({ "media_key": "media/2026/10/a.pdf" }))?;
        assert_eq!(parsed["text"], "hello");
        assert_eq!(status()?["found"], true);
        assert_eq!(kernel.calls()[0].0, "ocr::parse");
        assert_eq!(kernel.calls()[1].0, "ocr::status");
        Ok(())
    }

    #[test]
    fn submit_and_result_send_their_commands() -> Result<()> {
        let kernel = MockKernel::new()
            .reply("ocr::submit", |_| json!({ "ok": true, "data": { "status": "pending", "cache_key": "k" } }))
            .reply("ocr::result", |_| json!({ "ok": true, "data": { "status": "done", "result": { "text": "x" } } }));
        let _installed = kernel.install();
        let queued = submit(&json!({ "media_key": "media/2026/10/a.pdf", "on_done": "resume_read", "ref": "app-1" }))?;
        assert_eq!(queued["status"], "pending");
        assert_eq!(result(&json!({ "cache_key": "k" }))?["result"]["text"], "x");
        assert_eq!(kernel.calls()[0].0, "ocr::submit");
        assert_eq!(kernel.calls()[1].0, "ocr::result");
        Ok(())
    }
}
