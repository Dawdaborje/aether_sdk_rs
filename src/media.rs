//! Files with permissions of their own.
//!
//! Every stored file is readable by every member of the organization who knows its key, unless a plugin puts it under
//! its guard. A plugin that keeps files with permissions (a drive, a document library) declares which of its functions
//! decides who may read:
//!
//! ```toml
//! [media_guard]
//! function = "can_read_media"
//! ```
//!
//! and calls [`protect`] with the key of each file it stores. The kernel then serves the file (and its text, and its
//! thumbnail) only when `can_read_media` answers `{ "allow": true }` for the person asking; the function is called as
//! that person with `{ "key": "media/…" }`. A file whose plugin is uninstalled or switched off is not served.
//!
//! Needs the capabilities `media::protect` and `media::release`; `media::store` and `media::read` to put a file the plugin holds
//! into the organization's media and to read back one it guards.
//!
//! ```no_run
//! use aether_sdk::{media, Result};
//!
//! fn stored(key: &str) -> Result<()> {
//!     media::protect(key)
//! }
//! ```

use serde_json::json;

use crate::error::Result;
use crate::transport::call;

/// Put the stored file `key` (`media/…`, as the upload returned it) under this plugin's guard. Guarding twice is
/// harmless; a file another plugin guards is refused.
pub fn protect(key: &str) -> Result<()> {
    call("media::protect", &json!({ "key": key }))?;
    Ok(())
}

/// Take a file this plugin guards out of its guard again, so it is readable by every member.
pub fn release(key: &str) -> Result<()> {
    call("media::release", &json!({ "key": key }))?;
    Ok(())
}

/// A file put into the organization's media.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Stored {
    /// `media/…`, the key the file is served under.
    pub key: String,
    pub name: String,
    pub mime: String,
    pub size: u64,
}

/// Store `bytes` as a file named `name` in the organization's media, guarded by this plugin from the first moment and readable
/// only by the person the call runs for until the plugin [`protect`]s it. What the file is comes from its content, and what
/// an upload would refuse is refused. Needs `media::store` and a `[media_guard]` declaration.
pub fn store(name: &str, bytes: &[u8]) -> Result<Stored> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let reply = call("media::store", &json!({ "name": name, "base64": STANDARD.encode(bytes) }))?;
    serde_json::from_value(reply["data"].clone()).map_err(|error| crate::error::Error::Kernel(format!("the kernel sent an unexpected answer: {error}")))
}

/// The bytes of a file this plugin guards: one it stored, or one the person it runs for uploaded with `guard=<plugin>`.
/// Needs `media::read`.
pub fn read(key: &str) -> Result<Vec<u8>> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let reply = call("media::read", &json!({ "key": key }))?;
    let encoded = reply["data"]["base64"].as_str().unwrap_or_default();
    STANDARD.decode(encoded).map_err(|error| crate::error::Error::Kernel(format!("the kernel sent invalid base64: {error}")))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;

    #[test]
    fn protect_and_release_send_the_key() {
        let kernel = MockKernel::new()
            .reply("media::protect", |_| json!({ "ok": true }))
            .reply("media::release", |_| json!({ "ok": true }));
        let _installed = kernel.install();
        protect("media/2026/10/ab.pdf").unwrap();
        release("media/2026/10/ab.pdf").unwrap();
        assert_eq!(kernel.calls()[0].1, json!({ "key": "media/2026/10/ab.pdf" }));
        assert_eq!(kernel.calls()[1].0, "media::release");
    }
}
