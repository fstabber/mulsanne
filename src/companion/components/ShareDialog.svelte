<script lang="ts">
  import { api } from "../../lib/api";
  import { config } from "../../lib/config.svelte";
  import { dateOnly } from "../../lib/format";
  import { friends, refreshFriends } from "../../lib/friends.svelte";
  import { ensureIdentity, identity } from "../../lib/identity.svelte";
  import { activeShare, shares } from "../../lib/shares.svelte";
  import type { SessionSummary } from "../../lib/types";
  import Toggle from "./Toggle.svelte";

  /** Shares one session with friends, by link, or both. Changes apply right away. */
  let { session, open, onclose }: { session: SessionSummary; open: boolean; onclose: () => void } = $props();

  let dialog: HTMLDialogElement;
  let busy = $state(false);
  let error = $state("");
  let copied = $state(false);

  const share = $derived(activeShare(session.id));
  const saved = $derived(shares.bySession[session.id]);
  const queued = $derived(saved?.status === "queued");
  const withFriends = $derived(share?.friends ?? queued);
  const withLink = $derived(share?.link ?? false);

  $effect(() => {
    if (open) {
      error = "";
      copied = false;
      if (!dialog.open) dialog.showModal();
      if (identity.me && !friends.list) void refreshFriends();
    } else if (dialog.open) dialog.close();
  });

  async function set(friendsOn: boolean, linkOn: boolean) {
    if ((friendsOn || linkOn) && !(await ensureIdentity())) return;
    busy = true;
    error = "";
    try {
      await api.shareSession(session.id, friendsOn, linkOn);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function copy() {
    if (!share?.url) return;
    await navigator.clipboard.writeText(share.url);
    copied = true;
    setTimeout(() => (copied = false), 2000);
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="share-title"
  class="m-auto w-[min(32rem,calc(100vw-3rem))] overflow-hidden rounded-xl border border-line bg-surface p-0 text-fg shadow-2xl backdrop:bg-black/70"
  {onclose}
>
  <header class="border-b border-line p-6">
    <h2 id="share-title" class="section-title">Share this session</h2>
    <p class="mt-1 text-sm text-muted">{session.track} · {session.car} · {session.sessionType}</p>
  </header>
  <div class="text-sm">
    <fieldset class="divide-y divide-line" disabled={busy}>
      <div class="flex items-center justify-between gap-6 px-6 py-4">
        <div>
          <div class="font-medium">Friends</div>
          <div class="text-muted">
            {#if queued}Goes to your friends once you've finished driving.{:else}Everyone you've added as a friend can see it.{/if}
            {#if friends.list?.length === 0}
              You haven't added any yet.
              <button class="text-accent-hi underline underline-offset-2 hover:text-fg" onclick={() => (friends.adding = true)}>Add a friend</button>
            {/if}
          </div>
        </div>
        <Toggle checked={withFriends} label="Share with friends" onchange={(v) => set(v, withLink)} />
      </div>
      <div class="px-6 py-4">
        <div class="flex items-center justify-between gap-6">
          <div>
            <div class="font-medium">Anyone with the link</div>
            <div class="text-muted">Opens in a browser, without Mulsanne. It doesn't say who drove.</div>
          </div>
          <Toggle checked={withLink} label="Share by link" onchange={(v) => set(withFriends, v)} />
        </div>
        {#if withLink && share?.url}
          <div class="mt-3 flex items-center gap-1 rounded-lg bg-surface-2 py-1 pr-1 pl-3">
            <span class="min-w-0 flex-1 truncate font-mono text-xs" title={share.url}>{share.url.replace("https://", "")}</span>
            <button class="btn-link text-accent-hi" onclick={copy}>{copied ? "Copied" : "Copy"}</button>
            <button class="btn-link text-accent-hi" onclick={() => api.openSharedPage("session", share!.url!.split("#")[1])}>Open</button>
          </div>
        {/if}
      </div>
    </fieldset>
    <div class="space-y-2 border-t border-line px-6 py-4 text-xs leading-relaxed text-muted">
      <p>
        Shared: track, car, date, your laps with sector times, and where you finished. Never your in-game name, other
        drivers or telemetry. It isn't added to the rankings.
      </p>
      <p>
        {#if share?.expiresAt}The server deletes it on {dateOnly(share.expiresAt)}, or when you stop sharing it.{:else}The server deletes it after 90 days, or
          when you stop sharing it.{/if}
        Your copy stays.
      </p>
      {#if config.value.online.anonymous}
        <p class="text-warn">You upload to the rankings anonymously. Someone who sees these lap times could recognise your laps there.</p>
      {/if}
      {#if error || saved?.error}<p class="text-bad" role="alert">{error || saved?.error}</p>{/if}
    </div>
  </div>
  <footer class="flex justify-end border-t border-line bg-bg/40 px-6 py-4">
    <button class="btn" onclick={onclose}>Done</button>
  </footer>
</dialog>
