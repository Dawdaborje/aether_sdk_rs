//! Video meetings: who is in a room, and control of the room.
//!
//! A plugin declares the rooms it offers in `plugin.toml` and a function that decides who may join:
//!
//! ```toml
//! [[sfu]]
//! room = "meeting.{meeting}"       # on the wire it is `<plugin>:meeting.7`
//! join = "can_join_meeting"        # called as the person who asks, on every join
//! max_participants = 50            # optional
//! ```
//!
//! `join` receives `{ room, params, user }` and answers `{ "allow": true, "role": "host" | "member", "name": "…" }`
//! (or `{ "allow": false, "reason": "…" }`). The media server must be switched on by the server's owner (`[sfu]` in
//! `aether.toml`). See `docs/architecture/meet_sfu.md`.
//!
//! Needs the capabilities `sfu::room`, `sfu::mute`, `sfu::remove`, `sfu::end` and `sfu::lock` for the matching calls.
//! `room` is the declared pattern filled in (`meeting.7`), without the plugin prefix.

use serde::Deserialize;
use serde_json::json;

use crate::error::Result;
use crate::transport::call;

/// One person in a room.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Participant {
    pub user: String,
    pub name: String,
    /// `host` or `member`.
    pub role: String,
    pub audio: bool,
    pub video: bool,
    pub screen: bool,
    /// Unix seconds.
    pub since: u64,
}

/// Who is in `room` now; empty when nobody is.
pub fn room(room: &str) -> Result<Vec<Participant>> {
    let answer = call("sfu::room", &json!({ "room": room }))?;
    Ok(serde_json::from_value(answer.get("participants").cloned().unwrap_or_default()).unwrap_or_default())
}

/// Stop forwarding `user`'s `kind` (`audio` or `video`) and show them as muted.
pub fn mute(room: &str, user: &str, kind: &str) -> Result<()> {
    call("sfu::mute", &json!({ "room": room, "user": user, "kind": kind })).map(|_| ())
}

/// Put `user` out of the room at once; they are told `reason`.
pub fn remove(room: &str, user: &str, reason: &str) -> Result<()> {
    call("sfu::remove", &json!({ "room": room, "user": user, "reason": reason })).map(|_| ())
}

/// End the room for everyone in it.
pub fn end(room: &str, reason: &str) -> Result<()> {
    call("sfu::end", &json!({ "room": room, "reason": reason })).map(|_| ())
}

/// While locked, nobody new can join (people already inside can come back).
pub fn lock(room: &str, locked: bool) -> Result<()> {
    call("sfu::lock", &json!({ "room": room, "locked": locked })).map(|_| ())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;

    #[test]
    fn the_roster_is_read() {
        let kernel = MockKernel::new().reply("sfu::room", |_| {
            json!({ "participants": [{ "user": "users:ann", "name": "Ann", "role": "host", "audio": true, "video": false, "screen": false, "since": 5 }] })
        });
        let _installed = kernel.install();
        let people = room("meeting.7").unwrap();
        assert_eq!(people[0].name, "Ann");
        assert!(!people[0].video);
        assert_eq!(kernel.calls()[0].1, json!({ "room": "meeting.7" }));
    }

    #[test]
    fn control_calls_carry_their_arguments() {
        let kernel = MockKernel::new().reply("sfu::remove", |_| json!({ "ok": true })).reply("sfu::lock", |_| json!({ "ok": true }));
        let _installed = kernel.install();
        remove("meeting.7", "users:bob", "bye").unwrap();
        lock("meeting.7", true).unwrap();
        assert_eq!(kernel.calls()[0].1, json!({ "room": "meeting.7", "user": "users:bob", "reason": "bye" }));
        assert_eq!(kernel.calls()[1].1, json!({ "room": "meeting.7", "locked": true }));
    }
}
