//! Discord API client. Knows nothing about Tauri or the UI.

use std::time::Duration;

use reqwest::{
    StatusCode,
    header::{AUTHORIZATION, HeaderValue},
};
use serde::{Deserialize, Serialize};

const API: &str = "https://discord.com/api/v10";
// Discord requires this format for bots.
const USER_AGENT: &str = concat!(
    "DiscordBot (",
    env!("CARGO_PKG_REPOSITORY"),
    ", ",
    env!("CARGO_PKG_VERSION"),
    ")"
);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Discord rejected this token. Copy it again from the Developer Portal.")]
    InvalidToken,
    #[error("Too many attempts. Wait a minute and try again.")]
    RateLimited,
    #[error("Discord returned an error ({0}). Try again later.")]
    Status(StatusCode),
    #[error("Could not reach Discord. Check your connection and try again.")]
    Network(#[from] reqwest::Error),
}

#[derive(Debug, Deserialize, Serialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
}

pub struct Client {
    http: reqwest::Client,
    api: String,
}

impl Client {
    pub fn new() -> Result<Self, Error> {
        Self::with_api(API)
    }

    fn with_api(api: &str) -> Result<Self, Error> {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(15))
            .build()?;
        Ok(Self {
            http,
            api: api.into(),
        })
    }

    /// Returns the bot account that `token` belongs to.
    pub async fn current_bot(&self, token: &str) -> Result<User, Error> {
        let mut auth = HeaderValue::try_from(format!("Bot {}", token.trim()))
            .map_err(|_| Error::InvalidToken)?;
        // Keeps the token out of debug output.
        auth.set_sensitive(true);

        let response = self
            .http
            .get(format!("{}/users/@me", self.api))
            .header(AUTHORIZATION, auth)
            .send()
            .await?;
        match response.status() {
            StatusCode::OK => Ok(response.json().await?),
            StatusCode::UNAUTHORIZED => Err(Error::InvalidToken),
            StatusCode::TOO_MANY_REQUESTS => Err(Error::RateLimited),
            status => Err(Error::Status(status)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    /// Answers one request with `status` and `body`, and returns the request it got.
    async fn call(status: &str, body: &str) -> (Result<User, Error>, String) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client =
            Client::with_api(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let server = async {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            let length = body.len();
            let reply = format!(
                "HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
            String::from_utf8(request).unwrap()
        };
        tokio::join!(client.current_bot(" abc\n"), server)
    }

    #[tokio::test]
    async fn valid_token_returns_the_bot() {
        let body = r#"{"id":"1","username":"nova","global_name":null,"bot":true}"#;
        let (user, request) = call("200 OK", body).await;
        assert_eq!(user.unwrap().username, "nova");
        assert!(request.starts_with("GET /users/@me "));
        assert!(request.contains("authorization: Bot abc\r\n"));
        assert!(request.contains("user-agent: DiscordBot (https://"));
    }

    #[tokio::test]
    async fn failures_map_to_their_own_error() {
        let result = async |status| call(status, "{}").await.0.unwrap_err();
        assert!(matches!(
            result("401 Unauthorized").await,
            Error::InvalidToken
        ));
        assert!(matches!(
            result("429 Too Many Requests").await,
            Error::RateLimited
        ));
        assert!(matches!(
            result("503 Service Unavailable").await,
            Error::Status(_)
        ));
    }

    #[tokio::test]
    async fn malformed_token_never_leaves_the_app() {
        let client = Client::with_api("http://127.0.0.1:1").unwrap();
        let error = client.current_bot("a\nb").await.unwrap_err();
        assert!(matches!(error, Error::InvalidToken));
    }
}
