//! The past of a record: who changed it, when, and what it looked like then.
//!
//! Only for models that keep a history (`"history": { "enabled": true }` in the model). What a caller
//! sees follows the model's rules **as they are today**: a record the caller may not read now is not
//! shown for the past either, and neither is a field they cannot read now. To read a record as it
//! was, use [`crate::db::get_as_of`].
//!
//! Needs `history::read` in `capabilities` (`history::restore` for [`restore`] and [`undo`], `history::redact` for [`redact`]).
//!
//! ```no_run
//! use aether_sdk::{history, Result};
//!
//! fn who_changed(model: &str, id: &str) -> Result<Vec<String>> {
//!     let versions = history::list(model, id, None)?;
//!     Ok(versions.iter().filter_map(|v| v["actor"].as_str().map(str::to_string)).collect())
//! }
//! ```

use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::transport::call;

/// The versions of a record, newest first: `[{ seq, op, at, actor, plugin, request_id, fields }]`.
/// `op` is `baseline`, `create`, `update` or `delete`; `fields` names what the version changed (only
/// fields the caller may read). Pass the `seq` of the last one as `before_seq` for the next page.
/// Empty when the record has no history, or the caller may not read it.
pub fn list(model: &str, id: &str, before_seq: Option<u64>) -> Result<Vec<Value>> {
    let reply = call(
        "history::list",
        &json!({ "model": model, "id": id, "before_seq": before_seq }),
    )?;
    match reply.get("data") {
        Some(Value::Array(versions)) => Ok(versions.clone()),
        _ => Err(Error::Kernel("the kernel did not return versions".into())),
    }
}

/// What differs between versions `from` and `to` (default: the newest) of a record:
/// `{ from, to, changes: [{ field, before, after }] }`, or `None` when either does not exist or
/// the caller may not read it.
pub fn diff(model: &str, id: &str, from: u64, to: Option<u64>) -> Result<Option<Value>> {
    let reply = call(
        "history::diff",
        &json!({ "model": model, "id": id, "from": from, "to": to }),
    )?;
    match reply.get("data") {
        Some(Value::Null) | None => Ok(None),
        Some(data) => Ok(Some(data.clone())),
    }
}

/// Put a record back to how it was after version `seq` (needs `history::restore` and `db::mutate`). It
/// is an ordinary update: checks, workflow and the caller's rules apply, only what differs is
/// written, and fields the caller cannot read are left alone. Answers the record, and whether
/// anything had to change. A deleted record cannot be restored.
pub fn restore(model: &str, id: &str, seq: u64) -> Result<Value> {
    let reply = call("history::restore", &json!({ "model": model, "id": id, "seq": seq }))?;
    Ok(reply)
}

/// Take back the caller's own last change to a record, if it is still the last one and recent enough
/// (the `history.undo_window_secs` setting). The same answer as [`restore`].
pub fn undo(model: &str, id: &str) -> Result<Value> {
    call("history::undo", &json!({ "model": model, "id": id }))
}

/// Blot out the values of `fields` in every version of a record, and in the chatter lines that
/// tracked them, for a legal erasure (needs `history::redact`; administrators only). The versions
/// stay, saying who changed the record and when; the values become `"[redacted]"`. It does not
/// change the record itself, and it cannot be undone. `reason` is kept in the log.
pub fn redact(model: &str, id: &str, fields: &[&str], reason: Option<&str>) -> Result<Value> {
    call(
        "history::redact",
        &json!({ "model": model, "id": id, "fields": fields, "reason": reason }),
    )
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;

    #[test]
    fn list_and_diff_send_their_commands() -> Result<()> {
        let kernel = MockKernel::new()
            .reply("history::list", |_| json!({ "ok": true, "data": [{ "seq": 2, "op": "update" }], "next": null }))
            .reply("history::diff", |_| json!({ "ok": true, "data": { "from": 1, "to": 2, "changes": [] } }));
        let _installed = kernel.install();
        assert_eq!(list("note", "note:1", None)?[0]["seq"], 2);
        assert_eq!(diff("note", "note:1", 1, None)?.map(|d| d["to"].clone()), Some(json!(2)));
        assert_eq!(kernel.calls()[0].0, "history::list");
        assert_eq!(kernel.calls()[1].0, "history::diff");
        Ok(())
    }

    #[test]
    fn restore_and_undo_send_their_commands() -> Result<()> {
        let kernel = MockKernel::new()
            .reply("history::restore", |_| json!({ "ok": true, "data": { "points": 1 }, "restored": true }))
            .reply("history::undo", |_| json!({ "ok": true, "data": { "points": 2 }, "restored": true }));
        let _installed = kernel.install();
        assert_eq!(restore("note", "note:1", 1)?["restored"], true);
        assert_eq!(undo("note", "note:1")?["data"]["points"], 2);
        assert_eq!(kernel.calls()[0].0, "history::restore");
        assert_eq!(kernel.calls()[1].0, "history::undo");
        Ok(())
    }

    #[test]
    fn redact_sends_the_fields_and_the_reason() -> Result<()> {
        let kernel = MockKernel::new()
            .reply("history::redact", |payload| json!({ "ok": true, "data": { "redacted": payload["fields"] } }));
        let _installed = kernel.install();
        let done = redact("note", "note:1", &["body"], Some("erasure request"))?;
        assert_eq!(done["data"]["redacted"], json!(["body"]));
        assert_eq!(kernel.calls()[0].1["reason"], "erasure request");
        Ok(())
    }

    #[test]
    fn a_diff_of_something_unreadable_is_none() -> Result<()> {
        let kernel = MockKernel::new().reply("history::diff", |_| json!({ "ok": true, "data": null }));
        let _installed = kernel.install();
        assert!(diff("note", "note:1", 1, Some(2))?.is_none());
        Ok(())
    }
}
