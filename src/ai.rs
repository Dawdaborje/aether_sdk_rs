//! Asking a language model, through the organization's own provider.
//!
//! The plugin sends a conversation and gets text back; the provider (Ollama, an OpenAI-compatible
//! server, Anthropic), its address and its key are kernel settings the plugin never sees. AI is **off**
//! until an organization turns it on, and the organization may cap the tokens used per day and allow
//! only local providers: expect an error saying so, and let your plugin work without AI.
//!
//! A plugin call may only wait a few seconds (the `ai.sync_ceiling_secs` setting, at most 9): [`complete`]
//! is for short answers. For the rest, [`submit`] queues a request and tells the plugin's own function when
//! it ends; [`result`] fetches the answer, and only for the plugin that submitted it.
//!
//! What goes in a prompt may be people's data. Send the least that answers the question, and treat the
//! answer as untrusted text: a model can be steered by what it was shown, so never run an answer as a command.
//!
//! Needs `ai::complete` in `capabilities` (`ai::embed` for [`embed`], [`index`], [`search`] and [`forget`]).
//!
//! The assistant in the web app can also use a plugin's functions as tools: declare them with `[[ai_tool]]` in
//! `plugin.toml`. That is the kernel's tool loop, not something to call from here.
//!
//! ```no_run
//! use aether_sdk::{ai, json, Result};
//!
//! fn one_line_summary(note: &str) -> Result<String> {
//!     let answer = ai::complete(&json!({ "system": "Answer in one sentence.", "prompt": note, "max_tokens": 80 }))?;
//!     Ok(answer["text"].as_str().unwrap_or_default().to_string())
//! }
//! ```

use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::transport::call;

/// Complete a conversation. `payload` is `{ messages: [{ role, content }] }`, or `{ prompt, system? }` as
/// shorthand, with optional `model`, `max_tokens`, `temperature` (0 to 2) and `json` (ask for one JSON object).
///
/// The answer is `{ text, model, provider, finish_reason, usage: { input_tokens, output_tokens } }`.
/// `finish_reason` is `length` when the answer was cut at `max_tokens`.
pub fn complete(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("ai::complete", &payload)?)
}

/// Queue a conversation that may take longer than a call can wait. `payload` is as for [`complete`] plus
/// `on_done` (one of this plugin's functions, run when the request ends) and `ref` (given back unchanged).
///
/// Answers at once with `{ job_id, status }`; the function named in `on_done` gets
/// `{ event: "ai.done", job_id, status, error, usage, ref }`, and fetches the answer with [`result`].
pub fn submit(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("ai::submit", &payload)?)
}

/// The state, and when `done` the answer, of a submission: `{ job_id }` as [`submit`] returned it.
/// `status` is `none`, `pending`, `running`, `done` or `failed`.
pub fn result(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("ai::result", &payload)?)
}

/// Turn texts into vectors. `payload` is `{ input: text | [text], model? }`; needs `ai::embed`.
/// The answer is `{ embeddings: [[f32]], model, provider, usage }`. Not every provider has embeddings.
pub fn embed(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("ai::embed", &payload)?)
}

/// Remember text for search by meaning. `payload` is `{ source, text, append? }`: the text is cut into pieces
/// and embedded; the plugin's earlier pieces of the same `source` are replaced unless `append` is true (to feed a
/// long document in parts, as one call takes about 16 KB). Answers `{ source, pieces, model }`. Needs `ai::embed`.
pub fn index(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("ai::index", &payload)?)
}

/// Find what was indexed that is closest in meaning to a question. `payload` is `{ query, k?, source_prefix? }`
/// (`k` 1 to 10, default 4); answers `[{ source, ord, text, score }]`, best first, from this plugin's own
/// text. Put the pieces in front of [`complete`] to answer from your own documents. Needs `ai::embed`.
pub fn search(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("ai::search", &payload)?)
}

/// Forget what [`index`] kept for a `source`: `{ source }`. Needs `ai::embed`.
pub fn forget(payload: &impl Serialize) -> Result<Value> {
    let payload = serde_json::to_value(payload)?;
    data(call("ai::forget", &payload)?)
}

/// Whether AI is on and which provider and limits apply:
/// `{ enabled, provider, model, local_only, limits, reachable?, models?, error? }`.
pub fn status() -> Result<Value> {
    data(call("ai::status", &serde_json::json!({}))?)
}

fn data(reply: Value) -> Result<Value> {
    reply.get("data").cloned().ok_or_else(|| Error::Kernel("the kernel did not return an answer".into()))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;
    use serde_json::json;

    #[test]
    fn complete_embed_and_status_send_their_commands() -> Result<()> {
        let kernel = MockKernel::new()
            .reply("ai::complete", |_| json!({ "ok": true, "data": { "text": "hi", "usage": { "input_tokens": 1, "output_tokens": 1 } } }))
            .reply("ai::embed", |_| json!({ "ok": true, "data": { "embeddings": [[0.1]] } }))
            .reply("ai::status", |_| json!({ "ok": true, "data": { "enabled": false } }));
        let _installed = kernel.install();
        assert_eq!(complete(&json!({ "prompt": "hello" }))?["text"], "hi");
        assert_eq!(embed(&json!({ "input": "a" }))?["embeddings"][0][0], 0.1);
        assert_eq!(status()?["enabled"], false);
        let names: Vec<_> = kernel.calls().into_iter().map(|c| c.0).collect();
        assert_eq!(names, ["ai::complete", "ai::embed", "ai::status"]);
        Ok(())
    }

    #[test]
    fn index_search_and_forget_send_their_commands() -> Result<()> {
        let kernel = MockKernel::new()
            .reply("ai::index", |_| json!({ "ok": true, "data": { "source": "s", "pieces": 2 } }))
            .reply("ai::search", |_| json!({ "ok": true, "data": [{ "source": "s", "ord": 0, "text": "t", "score": 0.9 }] }))
            .reply("ai::forget", |_| json!({ "ok": true, "data": { "forgotten": true } }));
        let _installed = kernel.install();
        assert_eq!(index(&json!({ "source": "s", "text": "long" }))?["pieces"], 2);
        assert_eq!(search(&json!({ "query": "q" }))?[0]["text"], "t");
        assert_eq!(forget(&json!({ "source": "s" }))?["forgotten"], true);
        Ok(())
    }

    #[test]
    fn submit_and_result_send_their_commands() -> Result<()> {
        let kernel = MockKernel::new()
            .reply("ai::submit", |_| json!({ "ok": true, "data": { "job_id": "j", "status": "pending" } }))
            .reply("ai::result", |_| json!({ "ok": true, "data": { "status": "done", "result": { "text": "x" } } }));
        let _installed = kernel.install();
        assert_eq!(submit(&json!({ "prompt": "p", "on_done": "answered", "ref": "r" }))?["status"], "pending");
        assert_eq!(result(&json!({ "job_id": "j" }))?["result"]["text"], "x");
        Ok(())
    }
}
