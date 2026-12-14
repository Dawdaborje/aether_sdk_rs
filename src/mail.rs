//! Mail threads: the address replies to a message about a record should go to.
//!
//! Put [`thread`]'s `reply_to` in the `Reply-To` of the mail you send about a record
//! (`communication::send` takes `reply_to`); an answer then arrives in the record's chatter without any code in
//! the plugin. Mail to a plugin's own address (`[[mail_routes]]` in `plugin.toml`) calls the route's function
//! instead, with a clean message (`from`, `to`, `subject`, `text`, `html_sanitized`, `attachments`, ...).
//!
//! [`thread`] needs `mail::thread` in `capabilities`; [`routes`] and [`assign`] need `mail::manage`;
//! [`unmatched`] needs `mail::unmatched`.

use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::transport::call;

/// The record's mail token, made on first use. `payload` is `{ model, record, alias? }`; with `alias` (one of
/// the plugin's mail routes) and the organization's mail domain set, the answer also has `reply_to`.
pub fn thread(payload: &impl Serialize) -> Result<Value> {
    let reply = call("mail::thread", &serde_json::to_value(payload)?)?;
    reply.get("data").cloned().ok_or_else(|| Error::Kernel("the kernel did not return a mail token".into()))
}

/// The plugin's own mail aliases: `{ receiving, routes: [{ alias, function, model, address, last_received_at }] }`.
pub fn routes() -> Result<Value> {
    data("mail::routes", &Value::Object(Default::default()))
}

/// The mail that matched no route, newest first. `payload` is `{ limit? }`; answers `{ messages }`.
pub fn unmatched(payload: &impl Serialize) -> Result<Value> {
    data("mail::unmatched", &serde_json::to_value(payload)?)
}

/// Hand an unmatched message to one of the plugin's own aliases. `payload` is `{ key, alias }`, the key from
/// [`unmatched`].
pub fn assign(payload: &impl Serialize) -> Result<Value> {
    data("mail::assign", &serde_json::to_value(payload)?)
}

fn data(command: &str, payload: &Value) -> Result<Value> {
    let reply = call(command, payload)?;
    reply.get("data").cloned().ok_or_else(|| Error::Kernel(format!("`{command}` returned no data")))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;
    use serde_json::json;

    #[test]
    fn thread_sends_the_record_and_returns_the_token() -> Result<()> {
        let kernel = MockKernel::new().reply("mail::thread", |_| json!({ "ok": true, "data": { "token": "k3j9x0a2bq", "reply_to": "support+tk_k3j9x0a2bq@mail.acme.test" } }));
        let _installed = kernel.install();
        let out = thread(&json!({ "model": "ticket", "record": "ticket:1", "alias": "support" }))?;
        assert_eq!(out["token"], "k3j9x0a2bq");
        assert_eq!(kernel.calls()[0].1["alias"], "support");
        Ok(())
    }

    #[test]
    fn routes_unmatched_and_assign_call_their_commands() -> Result<()> {
        let kernel = MockKernel::new()
            .reply("mail::routes", |_| json!({ "ok": true, "data": { "receiving": true, "routes": [] } }))
            .reply("mail::unmatched", |_| json!({ "ok": true, "data": { "messages": [] } }))
            .reply("mail::assign", |_| json!({ "ok": true, "data": { "assigned": true } }));
        let _installed = kernel.install();
        assert_eq!(routes()?["receiving"], true);
        assert_eq!(unmatched(&json!({ "limit": 5 }))?["messages"], json!([]));
        assert_eq!(assign(&json!({ "key": "abc", "alias": "support" }))?["assigned"], true);
        assert_eq!(kernel.calls()[2].1["key"], "abc");
        Ok(())
    }
}
