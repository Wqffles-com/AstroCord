//! Discord API client. Knows nothing about Tauri or the UI.

mod gateway;
mod identity;
mod limits;

use std::time::Duration;

use base64::prelude::{BASE64_STANDARD, Engine};
use identity::Identity;
use limits::Limits;
use reqwest::{
    Method, RequestBuilder, Response, StatusCode, Url,
    header::{AUTHORIZATION, HeaderMap, HeaderValue},
    multipart::{Form, Part},
};
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::sync::watch;

pub use gateway::Event;

const BOT_API: &str = "https://discord.com/api/v10";
// The version the official client uses, which the community documentation describes.
const USER_API: &str = "https://discord.com/api/v9";
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(600);
const GATEWAY: &str = "wss://gateway.discord.gg";

/// What someone signs in with.
#[derive(Clone, Deserialize, Serialize)]
pub struct Account {
    pub token: String,
    /// A user account instead of a bot.
    pub user: bool,
    /// Send the user agent and client properties of the official web client.
    /// Has no effect for bots.
    pub stealth: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Discord rejected this token. Copy it again and retry.")]
    InvalidToken,
    #[error("Discord refused this request. This account may not have access.")]
    Forbidden,
    #[error("Discord refused this: {0}")]
    Rejected(String),
    #[error("Discord wants a captcha for this. Do it once in the official app, then try again.")]
    Captcha,
    #[error("This is too large for Discord. Send smaller files.")]
    TooLarge,
    #[error("Discord asks you to wait {0} seconds before you try again.")]
    RateLimited(u64),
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
    #[serde(default)]
    pub bot: bool,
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
    pub last_message_id: Option<String>,
    /// The other people in a direct message.
    #[serde(default)]
    pub recipients: Vec<User>,
    /// Only threads have this.
    pub thread_metadata: Option<ThreadMetadata>,
    #[serde(default, skip_serializing)]
    flags: u64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ThreadMetadata {
    pub archived: bool,
}

impl Channel {
    /// Discord marks channels a user account cannot view.
    fn hidden(&self) -> bool {
        self.flags & (1 << 17) != 0
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Guild {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    #[serde(default)]
    pub default_message_notifications: u8,
    #[serde(default)]
    pub roles: Vec<Role>,
    #[serde(default)]
    pub emojis: Vec<Emoji>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Role {
    pub id: String,
    pub name: String,
}

/// Standard emoji have no `id`, and their `name` is the emoji itself.
#[derive(Debug, Deserialize, Serialize)]
pub struct Emoji {
    pub id: Option<String>,
    // Missing when a custom emoji has been deleted.
    pub name: Option<String>,
    #[serde(default)]
    pub animated: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Reaction {
    pub emoji: Emoji,
    pub count: u32,
    pub me: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Relationship {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: u8,
    pub user: User,
    pub nickname: Option<String>,
}

/// How far someone has read a channel.
#[derive(Debug, Deserialize, Serialize)]
pub struct ReadState {
    #[serde(alias = "channel_id")]
    pub id: String,
    #[serde(default, skip_serializing)]
    read_state_type: u8,
    #[serde(default, alias = "message_id", deserialize_with = "id")]
    pub last_message_id: Option<String>,
    /// Missing when an update leaves the count as it was.
    pub mention_count: Option<u32>,
}

/// Notification settings for a server, or for direct messages when `guild_id` is missing.
#[derive(Debug, Deserialize, Serialize)]
pub struct Settings {
    pub guild_id: Option<String>,
    #[serde(flatten)]
    pub own: Notifications,
    #[serde(default)]
    pub suppress_everyone: bool,
    #[serde(default)]
    pub channel_overrides: Vec<ChannelOverride>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ChannelOverride {
    pub channel_id: String,
    #[serde(flatten)]
    pub own: Notifications,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Notifications {
    pub muted: bool,
    pub mute_config: Option<MuteConfig>,
    /// 0: all messages, 1: only mentions, 2: nothing, 3: same as the level above.
    pub message_notifications: u8,
    #[serde(default)]
    pub flags: u32,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct MuteConfig {
    pub end_time: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsChange {
    Muted(bool),
    Level(u8),
}

/// Discord sends some empty IDs as the number 0.
fn id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::String(id) => Some(id),
        Value::Number(id) => Some(id.to_string()),
        _ => None,
    })
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Attachment {
    pub id: String,
    pub filename: String,
    pub url: String,
    pub proxy_url: String,
    pub content_type: Option<String>,
    pub size: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Embed {
    pub title: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub author: Option<EmbedAuthor>,
    pub footer: Option<EmbedFooter>,
    pub image: Option<EmbedImage>,
    pub thumbnail: Option<EmbedImage>,
    #[serde(default)]
    pub fields: Vec<EmbedField>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct EmbedAuthor {
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct EmbedFooter {
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct EmbedImage {
    pub proxy_url: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct EmbedField {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Message {
    pub id: String,
    #[serde(default, rename = "type")]
    pub kind: u8,
    pub channel_id: String,
    pub author: User,
    pub content: String,
    pub timestamp: String,
    pub edited_timestamp: Option<String>,
    pub attachments: Vec<Attachment>,
    pub embeds: Vec<Embed>,
    #[serde(default)]
    pub mentions: Vec<User>,
    #[serde(default)]
    pub mention_everyone: bool,
    #[serde(default)]
    pub reactions: Vec<Reaction>,
    /// What a reply answers. Missing when that has been deleted.
    pub referenced_message: Option<Box<Message>>,
}

/// A file to send with a message.
pub struct File {
    pub name: String,
    pub data: Vec<u8>,
}

/// One signed-in account.
pub struct Client {
    http: reqwest::Client,
    api: String,
    gateway: String,
    identity: Identity,
    limits: Limits,
    active_guild: watch::Sender<Option<u64>>,
}

impl Client {
    pub async fn new(account: &Account) -> Result<Self, Error> {
        let api = if account.user { USER_API } else { BOT_API };
        Self::with_api(api, account, Identity::new(account).await)
    }

    fn with_api(api: &str, account: &Account, identity: Identity) -> Result<Self, Error> {
        let scheme = if account.user { "" } else { "Bot " };
        let mut auth = HeaderValue::try_from(format!("{scheme}{}", identity.token))
            .map_err(|_| Error::InvalidToken)?;
        // Keeps the token out of debug output.
        auth.set_sensitive(true);
        let mut headers = HeaderMap::from_iter([(AUTHORIZATION, auth)]);
        if account.user && account.stealth {
            let properties = BASE64_STANDARD.encode(identity.properties.to_string());
            headers.insert("x-super-properties", properties.parse().expect("base64"));
        }
        let http = reqwest::Client::builder()
            .user_agent(&identity.user_agent)
            .default_headers(headers)
            .timeout(Duration::from_secs(15))
            .build()?;
        Ok(Self {
            http,
            api: api.into(),
            gateway: GATEWAY.into(),
            identity,
            limits: Limits::default(),
            active_guild: watch::Sender::new(None),
        })
    }

    pub async fn current_user(&self) -> Result<User, Error> {
        self.json(Method::GET, "/users/@me", |request| request)
            .await
    }

    /// Returns up to 50 messages, newest first, older than `before` when given.
    pub async fn messages(
        &self,
        channel_id: u64,
        before: Option<u64>,
    ) -> Result<Vec<Message>, Error> {
        let path = format!("/channels/{channel_id}/messages");
        let before = before.map(|id| ("before", id));
        let messages: Value = self
            .json(Method::GET, &path, |request| {
                request.query(before.as_slice())
            })
            .await?;
        Ok(gateway::list(messages))
    }

    /// Sends a message, as a reply when `reply_to` is given.
    pub async fn send_message(
        &self,
        channel_id: u64,
        content: &str,
        reply_to: Option<u64>,
        files: &[File],
    ) -> Result<Message, Error> {
        let mut body = json!({"content": content});
        if let Some(id) = reply_to {
            body["message_reference"] = json!({"message_id": id.to_string()});
        }
        let path = format!("/channels/{channel_id}/messages");
        self.json(Method::POST, &path, |request| {
            if files.is_empty() {
                return request.json(&body);
            }
            let form = Form::new().text("payload_json", body.to_string());
            let form = files.iter().enumerate().fold(form, |form, (index, file)| {
                let part = Part::bytes(file.data.clone()).file_name(file.name.clone());
                form.part(format!("files[{index}]"), part)
            });
            request.multipart(form).timeout(UPLOAD_TIMEOUT)
        })
        .await
    }

    pub async fn edit_message(
        &self,
        channel_id: u64,
        message_id: u64,
        content: &str,
    ) -> Result<Message, Error> {
        let path = format!("/channels/{channel_id}/messages/{message_id}");
        self.json(Method::PATCH, &path, |request| {
            request.json(&json!({"content": content}))
        })
        .await
    }

    pub async fn delete_message(&self, channel_id: u64, message_id: u64) -> Result<(), Error> {
        let path = format!("/channels/{channel_id}/messages/{message_id}");
        self.send(Method::DELETE, &path, |request| request).await?;
        Ok(())
    }

    /// Adds or removes our own reaction. `emoji` is a standard emoji, or `name:id` for a custom one.
    pub async fn react(
        &self,
        channel_id: u64,
        message_id: u64,
        emoji: &str,
        add: bool,
    ) -> Result<(), Error> {
        let method = if add { Method::PUT } else { Method::DELETE };
        let emoji = path_segment(emoji);
        let path = format!("/channels/{channel_id}/messages/{message_id}/reactions/{emoji}/@me");
        self.send(method, &path, |request| request).await?;
        Ok(())
    }

    /// Returns the direct message with someone, and creates it when needed. User accounts only.
    pub async fn open_conversation(&self, user_id: u64) -> Result<Channel, Error> {
        let body = json!({"recipients": [user_id.to_string()]});
        self.json(Method::POST, "/users/@me/channels", |request| {
            request.json(&body)
        })
        .await
    }

    /// Marks a channel as read up to and including `message_id`. User accounts only.
    pub async fn mark_read(&self, channel_id: u64, message_id: u64) -> Result<(), Error> {
        let path = format!("/channels/{channel_id}/messages/{message_id}/ack");
        self.send(Method::POST, &path, |request| {
            request.json(&json!({"token": null}))
        })
        .await?;
        Ok(())
    }

    /// Changes the settings of a server, or of one channel in it. User accounts only.
    /// Direct messages have no `guild_id`.
    pub async fn change_settings(
        &self,
        guild_id: Option<u64>,
        channel_id: Option<u64>,
        change: SettingsChange,
    ) -> Result<Settings, Error> {
        let guild = guild_id.map_or("@me".into(), |id| id.to_string());
        let mut body = match change {
            // Without the null, an earlier temporary mute would still end at its old time.
            SettingsChange::Muted(muted) => json!({"muted": muted, "mute_config": null}),
            SettingsChange::Level(level) => json!({"message_notifications": level}),
        };
        if let Some(id) = channel_id {
            body = json!({"channel_overrides": {id.to_string(): body}});
        }
        let path = format!("/users/@me/guilds/{guild}/settings");
        self.json(Method::PATCH, &path, |request| request.json(&body))
            .await
    }

    /// Asks for live messages from a server. Discord leaves them out for user accounts
    /// in large servers until they ask.
    pub fn watch_guild(&self, guild_id: u64) {
        self.active_guild.send_replace(Some(guild_id));
    }

    /// Passes live events to `on_event` and reconnects when needed.
    /// Returns only when reconnecting cannot help.
    pub async fn listen(&self, on_event: impl FnMut(Event)) -> Error {
        let active_guild = self.active_guild.subscribe();
        gateway::listen(&self.gateway, &self.identity, active_guild, on_event).await
    }

    async fn json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        build: impl Fn(RequestBuilder) -> RequestBuilder,
    ) -> Result<T, Error> {
        Ok(self.send(method, path, build).await?.json().await?)
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        build: impl Fn(RequestBuilder) -> RequestBuilder,
    ) -> Result<Response, Error> {
        let route = limits::route(&method, path);
        let url = format!("{}{path}", self.api);
        let mut attempts = 0;
        let response = loop {
            self.limits.wait(&route).await?;
            let request = self.http.request(method.clone(), &url);
            let response = build(request).send().await?;
            self.limits.update(&route, &response);
            attempts += 1;
            if response.status() != StatusCode::TOO_MANY_REQUESTS || attempts == 3 {
                break response;
            }
        };
        match response.status() {
            status if status.is_success() => Ok(response),
            StatusCode::UNAUTHORIZED => Err(Error::InvalidToken),
            StatusCode::PAYLOAD_TOO_LARGE => Err(Error::TooLarge),
            StatusCode::TOO_MANY_REQUESTS => Err(Error::RateLimited(60)),
            status => {
                let body: Value = response.json().await.unwrap_or_default();
                Err(match body["message"].as_str() {
                    _ if body.get("captcha_key").is_some() => Error::Captcha,
                    Some(message) if status.is_client_error() => Error::Rejected(message.into()),
                    _ if status == StatusCode::FORBIDDEN => Error::Forbidden,
                    _ => Error::Status(status),
                })
            }
        }
    }
}

/// Encodes text so it stays one part of a URL path.
fn path_segment(text: &str) -> String {
    let mut url = Url::parse("http://x").expect("a valid URL");
    url.path_segments_mut().expect("a base URL").push(text);
    url.path()[1..].into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    fn account(token: &str, user: bool, stealth: bool) -> Account {
        let token = token.into();
        Account {
            token,
            user,
            stealth,
        }
    }

    fn client(api: &str, account: &Account) -> Result<Client, Error> {
        Client::with_api(api, account, Identity::with_build(account, 123))
    }

    async fn call(status: &str, body: &str) -> (Result<User, Error>, String) {
        call_as(&account(" abc\n", false, false), status, body).await
    }

    /// Answers one request with `status` and `body`, and returns the request it got.
    async fn call_as(account: &Account, status: &str, body: &str) -> (Result<User, Error>, String) {
        serve(account, status, body, async |client| {
            client.current_user().await
        })
        .await
    }

    async fn serve<T>(
        account: &Account,
        status: &str,
        body: &str,
        action: impl AsyncFnOnce(Client) -> T,
    ) -> (T, String) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = format!("http://{}", listener.local_addr().unwrap());
        let client = client(&api, account).unwrap();
        let server = async {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            let head = String::from_utf8(request.clone()).unwrap();
            if let Some((_, rest)) = head.split_once("content-length: ") {
                let sent = rest.lines().next().unwrap().parse().unwrap();
                let mut content = vec![0; sent];
                socket.read_exact(&mut content).await.unwrap();
                request.extend(content);
            }
            let length = body.len();
            let reply = format!(
                "HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
            String::from_utf8(request).unwrap()
        };
        tokio::join!(action(client), server)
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
        let limited = "429 Too Many Requests\r\nretry-after: 1337";
        assert!(matches!(result(limited).await, Error::RateLimited(1337)));
        assert!(matches!(
            result("503 Service Unavailable").await,
            Error::Status(_)
        ));
    }

    #[tokio::test]
    async fn settings_go_to_the_right_place() {
        let account = account("abc", true, false);
        let reply = r#"{"guild_id":null,"muted":true,"mute_config":null,"message_notifications":3,"channel_overrides":[]}"#;
        let (settings, request) = serve(&account, "200 OK", reply, async |client| {
            client
                .change_settings(None, Some(7), SettingsChange::Muted(true))
                .await
        })
        .await;
        assert!(settings.unwrap().own.muted);
        assert!(request.starts_with("PATCH /users/@me/guilds/@me/settings "));
        let body: Value = serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        let change = json!({"muted": true, "mute_config": null});
        assert_eq!(body, json!({"channel_overrides": {"7": change}}));

        let (result, request) = serve(&account, "204 No Content", "", async |client| {
            client.mark_read(7, 8).await
        })
        .await;
        result.unwrap();
        assert!(request.starts_with("POST /channels/7/messages/8/ack "));
    }

    #[test]
    fn malformed_token_never_leaves_the_app() {
        let result = client("http://127.0.0.1:1", &account("a\nb", false, false));
        assert!(matches!(result, Err(Error::InvalidToken)));
    }

    #[tokio::test]
    async fn only_stealth_user_accounts_look_like_the_official_client() {
        let request = async |user, stealth| {
            let account = account("abc", user, stealth);
            call_as(&account, "401 Unauthorized", "{}").await.1
        };
        let bot = request(false, true).await;
        assert!(bot.contains("authorization: Bot abc\r\n"));
        assert!(bot.contains("user-agent: DiscordBot "));
        assert!(!bot.contains("x-super-properties"));

        let user = request(true, false).await;
        assert!(user.contains("authorization: abc\r\n"));
        assert!(user.contains("user-agent: AstroCord/"));
        assert!(!user.contains("x-super-properties"));

        let stealth = request(true, true).await;
        assert!(stealth.contains("user-agent: Mozilla/5.0 "));
        let header = stealth.split("x-super-properties: ").nth(1).unwrap();
        let header = header.lines().next().unwrap();
        let properties: Value =
            serde_json::from_slice(&BASE64_STANDARD.decode(header).unwrap()).unwrap();
        assert_eq!(properties["client_build_number"], 123);
        let user_agent = properties["browser_user_agent"].as_str().unwrap();
        assert!(stealth.contains(&format!("user-agent: {user_agent}\r\n")));
    }

    #[tokio::test]
    async fn a_reply_with_a_file_is_sent_as_a_form() {
        let reply = r#"{"id":"9","channel_id":"7","author":{"id":"1","username":"nova"},"content":"hi",
            "timestamp":"2026-01-01T00:00:00Z","attachments":[],"embeds":[]}"#;
        let file = File {
            name: "sky.txt".into(),
            data: b"clear".into(),
        };
        let (sent, request) = serve(
            &account("abc", true, false),
            "200 OK",
            reply,
            async |client| client.send_message(7, "hi", Some(8), &[file]).await,
        )
        .await;
        assert_eq!(sent.unwrap().id, "9");
        assert!(request.starts_with("POST /channels/7/messages "));
        let body = json!({"content": "hi", "message_reference": {"message_id": "8"}});
        assert!(request.contains(&body.to_string()));
        assert!(request.contains("name=\"files[0]\"; filename=\"sky.txt\""));
        assert!(request.contains("clear"));
    }

    #[tokio::test]
    async fn an_emoji_cannot_change_the_path() {
        let path = async |emoji: &str| {
            let account = account("abc", true, false);
            let (_, request) = serve(&account, "204 No Content", "", async |client| {
                client.react(7, 8, emoji, true).await
            })
            .await;
            request.split(' ').nth(1).unwrap().to_owned()
        };
        assert!(path("star:5").await.ends_with("/reactions/star:5/@me"));
        assert!(
            path("#\u{fe0f}\u{20e3}")
                .await
                .contains("/reactions/%23%EF")
        );
        assert!(
            path("a/../b?")
                .await
                .ends_with("/reactions/a%2F..%2Fb%3F/@me")
        );
    }

    #[tokio::test]
    async fn discord_explains_a_refusal() {
        let body = r#"{"message":"Cannot send messages to this user","code":50007}"#;
        let error = call("403 Forbidden", body).await.0.unwrap_err();
        assert_eq!(
            error.to_string(),
            "Discord refused this: Cannot send messages to this user"
        );
        let captcha = call("400 Bad Request", r#"{"captcha_key":["captcha-required"]}"#).await;
        assert!(matches!(captcha.0.unwrap_err(), Error::Captcha));
    }

    #[tokio::test]
    async fn one_odd_message_does_not_hide_the_others() {
        let body = r#"[{"id":"9","channel_id":"7","author":{"id":"1","username":"nova"},"content":"hi","type":19,
            "timestamp":"2026-01-01T00:00:00Z","attachments":[],"embeds":[{"author":{}}]},{"id":"8"}]"#;
        let account = account("abc", true, false);
        let (messages, _) = serve(&account, "200 OK", body, async |client| {
            client.messages(7, None).await
        })
        .await;
        assert_eq!(messages.unwrap().len(), 1);
    }
}
