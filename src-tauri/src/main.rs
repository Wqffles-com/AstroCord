// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};

use astrocord_discord::{
    Account, Channel as DiscordChannel, Client, Event, File, Message, Settings, SettingsChange,
};
use keyring::Entry;
use serde::{Deserialize, Serialize};
use tauri::{
    State,
    async_runtime::{JoinHandle, spawn, spawn_blocking},
    ipc::{Channel, InvokeBody, Request},
};

#[derive(Default)]
struct App {
    session: Mutex<Option<Session>>,
}

impl App {
    fn client(&self) -> Result<Arc<Client>, String> {
        match &*self.session.lock().unwrap() {
            Some(session) => Ok(session.client.clone()),
            None => Err("AstroCord is not connected.".into()),
        }
    }
}

struct Session {
    client: Arc<Client>,
    listener: JoinHandle<()>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.listener.abort();
    }
}

#[derive(Clone, Serialize)]
#[serde(untagged)]
enum Update {
    Event(Arc<Event>),
    Stopped {
        #[serde(rename = "type")]
        kind: &'static str,
        reason: String,
    },
}

/// The keychain can wait for the user to unlock it, so it gets its own thread.
async fn keychain<T: Send + 'static>(
    action: impl FnOnce(Entry) -> keyring::Result<T> + Send + 'static,
) -> keyring::Result<T> {
    spawn_blocking(move || Entry::new("cc.astrolink.astrocord", "bot-token").and_then(action))
        .await
        .expect("the keychain task panicked")
}

fn start(app: &App, client: Client, updates: Channel<Update>) {
    let client = Arc::new(client);
    let listener = spawn({
        let client = client.clone();
        async move {
            // Sending fails only when the window is gone, and then the app stops too.
            let send = |update| _ = updates.send(update);
            let error = client
                .listen(|event| send(Update::Event(Arc::new(event))))
                .await;
            send(Update::Stopped {
                kind: "stopped",
                reason: error.to_string(),
            });
        }
    });
    *app.session.lock().unwrap() = Some(Session { client, listener });
}

fn text(error: impl ToString) -> String {
    error.to_string()
}

fn id(id: String) -> Result<u64, String> {
    id.parse().map_err(|_| "Unknown ID.".into())
}

/// Connects with a new account. Returns whether it was saved.
#[tauri::command]
async fn connect(
    app: State<'_, App>,
    account: Account,
    updates: Channel<Update>,
) -> Result<bool, String> {
    let client = Client::new(&account).await.map_err(text)?;
    client.current_user().await.map_err(text)?;
    let secret = serde_json::to_string(&account).map_err(text)?;
    let saved = keychain(move |entry| entry.set_password(&secret)).await;
    start(&app, client, updates);
    Ok(saved.is_ok())
}

/// Connects with the saved account. Returns false when there is none.
#[tauri::command]
async fn connect_saved(app: State<'_, App>, updates: Channel<Update>) -> Result<bool, String> {
    let Ok(secret) = keychain(|entry| entry.get_password()).await else {
        return Ok(false);
    };
    // Version 0.1.0 saved only the token of a bot.
    let account = serde_json::from_str(&secret).unwrap_or(Account {
        token: secret,
        user: false,
        stealth: false,
    });
    let client = Client::new(&account).await.map_err(text)?;
    start(&app, client, updates);
    Ok(true)
}

#[tauri::command]
async fn disconnect(app: State<'_, App>) -> Result<(), String> {
    *app.session.lock().unwrap() = None;
    match keychain(|entry| entry.delete_credential()).await {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err("Could not remove the token from your system keychain. Remove the AstroCord entry there yourself.".into()),
    }
}

