//! PDF documents from the plugin's own templates.
//!
//! A template is a Typst file (`.typ`) in the plugin's `documents/` folder; it reads what it is given as
//! `sys.inputs.data`. [`render`] prints data the plugin already has. For a long table of records use
//! [`crate::export::run`] with `format: "pdf"`, which reads the rows itself.
//!
//! Needs `document::render` in `capabilities` (and `media::read` when `files` are given).

use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::transport::call;

/// Render `{ template, data, files?, filename? }`. `files` names pictures for the template: the name it
/// loads them by, and their media key. The answer is `{ filename, content_type, data }` with `data`
/// base64-encoded: return it from a button's function and the browser downloads it.
pub fn render(payload: &impl Serialize) -> Result<Value> {
    let reply = call("document::render", &serde_json::to_value(payload)?)?;
    reply.get("data").cloned().ok_or_else(|| Error::Kernel("the kernel did not return a document".into()))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;
    use serde_json::json;

    #[test]
    fn render_sends_the_request_and_returns_the_file() -> Result<()> {
        let kernel = MockKernel::new().reply("document::render", |_| json!({ "ok": true, "data": { "filename": "INV-1.pdf", "data": "" } }));
        let _installed = kernel.install();
        let file = render(&json!({ "template": "invoice.typ", "data": { "number": "INV-1" } }))?;
        assert_eq!(file["filename"], "INV-1.pdf");
        assert_eq!(kernel.calls()[0].1["data"]["number"], "INV-1");
        Ok(())
    }
}
