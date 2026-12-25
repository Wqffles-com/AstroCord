import { Channel as Updates, invoke } from "@tauri-apps/api/core";

export type User = { id: string; username: string; global_name: string | null; avatar: string | null; bot: boolean };
export type Guild = { id: string; name: string; icon: string | null; default_message_notifications: number };
export type Channel = {
  id: string;
  type: number;
  guild_id: string | null;
  name: string | null;
  position: number;
  parent_id: string | null;
  last_message_id: string | null;
  recipients: User[];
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
  mentions: User[];
  mention_everyone: boolean;
};
export type Relationship = { id: string; type: number; user: User; nickname: string | null };
type ReadState = { id: string; last_message_id: string | null; mention_count: number | null };
type Notifications = {
  muted: boolean;
  mute_config: { end_time: string | null } | null;
  message_notifications: number;
  flags: number;
};
type Settings = Notifications & {
  guild_id: string | null;
  suppress_everyone: boolean;
  channel_overrides: (Notifications & { channel_id: string })[];
};

export const ALL_MESSAGES = 0;
export const ONLY_MENTIONS = 1;
export const NOTHING = 2;
export const INHERIT = 3;
// Text and announcement channels.
const READABLE = [0, 5];
// The key for the settings of direct messages, which belong to no server.
const DIRECT = "@me";

type Update =
  | {
      type: "ready";
      user: User;
      private_channels: Channel[];
      relationships: Relationship[];
      read_states: ReadState[];
      settings: Settings[];
    }
  | { type: "resumed" | "reconnecting" | "messageContentDisabled" }
  | { type: "guildSaved"; guild: Guild; channels: Channel[] | null }
  | { type: "guildRemoved"; id: string }
  | { type: "channelSaved" | "channelRemoved"; channel: Channel }
  | { type: "messageCreated" | "messageUpdated"; message: Message }
  | { type: "messagesRemoved"; channel_id: string; ids: string[] }
  | { type: "channelsUpdated"; channels: Pick<Channel, "id" | "last_message_id">[] }
  | { type: "readStateSaved"; read_state: ReadState }
  | { type: "settingsSaved"; settings: Settings }
  | { type: "relationshipSaved"; relationship: Relationship }
  | { type: "relationshipRemoved"; id: string }
  | { type: "stopped"; reason: string };

const PAGE = 50;

export const displayName = (user: User) => user.global_name ?? user.username;
export const channelName = (channel: Channel) =>
  channel.name || channel.recipients.map(displayName).join(", ") || "Direct message";

export const discord = $state({
  screen: "starting" as "starting" | "login" | "chat",
  loginError: "",
  notSaved: false,
  user: undefined as User | undefined,
  online: false,
  contentDisabled: false,
  guilds: [] as Guild[],
  channels: [] as Channel[],
  relationships: [] as Relationship[],
  readStates: {} as Record<string, ReadState>,
  settings: {} as Record<string, Settings>,
  showFriends: false,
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
      discord.channels = update.private_channels;
      discord.relationships = update.relationships;
      discord.readStates = Object.fromEntries(update.read_states.map((state) => [state.id, state]));
      discord.settings = Object.fromEntries(update.settings.map((s) => [s.guild_id ?? DIRECT, s]));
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
      const known = discord.guilds.some(({ id }) => id === guild.id);
      save(discord.guilds, guild);
      if (channels) {
        if (known) discord.channels = discord.channels.filter(({ guild_id }) => guild_id !== guild.id);
        discord.channels.push(...channels.map((channel) => ({ ...channel, guild_id: guild.id })));
      }
      break;
    }
    case "guildRemoved":
      discord.guilds = discord.guilds.filter(({ id }) => id !== update.id);
      discord.channels = discord.channels.filter(({ guild_id }) => guild_id !== update.id);
      if (discord.channel?.guild_id === update.id) close();
      break;
    case "channelSaved": {
      const known = discord.channels.find(({ id }) => id === update.channel.id);
      // Discord does not send updates when only the last message changed.
      const channel = {
        ...update.channel,
        last_message_id: newest(known?.last_message_id, update.channel.last_message_id),
      };
      save(discord.channels, channel);
      if (discord.channel?.id === channel.id) discord.channel = channel;
      break;
    }
    case "channelRemoved":
      discord.channels = discord.channels.filter(({ id }) => id !== update.channel.id);
      if (discord.channel?.id === update.channel.id) close();
      break;
    case "messageCreated":
      received(update.message);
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
    case "channelsUpdated":
      for (const { id, last_message_id } of update.channels) {
        const channel = discord.channels.find((channel) => channel.id === id);
        if (channel) channel.last_message_id = newest(channel.last_message_id, last_message_id);
      }
      break;
    case "readStateSaved": {
      const { read_state } = update;
      const mention_count = read_state.mention_count ?? discord.readStates[read_state.id]?.mention_count ?? 0;
      discord.readStates[read_state.id] = { ...read_state, mention_count };
      break;
    }
    case "settingsSaved":
      discord.settings[update.settings.guild_id ?? DIRECT] = update.settings;
      break;
    case "relationshipSaved":
      save(discord.relationships, update.relationship);
      break;
    case "relationshipRemoved":
      discord.relationships = discord.relationships.filter(({ id }) => id !== update.id);
      break;
    case "stopped":
      reset();
      discord.loginError = update.reason;
      break;
  }
}

/** The later of two message IDs. They are too large for a number, but longer means later. */
function newest(a: string | null | undefined, b: string | null | undefined) {
  if (!a || !b) return a || b || null;
  return a.length > b.length || (a.length === b.length && a > b) ? a : b;
}

