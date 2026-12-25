//! Keeps requests within the rate limits that Discord reports.

use std::{collections::HashMap, sync::Mutex, time::Duration};

use reqwest::{Method, Response, StatusCode};
use tokio::time::{Instant, sleep_until};

use crate::Error;

// Someone is waiting for the answer, so a longer wait becomes an error.
const MAX_WAIT: Duration = Duration::from_secs(10);
// Stands for the limit that covers every request.
const GLOBAL: &str = "";

/// When each route can be used again.
#[derive(Default)]
pub(crate) struct Limits(Mutex<HashMap<String, Instant>>);

impl Limits {
    pub async fn wait(&self, route: &str) -> Result<(), Error> {
        let until = {
            let mut limits = self.0.lock().unwrap();
            let now = Instant::now();
            limits.retain(|_, until| *until > now);
            limits.get(route).max(limits.get(GLOBAL)).copied()
        };
        let Some(until) = until else { return Ok(()) };
        let left = until - Instant::now();
        if left > MAX_WAIT {
            return Err(Error::RateLimited(left.as_secs_f64().ceil() as u64));
        }
        sleep_until(until).await;
        Ok(())
    }

    pub fn update(&self, route: &str, response: &Response) {
        let number = |name| -> Option<f64> {
            let value = response.headers().get(name)?.to_str().ok()?;
            value.parse().ok()
        };
        let limited = response.status() == StatusCode::TOO_MANY_REQUESTS;
        let seconds = if limited {
            number("retry-after").unwrap_or(60.0)
        } else if number("x-ratelimit-remaining") == Some(0.0) {
            number("x-ratelimit-reset-after").unwrap_or(0.0)
        } else {
            return;
        };
        let global = limited && response.headers().contains_key("x-ratelimit-global");
        let key = if global { GLOBAL } else { route };
        let wait = Duration::try_from_secs_f64(seconds).unwrap_or(MAX_WAIT);
        let until = Instant::now() + wait.min(Duration::from_secs(24 * 60 * 60));
        self.0.lock().unwrap().insert(key.into(), until);
    }
}

/// Discord counts per method and path, separately for each channel or server but not
/// for the other IDs in the path.
pub(crate) fn route(method: &Method, path: &str) -> String {
    let mut route = method.to_string();
    let mut previous = "";
    for (index, part) in path.split('/').enumerate() {
        let is_id = part.bytes().all(|byte| byte.is_ascii_digit());
        let vague = index > 2 && (is_id || previous == "reactions");
        route.push('/');
        route.push_str(if vague { "*" } else { part });
        previous = part;
    }
    route
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_differ_per_channel_but_not_per_message() {
        let route = |path| route(&Method::PUT, path);
        let first = route("/channels/1/messages/2/reactions/a/@me");
        assert_eq!(first, route("/channels/1/messages/3/reactions/b/@me"));
        assert_ne!(first, route("/channels/9/messages/2/reactions/a/@me"));
    }

    fn response(status: u16, headers: &[(&str, &str)]) -> Response {
        let mut response = http::Response::builder().status(status);
        for (name, value) in headers {
            response = response.header(*name, *value);
        }
        response.body("").unwrap().into()
    }

    #[tokio::test]
    async fn waits_until_a_route_is_free_again() {
        let limits = Limits::default();
        let used_up = [
            ("x-ratelimit-remaining", "0"),
            ("x-ratelimit-reset-after", "0.2"),
        ];
        limits.update("a", &response(200, &used_up));
        let start = Instant::now();
        limits.wait("b").await.unwrap();
        assert!(start.elapsed() < Duration::from_millis(150));
        limits.wait("a").await.unwrap();
        assert!(start.elapsed() >= Duration::from_millis(200));

        let global = [("retry-after", "30"), ("x-ratelimit-global", "true")];
        limits.update("a", &response(429, &global));
        assert!(matches!(
            limits.wait("b").await,
            Err(Error::RateLimited(30))
        ));
    }
}
