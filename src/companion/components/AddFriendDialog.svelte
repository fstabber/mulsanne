<script lang="ts">
  import { api } from "../../lib/api";
  import { dateOnly } from "../../lib/format";
  import { friends, refreshFriends } from "../../lib/friends.svelte";
  import { ensureIdentity } from "../../lib/identity.svelte";
  import type { FriendInvite } from "../../lib/types";
  import { nav } from "../nav.svelte";

  /** Adds a friend by link: send one, or paste one. There is no search. Opened with `friends.adding`. */
  const open = $derived(friends.adding);
  const onclose = () => (friends.adding = false);

  let dialog: HTMLDialogElement;
  let invite = $state<FriendInvite | null>(null);
  let pasted = $state("");
  let busy = $state(false);
  let error = $state("");
  let copied = $state(false);

  $effect(() => {
    if (open) {
      invite = null;
      pasted = "";
      error = "";
      copied = false;
      if (!dialog.open) dialog.showModal();
    } else if (dialog.open) dialog.close();
  });

  async function act(action: () => Promise<unknown>) {
    busy = true;
    error = "";
    try {
      if (await ensureIdentity()) await action();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  const create = () =>
    act(async () => {
      invite = await api.friendsInvite();
      await copy();
      await refreshFriends();
    });
  const cancelAll = () =>
    act(async () => {
      await api.friendsCancelInvites();
      invite = null;
      await refreshFriends();
    });
  const accept = () =>
    act(async () => {
      const friend = await api.friendsAccept(pasted);
      await refreshFriends();
      friends.adding = false;
      nav.openFriend(friend.id);
    });

  async function copy() {
    if (!invite) return;
    // The link is on screen, so failing to copy it is no error.
    copied = await navigator.clipboard.writeText(invite.url).then(() => true, () => false);
    setTimeout(() => (copied = false), 2000);
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="add-friend-title"
  class="m-auto w-[min(32rem,calc(100vw-3rem))] overflow-hidden rounded-xl border border-line bg-surface p-0 text-fg shadow-2xl backdrop:bg-black/70"
  {onclose}
>
  <header class="border-b border-line p-6">
    <h2 id="add-friend-title" class="section-title">Add a friend</h2>
    <p class="mt-1 text-sm text-muted">You each see only what the other chooses to share with friends. That's nothing until you say so.</p>
  </header>
  <div class="divide-y divide-line text-sm">
    <section class="p-6">
      <h3 class="font-medium">Invite someone</h3>
      <p class="mt-0.5 text-muted">Send them a link. It works once, for 7 days, and whoever uses it becomes your friend.</p>
      {#if invite}
        <div class="mt-3 flex items-center gap-1 rounded-lg bg-surface-2 py-1 pr-1 pl-3">
          <span class="min-w-0 flex-1 truncate font-mono text-xs select-text" title={invite.url}>{invite.url.replace("https://", "")}</span>
          <button class="btn-link text-accent-hi" onclick={copy}>{copied ? "Copied" : "Copy"}</button>
        </div>
        <p class="mt-2 text-xs text-muted">Works until {dateOnly(invite.expiresAt)}. They'll be in your list once they've used it.</p>
      {:else}
        <button class="btn btn-primary mt-3" disabled={busy} onclick={create}>Create invite link</button>
      {/if}
      {#if friends.openInvites > 0}
        <p class="mt-3 text-xs text-muted">
          {friends.openInvites === 1 ? "1 invite hasn't" : `${friends.openInvites} invites haven't`} been used yet.
          <button class="text-accent-hi underline underline-offset-2 hover:text-fg" disabled={busy} onclick={cancelAll}>Cancel {friends.openInvites === 1 ? "it" : "them"}</button>
        </p>
      {/if}
    </section>
    <section class="p-6">
      <h3 class="font-medium">Got an invite?</h3>
      <form
        class="mt-2 flex gap-2"
        onsubmit={(event) => {
          event.preventDefault();
          if (pasted.trim() && !busy) accept();
        }}
      >
        <input class="field min-w-0 flex-1" placeholder="Paste the link" aria-label="Invite link" spellcheck="false" autocomplete="off" bind:value={pasted} />
        <button type="submit" class="btn shrink-0" disabled={busy || !pasted.trim()}>Add friend</button>
      </form>
    </section>
    {#if error}<p class="px-6 py-4 text-bad" role="alert">{error}</p>{/if}
  </div>
  <footer class="flex justify-end border-t border-line bg-bg/40 px-6 py-4">
    <button class="btn" onclick={onclose}>Close</button>
  </footer>
</dialog>
