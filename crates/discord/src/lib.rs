//! Discord API client. Knows nothing about Tauri or the UI.

mod gateway;

use std::time::Duration;

use reqwest::{
    StatusCode,
    header::{AUTHORIZATION, HeaderValue},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub use gateway::Event;

const API: &str = "https://discord.com/api/v10";
const GATEWAY: &str = "wss://gateway.discord.gg";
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
    #[error("Discord refused this request. The bot may not have access.")]
    Forbidden,
    #[error("Too many attempts. Wait a minute and try again.")]
    RateLimited,
    #[error("Discord returned an error ({0}). Try again later.")]
    Status(StatusCode),
    #[error("Could not reach Discord. Check your connection and try again.")]
    Network(#[from] reqwest::Error),
    #[error("Discord closed the connection for good (code {0}).")]
    Closed(u16),
    #[error("This bot is in too many servers. AstroCord does not support sharding yet.")]
    ShardingRequired,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Channel {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: u8,
    // Missing on channels inside a server that has just been loaded.
    pub guild_id: Option<String>,
    pub name: Option<String>,
    #[serde(default)]
    pub position: i32,
    pub parent_id: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Guild {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Attachment {
    pub filename: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Embed {
    pub title: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Message {
    pub id: String,
    pub channel_id: String,
    pub author: User,
    pub content: String,
    pub timestamp: String,
    pub edited_timestamp: Option<String>,
    pub attachments: Vec<Attachment>,
    pub embeds: Vec<Embed>,
}

pub struct Client {
    http: reqwest::Client,
    api: String,
    gateway: String,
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
            gateway: GATEWAY.into(),
        })
    }

    /// Returns the bot account that `token` belongs to.
    pub async fn current_bot(&self, token: &str) -> Result<User, Error> {
        self.get(token, "/users/@me", &[]).await
    }

    /// Returns up to 50 messages, newest first, older than `before` when given.
    pub async fn messages(
        &self,
        token: &str,
        channel_id: u64,
        before: Option<u64>,
    ) -> Result<Vec<Message>, Error> {
        let before = before.map(|id| ("before", id.to_string()));
        self.get(
            token,
            &format!("/channels/{channel_id}/messages"),
            before.as_slice(),
        )
        .await
    }

    /// Passes live events to `on_event` and reconnects when needed.
    /// Returns only when reconnecting cannot help.
    pub async fn listen(&self, token: &str, on_event: impl FnMut(Event)) -> Error {
        gateway::listen(&self.gateway, token.trim(), on_event).await
    }

    async fn get<T: DeserializeOwned>(
        &self,
        token: &str,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T, Error> {
        let mut auth = HeaderValue::try_from(format!("Bot {}", token.trim()))
            .map_err(|_| Error::InvalidToken)?;
        // Keeps the token out of debug output.
        auth.set_sensitive(true);

        let response = self
            .http
            .get(format!("{}{path}", self.api))
            .query(query)
            .header(AUTHORIZATION, auth)
            .send()
            .await?;
        match response.status() {
            StatusCode::OK => Ok(response.json().await?),
            StatusCode::UNAUTHORIZED => Err(Error::InvalidToken),
            StatusCode::FORBIDDEN => Err(Error::Forbidden),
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
