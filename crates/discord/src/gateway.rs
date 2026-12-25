//! Live connection to Discord: https://docs.discord.com/developers/events/gateway

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::{
    sync::watch,
    time::{Instant, interval_at, sleep, timeout},
};
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::{
        Message as Frame,
        client::IntoClientRequest,
        http::header::USER_AGENT,
        protocol::{CloseFrame, WebSocketConfig},
    },
};

use crate::{
    Channel, Emoji, Error, Guild, Message, ReadState, Relationship, Settings, User,
    identity::Identity,
};

const GUILDS: u32 = 1;
const GUILD_MESSAGES: u32 = 1 << 9;
const GUILD_MESSAGE_REACTIONS: u32 = 1 << 10;
const MESSAGE_CONTENT: u32 = 1 << 15;
// Lets Discord mark the channels a user account cannot view.
const CHANNEL_OBFUSCATION: u32 = 1 << 15;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    /// A new session. Everything known before it is outdated.
    /// Bots only get `user`.
    Ready {
        user: User,
        private_channels: Vec<Channel>,
        relationships: Vec<Relationship>,
        read_states: Vec<ReadState>,
        settings: Vec<Settings>,
    },
    /// The previous session continues without gaps.
    Resumed,
    Reconnecting,
    /// The bot may not read message text until its owner allows it.
    MessageContentDisabled,
    GuildSaved {
        guild: Guild,
        channels: Option<Vec<Channel>>,
    },
    GuildRemoved {
        id: String,
    },
    ChannelSaved {
        channel: Channel,
    },
    ChannelRemoved {
        channel: Channel,
    },
    MessageCreated {
        message: Message,
    },
    MessageUpdated {
        message: Message,
    },
    MessagesRemoved {
        channel_id: String,
        ids: Vec<String>,
    },
    ReactionAdded {
        reaction: ReactionChange,
    },
    ReactionRemoved {
        reaction: ReactionChange,
    },
    /// Every reaction on a message, or every one with `emoji`.
    ReactionsCleared {
        message_id: String,
        emoji: Option<Emoji>,
    },
    /// All active threads in `parent_ids`, or in the whole server without it.
    ThreadsSynced {
        guild_id: String,
        parent_ids: Option<Vec<String>>,
        threads: Vec<Channel>,
    },
    /// New messages in servers that are not being watched.
    ChannelsUpdated {
        channels: Vec<LastMessage>,
    },
    ReadStateSaved {
        read_state: ReadState,
    },
    SettingsSaved {
        settings: Settings,
    },
    RelationshipSaved {
        relationship: Relationship,
    },
    RelationshipRemoved {
        id: String,
    },
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ReactionChange {
    user_id: String,
    message_id: String,
    emoji: Emoji,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct LastMessage {
    id: String,
    last_message_id: Option<String>,
}

#[derive(Deserialize)]
struct Payload {
    op: u8,
    #[serde(default)]
    d: Value,
    s: Option<u64>,
    t: Option<String>,
}

struct Session {
    id: String,
    url: String,
    sequence: u64,
}

enum End {
    /// The connection dropped. The session may still be resumed.
    Dropped,
    Fatal(Error),
}

pub(crate) async fn listen(
    url: &str,
    identity: &Identity,
    mut active_guild: watch::Receiver<Option<u64>>,
    mut on_event: impl FnMut(Event),
) -> Error {
    let mut session = None;
    let mut intents = GUILDS | GUILD_MESSAGES | GUILD_MESSAGE_REACTIONS | MESSAGE_CONTENT;
    let mut delay = Duration::from_secs(1);
    loop {
        let started = Instant::now();
        match connect(
            url,
            identity,
            intents,
            &mut active_guild,
            &mut session,
            &mut on_event,
        )
        .await
        {
            End::Fatal(Error::Closed(4014)) if intents & MESSAGE_CONTENT != 0 => {
                intents &= !MESSAGE_CONTENT;
                on_event(Event::MessageContentDisabled);
            }
            End::Fatal(error) => return error,
            End::Dropped => {}
        }
        on_event(Event::Reconnecting);
        // Discord allows 1000 new sessions a day, so a flapping connection must slow down.
        if started.elapsed() > Duration::from_secs(60) {
            delay = Duration::from_secs(1);
        }
        sleep(delay).await;
        delay = (delay * 2).min(Duration::from_secs(120));
    }
}

/// Runs one connection until it ends.
async fn connect(
    default_url: &str,
    identity: &Identity,
    intents: u32,
    active_guild: &mut watch::Receiver<Option<u64>>,
    session: &mut Option<Session>,
    on_event: &mut impl FnMut(Event),
) -> End {
    let base = session.as_ref().map_or(default_url, |s| s.url.as_str());
    let version = if identity.user { 9 } else { 10 };
    let url = format!("{}/?v={version}&encoding=json", base.trim_end_matches('/'));
    let request = url.into_client_request().map(|mut request| {
        if let Ok(user_agent) = identity.user_agent.parse() {
            request.headers_mut().insert(USER_AGENT, user_agent);
        }
        request
    });
    let Ok(request) = request else {
        *session = None;
        return End::Dropped;
    };
    // The first event of a user account in many servers can exceed the default limits.
    let config = WebSocketConfig::default()
        .max_message_size(None)
        .max_frame_size(None);
    let connecting = connect_async_with_config(request, Some(config), false);
    let Ok(Ok((mut socket, _))) = timeout(CONNECT_TIMEOUT, connecting).await else {
        // The host for resuming may be gone, so use the general one next time.
        if let Some(session) = session {
            session.url = default_url.into();
        }
        return End::Dropped;
    };
    let hello = match timeout(CONNECT_TIMEOUT, socket.next()).await {
        Ok(Some(Ok(Frame::Text(text)))) => serde_json::from_str::<Payload>(&text).ok(),
        _ => None,
    };
    let Some(period) = hello
        .filter(|hello| hello.op == 10)
        .and_then(|hello| hello.d["heartbeat_interval"].as_u64())
        .filter(|period| *period > 0)
        .map(Duration::from_millis)
    else {
        return End::Dropped;
    };

    let login = match session {
        Some(s) => json!({"op": 6, "d": {
            "token": identity.token, "session_id": s.id, "seq": s.sequence
        }}),
        None if identity.user => json!({"op": 2, "d": {
            "token": identity.token,
            "capabilities": CHANNEL_OBFUSCATION,
            "properties": identity.properties
        }}),
        None => json!({"op": 2, "d": {
            "token": identity.token,
            "intents": intents,
            "properties": identity.properties
        }}),
    };
    if socket.send(Frame::text(login.to_string())).await.is_err() {
        return End::Dropped;
    }

    let mut heartbeat = interval_at(Instant::now() + period.mul_f64(jitter()), period);
    let mut acknowledged = true;
    let mut ready = false;
    loop {
        let frame = tokio::select! {
            _ = heartbeat.tick() => {
                if !acknowledged {
                    return End::Dropped;
                }
                acknowledged = false;
                None
            }
            Ok(()) = active_guild.changed(), if ready && identity.user => {
                let guild = *active_guild.borrow_and_update();
                if let Some(id) = guild {
                    let options = json!({"typing": true, "activities": true, "threads": true});
                    let watch = json!({"op": 37, "d": {
                        "subscriptions": {id.to_string(): options}
                    }});
                    if socket.send(Frame::text(watch.to_string())).await.is_err() {
                        return End::Dropped;
                    }
                }
                continue;
            }
            frame = socket.next() => match frame {
                Some(Ok(frame)) => Some(frame),
                _ => return End::Dropped,
            },
        };
        let payload = match frame {
            None => None,
            Some(Frame::Text(text)) => match serde_json::from_str::<Payload>(&text) {
                Ok(payload) => Some(payload),
                Err(_) => continue,
            },
            Some(Frame::Close(frame)) => return closed(frame, session),
            Some(_) => continue,
        };
        match payload.as_ref().map(|payload| payload.op) {
            // Our own timer, or Discord asking for a heartbeat right now.
            None | Some(1) => {
                let sequence = session.as_ref().map(|s| s.sequence);
                let beat = json!({"op": 1, "d": sequence}).to_string();
                if socket.send(Frame::text(beat)).await.is_err() {
                    return End::Dropped;
                }
            }
            Some(0) => {
                let payload = payload.unwrap();
                if matches!(payload.t.as_deref(), Some("READY" | "RESUMED")) {
                    ready = true;
                    active_guild.mark_changed();
                }
                dispatch(payload, session, on_event);
            }
            Some(7) => return End::Dropped,
            Some(9) => {
                if payload.unwrap().d != true {
                    *session = None;
                }
                return End::Dropped;
            }
            Some(11) => acknowledged = true,
            Some(_) => {}
        }
    }
}

fn closed(frame: Option<CloseFrame>, session: &mut Option<Session>) -> End {
    match frame.map_or(1006, |frame| frame.code.into()) {
        4004 => End::Fatal(Error::InvalidToken),
        4011 => End::Fatal(Error::ShardingRequired),
        code @ (4010 | 4012..=4014) => End::Fatal(Error::Closed(code)),
        1000 | 1001 | 4007 | 4009 => {
            *session = None;
            End::Dropped
        }
        _ => End::Dropped,
    }
}

fn dispatch(payload: Payload, session: &mut Option<Session>, on_event: &mut impl FnMut(Event)) {
    let Payload { d, s, t, .. } = payload;
    let name = t.unwrap_or_default();
    if name == "READY" {
        *session = session_from(&d);
    }
    if let (Some(session), Some(sequence)) = (session.as_mut(), s) {
        session.sequence = sequence;
    }
    // An event we cannot read must not take down the connection.
    for event in parse(&name, d).unwrap_or_default() {
        on_event(event);
    }
}

fn session_from(ready: &Value) -> Option<Session> {
    Some(Session {
        id: ready["session_id"].as_str()?.into(),
        url: ready["resume_gateway_url"].as_str()?.into(),
        sequence: 0,
    })
}

/// Skips entries we cannot read, so one odd entry does not hide the others.
pub(crate) fn list<T: DeserializeOwned>(value: Value) -> Vec<T> {
    let entries = match value {
        Value::Array(entries) => entries,
        _ => return Vec::new(),
    };
    entries
        .into_iter()
        .filter_map(|entry| serde_json::from_value(entry).ok())
        .collect()
}

fn parse(name: &str, mut d: Value) -> serde_json::Result<Vec<Event>> {
    use serde_json::from_value;
    Ok(vec![match name {
        "READY" => {
            let mut read_states: Vec<ReadState> = list(d["read_state"].take());
            read_states.retain(|state| state.read_state_type == 0);
            let ready = Event::Ready {
                user: from_value(d["user"].take())?,
                private_channels: list(d["private_channels"].take()),
                relationships: list(d["relationships"].take()),
                read_states,
                settings: list(d["user_guild_settings"].take()),
            };
            // User accounts get their servers here, bots in separate events.
            let guilds = list::<Value>(d["guilds"].take())
                .into_iter()
                .flat_map(|guild| parse("GUILD_CREATE", guild).unwrap_or_default());
            return Ok([ready].into_iter().chain(guilds).collect());
        }
        "RESUMED" => Event::Resumed,
        // An outage, not a removal: keep showing the server.
        "GUILD_CREATE" | "GUILD_DELETE" if d["unavailable"] == true => return Ok(vec![]),
        "GUILD_CREATE" => {
            let mut channels: Vec<Channel> = list(d["channels"].take());
            channels.extend(list(d["threads"].take()));
            channels.retain(|channel| !channel.hidden());
            Event::GuildSaved {
                channels: Some(channels),
                guild: from_value(d)?,
            }
        }
        "GUILD_UPDATE" => Event::GuildSaved {
            channels: None,
            guild: from_value(d)?,
        },
        "GUILD_DELETE" => Event::GuildRemoved {
            id: from_value(d["id"].take())?,
        },
        "CHANNEL_CREATE" | "CHANNEL_UPDATE" | "THREAD_CREATE" | "THREAD_UPDATE" => {
            let channel: Channel = from_value(d)?;
            if channel.hidden() {
                Event::ChannelRemoved { channel }
            } else {
                Event::ChannelSaved { channel }
            }
        }
        "CHANNEL_DELETE" | "THREAD_DELETE" => Event::ChannelRemoved {
            channel: from_value(d)?,
        },
        "MESSAGE_CREATE" => Event::MessageCreated {
            message: from_value(d)?,
        },
        "MESSAGE_UPDATE" => Event::MessageUpdated {
            message: from_value(d)?,
        },
        "MESSAGE_DELETE" => Event::MessagesRemoved {
            channel_id: from_value(d["channel_id"].take())?,
            ids: vec![from_value(d["id"].take())?],
        },
        "MESSAGE_DELETE_BULK" => Event::MessagesRemoved {
            channel_id: from_value(d["channel_id"].take())?,
            ids: from_value(d["ids"].take())?,
        },
        "MESSAGE_REACTION_ADD" => Event::ReactionAdded {
            reaction: from_value(d)?,
        },
        "MESSAGE_REACTION_REMOVE" => Event::ReactionRemoved {
            reaction: from_value(d)?,
        },
        "MESSAGE_REACTION_REMOVE_ALL" | "MESSAGE_REACTION_REMOVE_EMOJI" => {
            Event::ReactionsCleared {
                message_id: from_value(d["message_id"].take())?,
                emoji: from_value(d["emoji"].take())?,
            }
        }
        "THREAD_LIST_SYNC" => Event::ThreadsSynced {
            guild_id: from_value(d["guild_id"].take())?,
            parent_ids: from_value(d["channel_ids"].take())?,
            threads: list(d["threads"].take()),
        },
        "CHANNEL_UNREAD_UPDATE" => Event::ChannelsUpdated {
            channels: list(d["channel_unread_updates"].take()),
        },
        "MESSAGE_ACK" => {
            let read_state: ReadState = from_value(d)?;
            Event::ReadStateSaved { read_state }
        }
        "USER_GUILD_SETTINGS_UPDATE" => Event::SettingsSaved {
            settings: from_value(d)?,
        },
        "RELATIONSHIP_ADD" => Event::RelationshipSaved {
            relationship: from_value(d)?,
        },
        "RELATIONSHIP_REMOVE" => Event::RelationshipRemoved {
            id: from_value(d["id"].take())?,
        },
        _ => return Ok(vec![]),
    }])
}

/// Spreads the first heartbeat of many clients, so it need not be truly random.
fn jitter() -> f64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    f64::from(now.map_or(0, |now| now.subsec_nanos())) / 1e9
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Account;
    use std::{cell::RefCell, future::Future};
    use tokio::net::{TcpListener, TcpStream};
    use tokio_tungstenite::{WebSocketStream, accept_async};

    type Socket = WebSocketStream<TcpStream>;

    async fn send(socket: &mut Socket, value: Value) {
        socket.send(Frame::text(value.to_string())).await.unwrap();
    }

    async fn receive(socket: &mut Socket) -> Value {
        let frame = socket.next().await.unwrap().unwrap();
        serde_json::from_str(frame.to_text().unwrap()).unwrap()
    }

    /// Accepts a connection and returns it with the client's first payload.
    async fn accept(listener: &TcpListener, heartbeat: u64) -> (Socket, Value) {
        let mut socket = accept_async(listener.accept().await.unwrap().0)
            .await
            .unwrap();
        send(
            &mut socket,
            json!({"op": 10, "d": {"heartbeat_interval": heartbeat}}),
        )
        .await;
        let login = receive(&mut socket).await;
        (socket, login)
    }

    async fn close(mut socket: Socket, code: u16) {
        let reason = "".into();
        let code = code.into();
        socket
            .close(Some(CloseFrame { code, reason }))
            .await
            .unwrap();
    }

    fn ready(url: &str) -> Value {
        json!({"op": 0, "s": 1, "t": "READY", "d": {
            "session_id": "s1", "resume_gateway_url": url,
            "user": {"id": "1", "username": "nova"}
        }})
    }

    fn names(events: &RefCell<Vec<Event>>) -> Vec<String> {
        let name = |event| {
            serde_json::to_value(event).unwrap()["type"]
                .as_str()
                .unwrap()
                .into()
        };
        events.borrow().iter().map(name).collect()
    }

    /// Runs the client against `server` until the client gives up.
    async fn run<F: Future<Output = ()>>(
        server: impl FnOnce(TcpListener, String) -> F,
    ) -> (Error, RefCell<Vec<Event>>) {
        run_as(false, server).await
    }

    async fn run_as<F: Future<Output = ()>>(
        user: bool,
        server: impl FnOnce(TcpListener, String) -> F,
    ) -> (Error, RefCell<Vec<Event>>) {
        let account = Account {
            token: "abc".into(),
            user,
            stealth: false,
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let events = RefCell::new(Vec::new());
        let identity = Identity::with_build(&account, 1);
        let (guild, active_guild) = watch::channel(None);
        guild.send_replace(Some(9));
        let client = listen(&url, &identity, active_guild, |event| {
            events.borrow_mut().push(event)
        });
        let both = async { tokio::join!(client, server(listener, url.clone())) };
        let (error, ()) = timeout(Duration::from_secs(20), both).await.unwrap();
        (error, events)
    }

    #[tokio::test]
    async fn resumes_after_a_drop_and_starts_over_when_the_session_is_gone() {
        let (error, events) = run(|listener, url| async move {
            let (mut socket, login) = accept(&listener, 60_000).await;
            assert_eq!(login["op"], 2);
            assert_eq!(login["d"]["token"], "abc");
            send(&mut socket, ready(&url)).await;
            send(
                &mut socket,
                json!({"op": 0, "s": 2, "t": "GUILD_CREATE", "d": {
                    "id": "9", "name": "Lab", "icon": null,
                    "channels": [{"id": "5", "type": 0, "name": "general", "position": 0}]
                }}),
            )
            .await;
            send(&mut socket, json!({"op": 1})).await;
            assert_eq!(receive(&mut socket).await, json!({"op": 1, "d": 2}));
            drop(socket);

            let (mut socket, login) = accept(&listener, 60_000).await;
            assert_eq!(
                login,
                json!({"op": 6, "d": {"token": "abc", "session_id": "s1", "seq": 2}})
            );
            send(
                &mut socket,
                json!({"op": 0, "s": 3, "t": "RESUMED", "d": {}}),
            )
            .await;
            send(&mut socket, json!({"op": 9, "d": false})).await;

            let (socket, login) = accept(&listener, 60_000).await;
            assert_eq!(login["op"], 2);
            close(socket, 4004).await;
        })
        .await;
        assert!(matches!(error, Error::InvalidToken));
        assert_eq!(
            names(&events),
            [
                "ready",
                "guildSaved",
                "reconnecting",
                "resumed",
                "reconnecting"
            ]
        );
    }

    #[tokio::test]
    async fn resumes_elsewhere_when_the_resume_host_is_gone() {
        run(|listener, _| async move {
            let (mut socket, _) = accept(&listener, 60_000).await;
            send(&mut socket, ready("ws://127.0.0.1:1")).await;
            drop(socket);
            let (socket, login) = accept(&listener, 60_000).await;
            assert_eq!(login["op"], 6);
            close(socket, 4004).await;
        })
        .await;
    }

    #[tokio::test]
    async fn a_user_account_gets_everything_at_once_and_watches_a_server() {
        let (_, events) = run_as(true, |listener, url| async move {
            let (mut socket, login) = accept(&listener, 60_000).await;
            assert_eq!(login["d"]["capabilities"], CHANNEL_OBFUSCATION);
            assert!(login["d"].get("intents").is_none());
            let user = |id: &str| json!({"id": id, "username": "nova"});
            let ready = json!({"op": 0, "s": 1, "t": "READY", "d": {
                "session_id": "s1", "resume_gateway_url": url, "user": user("1"),
                "private_channels": [{"id": "7", "type": 1, "recipients": [user("2")]}],
                "relationships": [
                    {"id": "2", "type": 1, "user": user("2"), "nickname": null},
                    {"id": "broken"}
                ],
                "read_state": [
                    {"id": "7", "last_message_id": 0, "mention_count": 2},
                    {"id": "1", "read_state_type": 2, "last_acked_id": "5"}
                ],
                "user_guild_settings": [{
                    "guild_id": null, "muted": false, "mute_config": null,
                    "message_notifications": 3, "channel_overrides": []
                }],
                "guilds": [
                    {"id": "8", "unavailable": true},
                    {"id": "9", "name": "Lab", "channels": [
                        {"id": "5", "type": 0, "name": "general"},
                        {"id": "6", "type": 0, "name": "___hidden___", "flags": 1 << 17}
                    ]}
                ]
            }});
            send(&mut socket, ready).await;
            let watch = receive(&mut socket).await;
            assert_eq!(watch["op"], 37);
            assert_eq!(watch["d"]["subscriptions"]["9"]["typing"], true);
            close(socket, 4004).await;
        })
        .await;
        assert_eq!(names(&events), ["ready", "guildSaved"]);
        let events = serde_json::to_value(events.into_inner()).unwrap();
        assert_eq!(events[0]["relationships"].as_array().unwrap().len(), 1);
        assert_eq!(events[0]["read_states"].as_array().unwrap().len(), 1);
        assert_eq!(events[0]["read_states"][0]["last_message_id"], "0");
        assert_eq!(events[0]["settings"][0]["message_notifications"], 3);
        assert_eq!(events[1]["channels"].as_array().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn reconnects_when_heartbeats_go_unanswered() {
        run(|listener, _| async move {
            let (mut socket, _) = accept(&listener, 100).await;
            assert_eq!(receive(&mut socket).await["op"], 1);
            // Never acknowledged, so the client has to come back by itself.
            let (socket, _) = accept(&listener, 60_000).await;
            close(socket, 4004).await;
        })
        .await;
    }

    #[tokio::test]
    async fn continues_without_message_text_when_that_is_not_allowed() {
        let (error, events) = run(|listener, _| async move {
            let (socket, login) = accept(&listener, 60_000).await;
            let intents = login["d"]["intents"].as_u64().unwrap();
            assert_ne!(intents & u64::from(MESSAGE_CONTENT), 0);
            close(socket, 4014).await;
            let (socket, login) = accept(&listener, 60_000).await;
            let intents = login["d"]["intents"].as_u64().unwrap();
            assert_eq!(intents & u64::from(MESSAGE_CONTENT), 0);
            close(socket, 4014).await;
        })
        .await;
        assert!(matches!(error, Error::Closed(4014)));
        assert_eq!(names(&events)[0], "messageContentDisabled");
    }

    #[test]
    fn threads_and_reactions_are_read() {
        let thread = json!({"id": "3", "type": 11, "parent_id": "2", "name": "Lens",
            "thread_metadata": {"archived": false}});
        let sync = json!({"guild_id": "1", "threads": [thread], "members": []});
        let events = parse("THREAD_LIST_SYNC", sync).unwrap();
        assert!(matches!(
            &events[..],
            [Event::ThreadsSynced { parent_ids: None, threads, .. }] if threads.len() == 1
        ));
        let gone = json!({"channel_id": "2", "message_id": "4"});
        let events = parse("MESSAGE_REACTION_REMOVE_ALL", gone).unwrap();
        assert!(matches!(
            events[..],
            [Event::ReactionsCleared { emoji: None, .. }]
        ));
    }

    #[test]
    fn an_outage_does_not_remove_a_server() {
        let outage = json!({"id": "9", "unavailable": true});
        assert!(parse("GUILD_DELETE", outage).unwrap().is_empty());
        let removed = parse("GUILD_DELETE", json!({"id": "9"})).unwrap();
        assert!(matches!(removed[..], [Event::GuildRemoved { .. }]));
    }
}