// Discord counts mentions for us only while we are away.
function received(message: Message) {
  const me = discord.user;
  const channel = discord.channels.find(({ id }) => id === message.channel_id);
  if (!me || !channel) return;
  channel.last_message_id = newest(channel.last_message_id, message.id);
  if (me.bot) return;
  const known = discord.readStates[channel.id];
  if (message.author.id === me.id) {
    discord.readStates[channel.id] = { id: channel.id, last_message_id: message.id, mention_count: 0 };
    return;
  }
  // Type 2 is a blocked user.
  if (discord.relationships.some(({ id, type }) => id === message.author.id && type === 2)) return;
  // shortcut: mentions of a role are not counted live, add them when roles are loaded.
  const mentioned =
    message.mentions.some(({ id }) => id === me.id) ||
    (message.mention_everyone && !discord.settings[channel.guild_id ?? DIRECT]?.suppress_everyone) ||
    (!channel.guild_id && !notifications(channel).muted);
  if (!mentioned) return;
  discord.readStates[channel.id] = {
    id: channel.id,
    last_message_id: known?.last_message_id ?? "0",
    mention_count: (known?.mention_count ?? 0) + 1,
  };
}

const isMuted = (own?: Notifications) =>
  !!own?.muted && (!own.mute_config?.end_time || Date.parse(own.mute_config.end_time) > Date.now());

/** The settings of a channel itself and what they add up to together with its server. */
export function notifications(channel: Channel) {
  const server = discord.settings[channel.guild_id ?? DIRECT];
  const override = (id: string | null) => server?.channel_overrides.find(({ channel_id }) => channel_id === id);
  const own = override(channel.id);
  const category = override(channel.parent_id);
  const fallback = discord.guilds.find(({ id }) => id === channel.guild_id)?.default_message_notifications ?? 0;
  // Someone can choose separately when a channel counts as unread. The flags differ for a server.
  const choice = (s: Notifications | undefined, all: number, mentions: number) =>
    s && s.flags & all ? true : s && s.flags & mentions ? false : undefined;
  const levels = [own, category, server].map((s) => s?.message_notifications ?? INHERIT);
  const level = levels.find((level) => level !== INHERIT) ?? fallback;
  return {
    ownMuted: isMuted(own),
    ownLevel: levels[0],
    serverMuted: isMuted(server),
    serverLevel: levels[2] === INHERIT ? fallback : levels[2],
    muted: [own, category, server].some(isMuted),
    showUnread:
      choice(own, 1 << 10, 1 << 9) ??
      choice(category, 1 << 10, 1 << 9) ??
      choice(server, 1 << 11, 1 << 12) ??
      level === ALL_MESSAGES,
  };
}

export function unread(channel: Channel) {
  const state = discord.readStates[channel.id];
  // Discord has no read state for channels that were never opened. Those would all look unread.
  if (!state) return { unread: false, mentions: 0 };
  const { muted, showUnread } = notifications(channel);
  const behind = newest(state.last_message_id, channel.last_message_id) !== state.last_message_id;
  return { unread: behind && !muted && showUnread, mentions: state.mention_count ?? 0 };
}

// Grouped once, because every server needs its own channels.
const byGuild = $derived.by(() => {
  const groups = new Map<string | null, Channel[]>();
  for (const channel of discord.channels) {
    const group = groups.get(channel.guild_id);
    if (group) group.push(channel);
    else groups.set(channel.guild_id, [channel]);
  }
  return groups;
});
export const channelsOf = (guildId: string | null) => byGuild.get(guildId) ?? [];

export function unreadIn(guildId: string | null) {
  const states = channelsOf(guildId)
    .filter((channel) => !guildId || isReadable(channel))
    .map(unread);
  return {
    unread: states.some(({ unread }) => unread),
    mentions: states.reduce((sum, { mentions }) => sum + mentions, 0),
  };
}

export const isReadable = ({ type }: Channel) => READABLE.includes(type);

/** Tells Discord that the open channel has been read to the end. */
export function markRead() {
  const { user, messages } = discord;
  // `discord.channel` can be an older copy.
  const channel = discord.channels.find(({ id }) => id === discord.channel?.id);
  if (!channel || !user || user.bot || discord.loading || (discord.error && !messages.length)) return;
  const last = newest(channel.last_message_id, messages.at(-1)?.id);
  const state = discord.readStates[channel.id];
  if (!last || (state && !state.mention_count && newest(state.last_message_id, last) === state.last_message_id)) return;
  discord.readStates[channel.id] = { id: channel.id, last_message_id: last, mention_count: 0 };
  // If this fails, Discord's own state returns with the next connection.
  invoke("mark_read", { channelId: channel.id, messageId: last }).catch(() => {});
}

export async function changeSettings(
  channel: Channel,
  scope: "server" | "channel",
  change: { muted: boolean } | { level: number },
) {
  const settings = await invoke<Settings>("change_settings", {
    guildId: channel.guild_id,
    channelId: scope === "channel" ? channel.id : null,
    change,
  });
  discord.settings[channel.guild_id ?? DIRECT] = settings;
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
    relationships: [],
    readStates: {},
    settings: {},
    showFriends: false,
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

export type Account = { token: string; user: boolean; stealth: boolean };

export async function connect(account: Account) {
  const saved = await invoke<boolean>("connect", { account, updates: new Updates(apply) });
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
  discord.showFriends = false;
  discord.channel = channel;
  if (channel.guild_id) invoke("watch_guild", { guildId: channel.guild_id }).catch(() => {});
  return loadOlder();
}

export function openFriends() {
  close();
  discord.showFriends = true;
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
