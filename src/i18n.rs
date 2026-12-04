//! Translated text: look up a key of the plugin's own `i18n/<locale>.json` files.
//!
//! The text comes in the language of the server (or the person, when the kernel knows it), with the
//! fallbacks the kernel uses for pages. A key nobody translated comes back as the key itself, so a gap
//! shows and never breaks a call. Needs no capability.
//!
//! ```no_run
//! use aether_sdk::{i18n, Error};
//! # fn demo() -> aether_sdk::Result<()> {
//! return Err(Error::msg(i18n::t("task.need_title")?));
//! # }
//! ```

use serde::Serialize;
use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::transport::call;

fn text(reply: Value) -> Result<String> {
    match reply.get("data").unwrap_or(&reply) {
        Value::String(text) => Ok(text.clone()),
        _ => Err(Error::Kernel("the kernel did not answer i18n::t with text".into())),
    }
}

/// The text for `key` in the current language.
pub fn t(key: &str) -> Result<String> {
    text(call("i18n::t", &json!({ "key": key }))?)
}

/// The text for `key`, with `%name%` places filled from `params` (an object).
pub fn t_with(key: &str, params: &impl Serialize) -> Result<String> {
    text(call("i18n::t", &json!({ "key": key, "params": params }))?)
}

/// The text for `key` in a language you name (such as `"fr"`), with `params` for the places.
pub fn t_in(key: &str, locale: &str, params: &impl Serialize) -> Result<String> {
    text(call("i18n::t", &json!({ "key": key, "params": params, "locale": locale }))?)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;

    #[test]
    fn it_asks_the_kernel_and_returns_its_text() {
        let kernel = MockKernel::new().reply("i18n::t", |request| {
            json!({ "ok": true, "data": format!("[{}]", request["key"].as_str().unwrap()) })
        });
        let _installed = kernel.install();
        assert_eq!(t("task.need_title").unwrap(), "[task.need_title]");
        assert_eq!(t_with("task.count", &json!({ "n": 3 })).unwrap(), "[task.count]");
        assert_eq!(t_in("task.need_title", "fr", &json!({})).unwrap(), "[task.need_title]");
        let calls = kernel.calls();
        assert_eq!(calls[2].1["locale"], "fr");
    }
}
