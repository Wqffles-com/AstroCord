// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use astrocord_discord::{Client, User};
use tauri::State;

#[tauri::command]
async fn check_bot_token(client: State<'_, Client>, token: String) -> Result<User, String> {
    client
        .current_bot(&token)
        .await
        .map_err(|error| error.to_string())
}

fn main() {
    tauri::Builder::default()
        .manage(Client::new().expect("could not create the HTTP client"))
        .invoke_handler(tauri::generate_handler![check_bot_token])
        .run(tauri::generate_context!())
        .expect("could not start AstroCord");
}
