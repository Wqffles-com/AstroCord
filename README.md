# AstroCord

A Discord client built from scratch in Rust, with [Tauri](https://tauri.app) and its own UI. It does not load the Discord client or web UI.

AstroCord is at an early stage. For now it can check whether a bot token works. Servers, channels and live messages come next: see the [roadmap](ROADMAP.md).

> Discord does not allow third-party clients for user accounts. Using one can get your account banned. Bot accounts are fine.

## Development

You need Rust, Node.js 22 or later, and the [Tauri system dependencies](https://v2.tauri.app/start/prerequisites/).

```bash
npm install
npm run tauri dev
```

Run the tests with `cargo test --workspace` and make a release build with `npm run tauri build`.

## Layout

- `crates/discord`: the Discord API client, independent of Tauri
- `src-tauri`: the desktop app that connects the UI to that crate
- `src`: the UI, written in Svelte

## License

[GPL-3.0](LICENSE). The files in `.claude/skills` have their own licenses.
