<script lang="ts">
  import Avatar from "./Avatar.svelte";
  import { discord, displayName, openConversation, type Relationship } from "./discord.svelte";

  const GROUPS = [
    { type: 3, title: "Requests for you" },
    { type: 4, title: "Requests you sent" },
    { type: 1, title: "Friends" },
  ];

  const name = ({ nickname, user }: Relationship) => nickname ?? displayName(user);
  const inGroup = (type: number) =>
    discord.relationships.filter((r) => r.type === type).sort((a, b) => name(a).localeCompare(name(b)));

  let opening = false;
  let error = $state("");

  async function message(id: string) {
    if (opening) return;
    opening = true;
    error = "";
    try {
      await openConversation(id);
    } catch (reason) {
      error = String(reason);
    } finally {
      opening = false;
    }
  }
</script>

<header><h1>Friends</h1></header>
<section>
  <p class="error" role="alert">{error}</p>
  {#each GROUPS as { type, title } (type)}
    {const people = $derived(inGroup(type))}
    {#if people.length}
      <h2>{title}</h2>
      <ul>
        {#each people as person (person.id)}
          <li>
            <span class="avatar">
              <Avatar name={name(person)} path={person.user.avatar && `avatars/${person.id}/${person.user.avatar}`} />
            </span>
            <span class="who">
              <strong>{name(person)}</strong>
              <span>{person.user.username}</span>
            </span>
            {#if type === 1}<button onclick={() => message(person.id)}>Message</button>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/each}
  {#if !GROUPS.some(({ type }) => inGroup(type).length)}<p>No friends to show</p>{/if}
</section>

<style>
  header {
    display: flex;
    flex: none;
    align-items: center;
    height: 64px;
    padding: 0 24px;
    border-bottom: 1px solid var(--line);
  }

  h1 {
    margin: 0;
    font-size: 18px;
    font-weight: 500;
  }

  section {
    flex: 1;
    min-height: 0;
    padding: 24px;
    overflow-y: auto;
  }

  h2 {
    margin: 0 0 8px;
    color: var(--muted);
    font-size: 14px;
    font-weight: 400;
  }

  ul {
    max-width: 720px;
    margin: 0 0 24px;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    gap: 12px;
    align-items: center;
    min-height: 56px;
  }

  .avatar {
    flex: none;
    width: 36px;
  }

  .who {
    display: grid;
    flex: 1;
    min-width: 0;
    line-height: 20px;
  }

  strong,
  .who span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  strong {
    font-weight: 500;
  }

  .who span,
  p {
    color: var(--muted);
    font-size: 14px;
  }

  p {
    margin: 0;
  }

  .error {
    color: var(--error);
  }

  .error:not(:empty) {
    margin-bottom: 16px;
  }

  button {
    flex: none;
    height: 36px;
    padding: 0 16px;
    border: 0;
    border-radius: 8px;
    background: var(--raised);
    cursor: pointer;
  }
</style>
