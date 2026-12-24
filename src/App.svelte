<script lang="ts">
  import Chat from "./Chat.svelte";
  import { discord, start } from "./discord.svelte";
  import Login from "./Login.svelte";

  start();
</script>

{#if discord.screen === "chat"}
  <Chat />
{:else if discord.screen === "login"}
  <Login />
{/if}
