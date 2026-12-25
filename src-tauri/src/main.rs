// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};

use astrocord_discord::{Account, Client, Event, Message, Settings, SettingsChange};
use keyring::Entry;
use serde::Serialize;
use tauri::{
    State,
    async_runtime::{JoinHandle, spawn, spawn_blocking},
    ipc::Channel,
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
            mark_read,
            watch_guild,
            change_settings
        ])
        .run(tauri::generate_context!())
        .expect("could not start AstroCord");
}