#[tauri::command]
async fn messages(
    app: State<'_, App>,
    channel_id: String,
    before: Option<String>,
) -> Result<Vec<Message>, String> {
    let before = before.map(id).transpose()?;
    app.client()?
        .messages(id(channel_id)?, before)
        .await
        .map_err(text)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Outgoing {
    channel_id: String,
    content: String,
    reply_to: Option<String>,
    files: Vec<OutgoingFile>,
}

#[derive(Deserialize)]
struct OutgoingFile {
    name: String,
    size: usize,
}

/// Splits what the UI sends: the length of the JSON in 4 bytes, the JSON, then the files.
/// File contents as JSON would be slow and take several times the memory.
fn unpack(body: &[u8]) -> Option<(Outgoing, Vec<File>)> {
    let (length, rest) = body.split_first_chunk()?;
    let (head, mut rest) = rest.split_at_checked(u32::from_le_bytes(*length) as usize)?;
    let mut message: Outgoing = serde_json::from_slice(head).ok()?;
    let mut files = Vec::new();
    for OutgoingFile { name, size } in message.files.drain(..) {
        let (data, others) = rest.split_at_checked(size)?;
        files.push(File {
            name,
            data: data.into(),
        });
        rest = others;
    }
    Some((message, files))
}

#[tauri::command]
async fn send_message(app: State<'_, App>, request: Request<'_>) -> Result<Message, String> {
    let unpacked = match request.body() {
        InvokeBody::Raw(body) => unpack(body),
        // Tauri falls back to JSON where its own protocol is not available.
        InvokeBody::Json(body) => serde_json::from_value::<Vec<u8>>(body.clone())
            .ok()
            .and_then(|body| unpack(&body)),
    };
    let (message, files) = unpacked.ok_or("AstroCord could not read this message.")?;
    let reply_to = message.reply_to.map(id).transpose()?;
    app.client()?
        .send_message(id(message.channel_id)?, &message.content, reply_to, &files)
        .await
        .map_err(text)
}

#[tauri::command]
async fn edit_message(
    app: State<'_, App>,
    channel_id: String,
    message_id: String,
    content: String,
) -> Result<Message, String> {
    app.client()?
        .edit_message(id(channel_id)?, id(message_id)?, &content)
        .await
        .map_err(text)
}

#[tauri::command]
async fn delete_message(
    app: State<'_, App>,
    channel_id: String,
    message_id: String,
) -> Result<(), String> {
    app.client()?
        .delete_message(id(channel_id)?, id(message_id)?)
        .await
        .map_err(text)
}

#[tauri::command]
async fn react(
    app: State<'_, App>,
    channel_id: String,
    message_id: String,
    emoji: String,
    add: bool,
) -> Result<(), String> {
    app.client()?
        .react(id(channel_id)?, id(message_id)?, &emoji, add)
        .await
        .map_err(text)
}

#[tauri::command]
async fn open_conversation(app: State<'_, App>, user_id: String) -> Result<DiscordChannel, String> {
    app.client()?
        .open_conversation(id(user_id)?)
        .await
        .map_err(text)
}

/// Opens a link from a message in the default browser.
#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    // Anyone can post a link, so never start another kind of program with it.
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("AstroCord only opens web links.".into());
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(text)
}

#[tauri::command]
async fn mark_read(
    app: State<'_, App>,
    channel_id: String,
    message_id: String,
) -> Result<(), String> {
    app.client()?
        .mark_read(id(channel_id)?, id(message_id)?)
        .await
        .map_err(text)
}

#[tauri::command]
fn watch_guild(app: State<'_, App>, guild_id: String) -> Result<(), String> {
    app.client()?.watch_guild(id(guild_id)?);
    Ok(())
}

#[tauri::command]
async fn change_settings(
    app: State<'_, App>,
    guild_id: Option<String>,
    channel_id: Option<String>,
    change: SettingsChange,
) -> Result<Settings, String> {
    let guild_id = guild_id.map(id).transpose()?;
    let channel_id = channel_id.map(id).transpose()?;
    app.client()?
        .change_settings(guild_id, channel_id, change)
        .await
        .map_err(text)
}

fn main() {
    tauri::Builder::default()
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            connect,
            connect_saved,
            disconnect,
            messages,
            send_message,
            edit_message,
            delete_message,
            react,
            open_conversation,
            open_link,
            mark_read,
            watch_guild,
            change_settings
        ])
        .run(tauri::generate_context!())
        .expect("could not start AstroCord");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_a_message_with_files() {
        let head = br#"{"channelId":"7","content":"hi","replyTo":null,"files":[{"name":"a","size":2},{"name":"b","size":1}]}"#;
        let mut body = (head.len() as u32).to_le_bytes().to_vec();
        body.extend(head);
        body.extend(b"xyz");
        let (message, files) = unpack(&body).unwrap();
        assert_eq!(message.content, "hi");
        assert_eq!(files[0].data, b"xy");
        assert_eq!(files[1].data, b"z");
        // A file that was cut off must not be sent.
        assert!(unpack(&body[..body.len() - 1]).is_none());
        assert!(unpack(b"").is_none());
    }
}
