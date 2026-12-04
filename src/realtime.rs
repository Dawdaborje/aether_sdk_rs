//! Realtime: live topics over the WebSocket, for chat-like apps.
//!
//! A plugin declares the topics it offers in `plugin.toml` and a function that decides who may join:
//!
//! ```toml
//! [[realtime]]
//! topic = "channel.{channel}"      # `{name}` matches one segment; on the wire it is `<plugin>:channel.7`
//! subscribe = "can_join_channel"   # called as the person who asks; answer { "allow": true }
//! presence = true                  # tell members who is connected
//! client_events = ["typing"]       # kinds a browser may send to the others
//! history = 200                    # recent messages kept so a returning browser can resume
//! ```
//!
//! A message travels in two steps: store it in a model first (that is the record), then [`publish`] a small
//! signal to the people on the topic. A browser that was offline reads what it missed from the database.
//!
//! Needs the capabilities `realtime::publish`, `realtime::drop` and `realtime::presence` for the matching calls.
//!
//! ```no_run
//! use aether_sdk::{realtime, Result};
//!
//! fn post(channel: &str, message_id: &str) -> Result<()> {
//!     realtime::publish(&format!("channel.{channel}"), "message", &serde_json::json!({ "id": message_id }))?;
//!     Ok(())
//! }
//! ```

use serde::Serialize;
use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::transport::call;

/// Send `event` with `payload` (at most 16 KiB) to everyone on `topic`. `topic` is the declared pattern filled in
/// (`channel.7`), without the plugin prefix. Returns the message's sequence number on the topic.
pub fn publish(topic: &str, event: &str, payload: &impl Serialize) -> Result<u64> {
    publish_except(topic, event, payload, None)
}

/// Like [`publish`], but not to `except_user` (the sender, who already has it).
pub fn publish_except(topic: &str, event: &str, payload: &impl Serialize, except_user: Option<&str>) -> Result<u64> {
    let mut request = json!({ "topic": topic, "event": event, "payload": serde_json::to_value(payload)? });
    if let Some(user) = except_user {
        request["except_user"] = json!(user);
    }
    call("realtime::publish", &request)?
        .get("seq")
        .and_then(Value::as_u64)
        .ok_or_else(|| Error::Kernel("the kernel did not return the message's sequence number".into()))
}

/// End `user`'s membership of `topic` at once (they left the channel, or were removed). Returns how many of their
/// connections it ended.
pub fn drop_member(topic: &str, user: &str) -> Result<u64> {
    Ok(call("realtime::drop", &json!({ "topic": topic, "user": user }))?.get("dropped").and_then(Value::as_u64).unwrap_or(0))
}

/// The people connected to `topic` now.
pub fn presence(topic: &str) -> Result<Vec<String>> {
    Ok(call("realtime::presence", &json!({ "topic": topic }))?
        .get("users")
        .and_then(Value::as_array)
        .map(|users| users.iter().filter_map(|u| u.as_str().map(str::to_string)).collect())
        .unwrap_or_default())
}

/// Who is connected to a topic, and which of them are not looking at it (another page or app, a hidden tab).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Presence {
    pub users: Vec<String>,
    pub idle: Vec<String>,
}

impl Presence {
    /// Connected and looking at the topic now.
    pub fn active(&self) -> impl Iterator<Item = &String> {
        self.users.iter().filter(|u| !self.idle.contains(u))
    }
}

/// The people connected to `topic` now and which of them are idle.
pub fn presence_state(topic: &str) -> Result<Presence> {
    let answer = call("realtime::presence", &json!({ "topic": topic }))?;
    let list = |name: &str| -> Vec<String> {
        answer.get(name).and_then(Value::as_array).map(|a| a.iter().filter_map(|u| u.as_str().map(str::to_string)).collect()).unwrap_or_default()
    };
    Ok(Presence { users: list("users"), idle: list("idle") })
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;

    #[test]
    fn publish_sends_the_topic_and_returns_the_sequence() {
        let kernel = MockKernel::new().reply("realtime::publish", |_| json!({ "ok": true, "seq": 7 }));
        let _installed = kernel.install();
        assert_eq!(publish("channel.7", "message", &json!({ "id": "m1" })).unwrap(), 7);
        assert_eq!(kernel.calls()[0].1, json!({ "topic": "channel.7", "event": "message", "payload": { "id": "m1" } }));
        publish_except("channel.7", "message", &json!({}), Some("users:ann")).unwrap();
        assert_eq!(kernel.calls()[1].1["except_user"], "users:ann");
    }

    #[test]
    fn presence_state_tells_who_is_looking() {
        let kernel = MockKernel::new().reply("realtime::presence", |_| json!({ "users": ["ann", "bob"], "idle": ["bob"] }));
        let _installed = kernel.install();
        let state = presence_state("channel.1").unwrap();
        assert_eq!(state.active().collect::<Vec<_>>(), ["ann"]);
        assert_eq!(state.idle, ["bob"]);
    }

    #[test]
    fn drop_and_presence_read_the_answers() {
        let kernel = MockKernel::new()
            .reply("realtime::drop", |_| json!({ "ok": true, "dropped": 2 }))
            .reply("realtime::presence", |_| json!({ "users": ["ann", "bob"] }));
        let _installed = kernel.install();
        assert_eq!(drop_member("channel.7", "users:ann").unwrap(), 2);
        assert_eq!(presence("channel.7").unwrap(), ["ann", "bob"]);
    }
}
