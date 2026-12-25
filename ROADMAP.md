# Roadmap

Each milestone ends with something you can use. The order can change, and there are no dates.

## 0. Project setup

- [x] Rust workspace with a Discord crate that does not depend on Tauri
- [x] Tauri app with our own UI
- [x] Check a bot token against Discord

## 1. Read along as a bot

- [x] Gateway connection with heartbeat, resume and reconnect
- [x] Server and channel lists
- [x] Message history and live messages
- [x] Token stored in the system keychain

## 2. User accounts

Discord does not allow third-party clients for user accounts, and using one can get an account banned. The app says so before anyone signs in.

- [x] Sign in with a user account
- [x] Stealth mode: an optional setting that sends the user agent and client properties of the official client. It cannot promise that Discord will not notice
- [x] Friends, unread state and notification settings

## 3. Take part

- [ ] Send, edit, delete and reply to messages
- [ ] Markdown, mentions, emoji and reactions
- [ ] Attachments and embeds
- [ ] Threads, and new conversations with friends
- [ ] REST rate limits handled for every request

## 4. Daily use

- [ ] Member list and roles
- [ ] Hide channels a bot cannot read
- [ ] Search in loaded messages, and a quick switcher
- [ ] Desktop notifications
- [ ] Several accounts side by side
- [ ] Installers for Windows, macOS and Linux

## 5. Voice

- [ ] Join voice channels, speak and listen, with Discord's end-to-end encryption
- [ ] Watch and share screens
