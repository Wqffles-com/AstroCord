import { Channel as Updates, invoke } from "@tauri-apps/api/core";

export type User = { id: string; username: string; global_name: string | null; avatar: string | null };
export type Guild = { id: string; name: string; icon: string | null };
export type Channel = {
  id: string;
  type: number;
  guild_id: string | null;
  name: string | null;
  position: number;
  parent_id: string | null;
};
export type Message = {
  id: string;
  channel_id: string;
  author: User;
  content: string;
  timestamp: string;
  edited_timestamp: string | null;
  attachments: { filename: string }[];
  embeds: { title: string | null; description: string | null }[];
};

type Update =
  | { type: "ready"; user: User }
  | { type: "resumed" | "reconnecting" | "messageContentDisabled" }
  | { type: "guildSaved"; guild: Guild; channels: Channel[] | null }
  | { type: "guildRemoved"; id: string }
  | { type: "channelSaved" | "channelRemoved"; channel: Channel }
  | { type: "messageCreated" | "messageUpdated"; message: Message }
  | { type: "messagesRemoved"; channel_id: string; ids: string[] }
  | { type: "stopped"; reason: string };

const PAGE = 50;

export const displayName = (user: User) => user.global_name ?? user.username;

export const discord = $state({
  screen: "starting" as "starting" | "login" | "chat",
  loginError: "",
  notSaved: false,
  user: undefined as User | undefined,
  online: false,
  contentDisabled: false,
  guilds: [] as Guild[],
  channels: [] as Channel[],
  channel: undefined as Channel | undefined,
  // Oldest first.
  messages: [] as Message[],
  hasOlder: false,
  loading: false,
  error: "",
});

function save<T extends { id: string }>(list: T[], item: T) {
  const index = list.findIndex(({ id }) => id === item.id);
  if (index < 0) list.push(item);
  else list[index] = item;
}

function apply(update: Update) {
  switch (update.type) {
    case "ready":
      discord.user = update.user;
      discord.online = true;
      discord.guilds = [];
      discord.channels = [];
      // Messages may have been missed since the last session.
      if (discord.channel) open(discord.channel);
      break;
    case "resumed":
      discord.online = true;
      break;
    case "reconnecting":
      discord.online = false;
      break;
    case "messageContentDisabled":
      discord.contentDisabled = true;
      break;
    case "guildSaved": {
      const { guild, channels } = update;
      save(discord.guilds, guild);
      if (channels) {
        discord.channels = discord.channels
          .filter(({ guild_id }) => guild_id !== guild.id)
          .concat(channels.map((channel) => ({ ...channel, guild_id: guild.id })));
      }
      break;
    }
    case "guildRemoved":
      discord.guilds = discord.guilds.filter(({ id }) => id !== update.id);
      discord.channels = discord.channels.filter(({ guild_id }) => guild_id !== update.id);
      if (discord.channel?.guild_id === update.id) close();
      break;
    case "channelSaved":
      save(discord.channels, update.channel);
      if (discord.channel?.id === update.channel.id) discord.channel = update.channel;
      break;
    case "channelRemoved":
      discord.channels = discord.channels.filter(({ id }) => id !== update.channel.id);
      if (discord.channel?.id === update.channel.id) close();
      break;
    case "messageCreated":
      if (update.message.channel_id === discord.channel?.id) save(discord.messages, update.message);
      break;
    case "messageUpdated": {
      const index = discord.messages.findIndex(({ id }) => id === update.message.id);
      if (index >= 0) discord.messages[index] = update.message;
      break;
    }
    case "messagesRemoved":
      if (update.channel_id === discord.channel?.id) {
        // In place, because a new array means the channel was opened again.
        for (const id of update.ids) {
          const index = discord.messages.findIndex((message) => message.id === id);
          if (index >= 0) discord.messages.splice(index, 1);
        }
      }
      break;
    case "stopped":
      reset();
      discord.loginError = update.reason;
      break;
  }
}

function reset() {
  close();
  Object.assign(discord, {
    screen: "login",
    loginError: "",
    notSaved: false,
    user: undefined,
    online: false,
    contentDisabled: false,
    guilds: [],
    channels: [],
  });
}

function close() {
  Object.assign(discord, { channel: undefined, messages: [], hasOlder: false, loading: false, error: "" });
}

export async function start() {
  // A failure here must not leave the window empty.
  const connected = await invoke<boolean>("connect_saved", { updates: new Updates(apply) }).catch(() => false);
  // The connection may already have stopped and set an error.
  if (discord.screen === "starting") discord.screen = connected ? "chat" : "login";
}

export async function connect(token: string) {
  const saved = await invoke<boolean>("connect", { token, updates: new Updates(apply) });
  discord.loginError = "";
  discord.notSaved = !saved;
  discord.screen = "chat";
}

export async function disconnect() {
  const wasSaved = !discord.notSaved;
  let error = "";
  await invoke("disconnect").catch((reason) => (error = String(reason)));
  reset();
  if (wasSaved) discord.loginError = error;
}

export function open(channel: Channel) {
  close();
  discord.channel = channel;
  return loadOlder();
}

export async function loadOlder() {
  const channelId = discord.channel?.id;
  // `messages` gets a new array when a channel is opened again, which makes this request outdated.
  const target = discord.messages;
  discord.loading = true;
  discord.error = "";
  const current = () => discord.channel?.id === channelId && discord.messages === target;
  try {
    const page = await invoke<Message[]>("messages", { channelId, before: target[0]?.id });
    if (!current()) return;
    const known = new Set(target.map(({ id }) => id));
    target.unshift(...page.filter(({ id }) => !known.has(id)).reverse());
    discord.hasOlder = page.length === PAGE;
  } catch (reason) {
    if (current()) discord.error = String(reason);
  } finally {
    if (current()) discord.loading = false;
  }
}
