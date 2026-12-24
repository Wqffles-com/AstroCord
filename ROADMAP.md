# Roadmap

Each milestone ends with something you can use. The order can change, and there are no dates.

## 0. Project setup

- [x] Rust workspace with a Discord crate that does not depend on Tauri
- [x] Tauri app with our own UI
- [x] Check a bot token against Discord

## 1. Read along as a bot

- [ ] Gateway connection with heartbeat, resume and reconnect
- [ ] Server and channel lists
- [ ] Message history and live messages
- [ ] Token stored in the system keychain

## 2. User accounts

Discord does not allow third-party clients for user accounts, and using one can get an account banned. The app will say so before anyone signs in.

- [ ] Sign in with a user account
- [ ] Friends, unread state and notification settings

## 3. Take part

- [ ] Send, edit, delete and reply to messages
- [ ] Markdown, mentions, emoji and reactions
- [ ] Attachments and embeds
- [ ] Direct messages and threads
- [ ] REST rate limits handled for every request

## 4. Daily use

- [ ] Member list and roles
- [ ] Search in loaded messages, and a quick switcher
- [ ] Desktop notifications
- [ ] Several accounts side by side
- [ ] Installers for Windows, macOS and Linux

## 5. Voice

- [ ] Join voice channels, speak and listen, with Discord's end-to-end encryption
- [ ] Watch and share screens
