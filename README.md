# AstroCord

A Discord client built from scratch in Rust, with [Tauri](https://tauri.app) and its own UI. It does not load the Discord client or web UI.

AstroCord is at an early stage. You can sign in with a bot or a user account to read and write messages in servers and threads, with replies, reactions, files, mentions and markdown. User accounts also get friends, direct messages, unread markers and notification settings. The [roadmap](ROADMAP.md) shows what comes next.

For a bot to see message text, turn on Message Content Intent on the Bot page in the Discord Developer Portal.

> Discord does not allow third-party clients for user accounts. Using one can get your account banned. Bot accounts are fine.

Stealth mode is an option for user accounts. It sends the user agent and client properties of the official web client instead of our own. Discord may still notice that you use another client.

## Development

You need Rust, Node.js 22 or later, and the [Tauri system dependencies](https://v2.tauri.app/start/prerequisites/).

```bash
npm install
npm run tauri dev
```

Run the tests with `cargo test --workspace` and `npm test`, and make a release build with `npm run tauri build`.

## Layout

- `crates/discord`: the Discord API client, independent of Tauri
- `src-tauri`: the desktop app that connects the UI to that crate
- `src`: the UI, written in Svelte

## License

[GPL-3.0](LICENSE). The files in `.claude/skills` have their own licenses.
