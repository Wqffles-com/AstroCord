//! How AstroCord introduces itself to Discord.

use std::time::Duration;

use serde_json::{Value, json};

use crate::Account;

// Used when the current build number cannot be fetched.
const FALLBACK_BUILD: u32 = 700_817;
const CHROME: &str = "160.0.0.0";
const APP: &str = concat!("AstroCord/", env!("CARGO_PKG_VERSION"));

pub(crate) struct Identity {
    pub token: String,
    pub user: bool,
    pub user_agent: String,
    pub properties: Value,
}

impl Identity {
    pub async fn new(account: &Account) -> Self {
        let build = if account.user && account.stealth {
            current_build().await.unwrap_or(FALLBACK_BUILD)
        } else {
            0
        };
        Self::with_build(account, build)
    }

    pub fn with_build(account: &Account, build: u32) -> Self {
        let (user_agent, properties) = if account.user && account.stealth {
            official(build)
        } else {
            let url = env!("CARGO_PKG_REPOSITORY");
            let user_agent = if account.user {
                format!("{APP} ({url})")
            } else {
                // Discord requires this format for bots.
                format!("DiscordBot ({url}, {})", env!("CARGO_PKG_VERSION"))
            };
            let os = std::env::consts::OS;
            let properties = json!({"os": os, "browser": "AstroCord", "device": "AstroCord"});
            (user_agent, properties)
        };
        Self {
            token: account.token.trim().into(),
            user: account.user,
            user_agent,
            properties,
        }
    }
}

/// The user agent and properties of the official web client in Chrome.
fn official(build: u32) -> (String, Value) {
    let (os, os_version, platform) = if cfg!(target_os = "windows") {
        ("Windows", "10", "Windows NT 10.0; Win64; x64")
    } else if cfg!(target_os = "macos") {
        ("Mac OS X", "10.15.7", "Macintosh; Intel Mac OS X 10_15_7")
    } else {
        ("Linux", "", "X11; Linux x86_64")
    };
    let user_agent = format!(
        "Mozilla/5.0 ({platform}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{CHROME} Safari/537.36"
    );
    let properties = json!({
        "os": os,
        "browser": "Chrome",
        "device": "",
        "system_locale": "en-US",
        "browser_user_agent": user_agent,
        "browser_version": CHROME,
        "os_version": os_version,
        "referrer": "",
        "referring_domain": "",
        "referrer_current": "",
        "referring_domain_current": "",
        "release_channel": "stable",
        "client_build_number": build,
        "client_event_source": null,
    });
    (user_agent, properties)
}

/// Reads the build number from Discord's public sign-in page.
async fn current_build() -> Option<u32> {
    let http = reqwest::Client::builder()
        .user_agent(official(0).0)
        .timeout(Duration::from_secs(5))
        .build()
        .ok()?;
    let page = http.get("https://discord.com/login").send().await.ok()?;
    find_build(&page.text().await.ok()?)
}

fn find_build(page: &str) -> Option<u32> {
    let (_, rest) = page.split_once("\"BUILD_NUMBER\":\"")?;
    rest.split_once('"')?.0.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_build_number() {
        let page = r#"{"RELEASE_CHANNEL":"stable","BUILD_NUMBER":"700817","X":"1"}"#;
        assert_eq!(find_build(page), Some(700_817));
        assert_eq!(find_build("<html>"), None);
    }
}
