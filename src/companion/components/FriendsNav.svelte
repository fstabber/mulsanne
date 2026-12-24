<script lang="ts">
  import { friendLabel, friends, refreshFriends, watchFriends } from "../../lib/friends.svelte";
  import { nav } from "../nav.svelte";
  import FriendAvatar from "./FriendAvatar.svelte";

  /** Friends in the sidebar, on every page: who's live first, one click from their page. */
  let { collapsed }: { collapsed: boolean } = $props();

  watchFriends();

  const list = $derived(friends.list ?? []);
  const row =
    "flex w-full shrink-0 items-center gap-3 overflow-hidden rounded-md px-3 py-1.5 text-left text-sm whitespace-nowrap transition-colors";
</script>

<section class="mt-3 flex min-h-0 flex-col border-t border-line px-2 pt-3" aria-label="Friends">
  <h2 class={["mb-1.5 px-3 eyebrow text-[11px] whitespace-nowrap transition-opacity duration-150", collapsed && "opacity-0"]}>
    Friends {#if list.length}<span class="text-faint">{list.length}</span>{/if}
  </h2>
  <!-- Padding keeps the live ring from being cut off. -->
  <div class="flex min-h-0 flex-col gap-0.5 overflow-x-hidden overflow-y-auto pb-1 [scrollbar-width:thin]">
    {#each list as f (f.id)}
      {@const open = nav.page === "friend" && nav.friendId === f.id}
      <button
        class={[row, open ? "bg-surface-3 text-fg" : "text-soft hover:bg-surface-2 hover:text-fg"]}
        title={collapsed ? `${friendLabel(f)}${f.live ? " (live)" : ""}` : undefined}
        aria-label="{friendLabel(f)}{f.live ? ', live now' : ''}"
        aria-current={open ? "page" : undefined}
        onclick={() => nav.openFriend(f.id)}
      >
        <span class="-mx-1 flex"><FriendAvatar friend={f} /></span>
        <span class={["min-w-0 flex-1 truncate transition-opacity duration-150", collapsed && "opacity-0"]}>{friendLabel(f)}</span>
        {#if f.live && !collapsed}<span class="font-display text-xs font-bold tracking-[0.08em] text-bad">LIVE</span>{/if}
      </button>
    {/each}
    {#if friends.error && !friends.list}
      <button class={[row, "text-muted hover:bg-surface-2"]} title={friends.error} onclick={refreshFriends}>
        <span class={["truncate transition-opacity duration-150", collapsed && "opacity-0"]}>Couldn't load. Try again</span>
      </button>
    {/if}
    <button
      class={[row, "text-muted hover:bg-surface-2 hover:text-fg"]}
      title={collapsed ? "Add a friend" : undefined}
      aria-label="Add a friend"
      onclick={() => (friends.adding = true)}
    >
      <span class="-mx-1 flex size-[26px] shrink-0 items-center justify-center rounded-full border border-dashed border-faint">
        <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="M6 2v8M2 6h8" /></svg>
      </span>
      <span class={["transition-opacity duration-150", collapsed && "opacity-0"]}>Add a friend</span>
    </button>
  </div>
</section>
