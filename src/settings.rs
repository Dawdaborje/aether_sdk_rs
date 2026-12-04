//! Settings: read the organization's settings, and change the plugin's own.
//!
//! A plugin declares settings in `plugin.toml` (`[[setting_group]]` and `[[setting]]`); they appear in the
//! organization's Settings screen. [`get`] gives the value the organization has, else the global default
//! (secret settings are never given to a plugin). [`set`] changes one of the plugin's own settings, those
//! whose key starts with the plugin's name and a dot, and only when an administrator caused the call.
//!
//! Needs `settings::get` and `settings::set` in `capabilities`.
//!
//! ```no_run
//! use aether_sdk::settings;
//! if let Some(country) = settings::get_text("country.organization").unwrap() {
//!     // choose the country pack
//! }
//! ```

use std::collections::HashMap;

use serde::Serialize;
use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::transport::call;

fn data(reply: Value, what: &str) -> Result<Value> {
    reply.get("data").cloned().ok_or_else(|| Error::Kernel(format!("the kernel did not answer {what}")))
}

/// The value of each key that has one. A key nobody set is not in the map.
pub fn get_many(keys: &[&str]) -> Result<HashMap<String, Value>> {
    let reply = call("settings::get", &json!({ "keys": keys }))?;
    match data(reply, "settings::get")? {
        Value::Object(map) => Ok(map.into_iter().collect()),
        _ => Ok(HashMap::new()),
    }
}

/// The value of one setting, or `None` when nobody set it.
pub fn get(key: &str) -> Result<Option<Value>> {
    Ok(get_many(&[key])?.remove(key))
}

/// The value of a text setting; `None` when it is not set or is empty.
pub fn get_text(key: &str) -> Result<Option<String>> {
    Ok(get(key)?.and_then(|value| value.as_str().map(|text| text.trim().to_string())).filter(|text| !text.is_empty()))
}

/// Set the organization's value of one of the plugin's own settings. Refused unless an administrator
/// of the organization (or the kernel, as an install seed) caused the call.
pub fn set(key: &str, value: &impl Serialize) -> Result<()> {
    let reply = call("settings::set", &json!({ "key": key, "value": serde_json::to_value(value)? }))?;
    data(reply, "settings::set").map(|_| ())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;

    #[test]
    fn reads_what_is_set_and_skips_what_is_not() -> Result<()> {
        let kernel = MockKernel::new().reply("settings::get", |_| json!({ "ok": true, "data": { "country.organization": "NG", "country.empty": "" } }));
        let _installed = kernel.install();
        assert_eq!(get_text("country.organization")?.as_deref(), Some("NG"));
        assert_eq!(get_text("country.empty")?, None);
        assert_eq!(get("country.missing")?, None);
        Ok(())
    }

    #[test]
    fn set_sends_the_key_and_value() -> Result<()> {
        let kernel = MockKernel::new().reply("settings::set", |_| json!({ "ok": true, "data": { "key": "country.organization", "value": "KE" } }));
        let _installed = kernel.install();
        set("country.organization", &"KE")?;
        assert_eq!(kernel.calls()[0].1["value"], "KE");
        Ok(())
    }
}
