// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};

use astrocord_discord::{Client, Event, Message};
use keyring::Entry;
use serde::Serialize;
use tauri::{
    State,
    async_runtime::{JoinHandle, spawn, spawn_blocking},
    ipc::Channel,
};

struct App {
    client: Arc<Client>,
    session: Mutex<Option<Session>>,
}

struct Session {
    token: String,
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

fn start(app: &App, token: String, updates: Channel<Update>) {
    let client = app.client.clone();
    let listener = spawn({
        let token = token.clone();
        async move {
            // Sending fails only when the window is gone, and then the app stops too.
            let send = |update| _ = updates.send(update);
            let error = client
                .listen(&token, |event| send(Update::Event(Arc::new(event))))
                .await;
            send(Update::Stopped {
                kind: "stopped",
                reason: error.to_string(),
            });
        }
    });
    *app.session.lock().unwrap() = Some(Session { token, listener });
}

/// Connects with a new token. Returns whether the token was saved.
#[tauri::command]
async fn connect(
    app: State<'_, App>,
    token: String,
    updates: Channel<Update>,
) -> Result<bool, String> {
    let token = token.trim().to_owned();
    app.client
        .current_bot(&token)
        .await
        .map_err(|error| error.to_string())?;
    let secret = token.clone();
    let saved = keychain(move |entry| entry.set_password(&secret)).await;
    start(&app, token, updates);
    Ok(saved.is_ok())
}

/// Connects with the saved token. Returns false when there is none.
#[tauri::command]
async fn connect_saved(app: State<'_, App>, updates: Channel<Update>) -> Result<bool, String> {
    let Ok(token) = keychain(|entry| entry.get_password()).await else {
        return Ok(false);
    };
    start(&app, token, updates);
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
    let id = |id: String| id.parse::<u64>().map_err(|_| "Unknown channel or message.");
    let token = match &*app.session.lock().unwrap() {
        Some(session) => session.token.clone(),
        None => return Err("AstroCord is not connected.".into()),
    };
    app.client
        .messages(&token, id(channel_id)?, before.map(id).transpose()?)
        .await
        .map_err(|error| error.to_string())
}

fn main() {
    tauri::Builder::default()
        .manage(App {
            client: Arc::new(Client::new().expect("could not create the HTTP client")),
            session: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            connect,
            connect_saved,
            disconnect,
            messages
        ])
        .run(tauri::generate_context!())
        .expect("could not start AstroCord");
}
