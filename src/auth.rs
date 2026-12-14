//! Ask that the person gave their second factor just now, before doing something sensitive.
//!
//! Needs `auth::step_up` in `capabilities`. When it is refused, let the error through: the call answers `403` and the
//! web app asks for a code and repeats it. A job, an event handler and an API token never pass.

use serde_json::json;

use crate::error::Result;
use crate::transport::call;

/// Refuse unless a factor was given in the last five minutes.
pub fn require_recent_mfa() -> Result<()> {
    call("auth::require_recent_mfa", &json!({})).map(|_| ())
}

/// [`require_recent_mfa`] with another window, 1 to 3600 seconds.
pub fn require_recent_mfa_within(max_age_secs: u32) -> Result<()> {
    call("auth::require_recent_mfa", &json!({ "max_age_secs": max_age_secs })).map(|_| ())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::testing::MockKernel;

    #[test]
    fn the_window_is_sent_only_when_asked_for() -> Result<()> {
        let kernel = MockKernel::new().reply("auth::require_recent_mfa", |_| json!({ "ok": true }));
        let _installed = kernel.install();
        require_recent_mfa()?;
        require_recent_mfa_within(60)?;
        assert_eq!(kernel.calls()[0].1, json!({}));
        assert_eq!(kernel.calls()[1].1, json!({ "max_age_secs": 60 }));
        Ok(())
    }
}
