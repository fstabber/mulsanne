<script lang="ts">
  import { config } from "../../lib/config.svelte";
  import { friends } from "../../lib/friends.svelte";
  import { updater } from "../../lib/updater.svelte";
  import type { Friend } from "../../lib/types";
  import { nav } from "../nav.svelte";
  import FriendAvatar from "./FriendAvatar.svelte";

  /** Introduces friends once to people who used Mulsanne before it had them. */

  let dialog: HTMLDialogElement;

  $effect(() => {
    if (updater.friendsIntroOpen) dialog.showModal();
    else dialog.close();
  });

  function leave(then?: () => void) {
    updater.friendsIntroOpen = false;
    then?.();
  }

  // Decoration only.
  const example = (id: string, name: string, live: string | null = null): Friend => ({ id, name, nickname: null, sessions: 0, records: 0, live });
  const EXAMPLES = [example("f2", "T K"), example("f1", "M H", "live"), example("f3", "A")];

  const POINTS = [
    {
      title: "Add someone with a link",
      text: "Send an invite link. Once they've used it, you're in each other's sidebar.",
      icon: "M10 14a4 4 0 0 0 6 .4l3-3a4 4 0 0 0-5.7-5.7l-1 1 M14 10a4 4 0 0 0-6-.4l-3 3a4 4 0 0 0 5.7 5.7l1-1",
    },
    {
      title: "Choose what they see",
      text: "Sessions, records and live timing are separate choices. Friends see nothing until you share it.",
      icon: "M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z",
    },
    {
      title: "Share one session with anyone",
      text: "In Sessions, Share… can also make a link that opens in any browser.",
      icon: "M12 15V4 M8 7.5 12 3.5l4 4 M5 12v7h14v-7",
    },
  ];
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="friends-intro-title"
  class="m-auto max-h-[calc(100vh-3rem)] w-[min(32rem,calc(100vw-3rem))] overflow-hidden rounded-xl border border-line bg-surface p-0 text-fg shadow-2xl backdrop:bg-black/70"
  onclose={() => (updater.friendsIntroOpen = false)}
>
  <div class="flex max-h-[calc(100vh-3rem-2px)] flex-col">
    <header class="relative shrink-0 overflow-hidden border-b border-line p-6">
      <div class="absolute inset-y-0 right-0 w-1/2 bg-linear-to-r from-accent/40 to-accent/5 [clip-path:polygon(28%_0,100%_0,100%_100%,0_100%)]" aria-hidden="true"></div>
      <div class="relative flex items-center justify-between gap-6">
        <div>
          <div class="mb-1.5 eyebrow text-accent-hi">New in Mulsanne</div>
          <h2 id="friends-intro-title" class="page-title">Friends</h2>
        </div>
        <div class="flex shrink-0 items-center gap-3 pr-2" aria-hidden="true">
          {#each EXAMPLES as friend (friend.id)}<FriendAvatar {friend} size={friend.live ? 52 : 40} />{/each}
        </div>
      </div>
    </header>

    <div class="min-h-0 overflow-y-auto p-6 text-sm">
      <p class="text-soft">See what your friends drive and compare times. Still no account.</p>
      <ul class="mt-5 space-y-4">
        {#each POINTS as p (p.title)}
          <li class="flex gap-3.5">
            <svg class="mt-0.5 size-5 shrink-0 text-accent-hi" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={p.icon} /></svg>
            <div>
              <div class="font-medium">{p.title}</div>
              <p class="mt-0.5 text-muted">{p.text}</p>
            </div>
          </li>
        {/each}
      </ul>
      <p class="mt-5 rounded-lg bg-surface-2 px-4 py-3 text-muted">
        {#if config.value.online.enabled}
          Your rankings settings haven't changed. They're now under
          <button class="text-accent-hi underline underline-offset-2 hover:text-fg" onclick={() => leave(() => nav.openSharingSettings())}>Sharing &amp; privacy</button>.
        {:else}
          Online features are still off. They turn on only when you choose to, for example by adding a friend.
        {/if}
      </p>
    </div>

    <footer class="flex shrink-0 items-center gap-2 border-t border-line bg-bg/40 px-6 py-4">
      {#if updater.changelog.length}
        <button class="-ml-2 btn-link text-muted hover:text-fg" onclick={() => leave(() => (updater.changelogOpen = true))}>All changes</button>
      {/if}
      <button class="ml-auto btn" onclick={() => leave()}>Not now</button>
      <!-- Otherwise the link in the text above gets the focus. -->
      <!-- svelte-ignore a11y_autofocus -->
      <button class="btn btn-primary" autofocus onclick={() => leave(() => (friends.adding = true))}>Add a friend</button>
    </footer>
  </div>
</dialog>
