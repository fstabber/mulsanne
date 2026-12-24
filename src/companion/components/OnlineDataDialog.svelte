<script lang="ts">
  import { api } from "../../lib/api";
  import { classLabel, dateOnly, dateTime, lapTime } from "../../lib/format";
  import type { OnlineLap, OnlineSession } from "../../lib/types";

  /** Everything this user has on the server, with a way to remove each item. */
  let { open, onclose }: { open: boolean; onclose: () => void } = $props();

  let dialog: HTMLDialogElement;
  let laps = $state<OnlineLap[]>([]);
  let total = $state(0);
  let sessions = $state<OnlineSession[]>([]);
  let loading = $state(false);
  let error = $state("");
  let removing = $state<string | null>(null);

  $effect(() => {
    if (open) {
      if (!dialog.open) dialog.showModal();
      void load();
    } else if (dialog.open) dialog.close();
  });

  async function guard(action: () => Promise<void>) {
    error = "";
    try {
      await action();
    } catch (e) {
      error = String(e);
    }
  }

  async function load() {
    loading = true;
    await guard(async () => {
      const [l, s] = await Promise.all([api.onlineLaps(), api.onlineSessions()]);
      laps = l.laps;
      total = l.total;
      sessions = s;
    });
    loading = false;
  }

  const more = () =>
    guard(async () => {
      const next = await api.onlineLaps(laps.length);
      laps = [...laps, ...next.laps];
      total = next.total;
    });

  async function remove(id: string, action: () => Promise<void>) {
    removing = id;
    await guard(action);
    removing = null;
  }

  const removeLap = (id: string) =>
    remove(id, async () => {
      await api.removeOnlineLap(id);
      laps = laps.filter((l) => l.id !== id);
      total -= 1;
    });
  const removeSession = (id: string) =>
    remove(id, async () => {
      await api.removeOnlineSession(id);
      sessions = sessions.filter((s) => s.id !== id);
    });

  const audience = (s: OnlineSession) => [s.friends && "Friends", s.linkId && "Anyone with the link"].filter(Boolean).join(" · ");
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="online-data-title"
  class="m-auto w-[min(46rem,calc(100vw-3rem))] max-h-[calc(100vh-3rem)] overflow-hidden rounded-xl border border-line bg-surface p-0 text-fg shadow-2xl backdrop:bg-black/70"
  {onclose}
>
  <div class="flex max-h-[calc(100vh-3rem-2px)] flex-col">
    <header class="shrink-0 border-b border-line p-6">
      <h2 id="online-data-title" class="page-title">What's online</h2>
      <p class="mt-1.5 text-sm text-muted">Removing something here deletes it from the server. Your copy on this PC stays.</p>
    </header>
    <div class="min-h-0 flex-1 space-y-6 overflow-y-auto p-6 text-sm">
      {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
      <section>
        <h3 class="eyebrow mb-3">Shared sessions <span class="text-faint">{sessions.length || ""}</span></h3>
        <div class="divide-y divide-line card">
          {#each sessions as s (s.id)}
            <div class="flex items-center justify-between gap-4 px-4 py-2.5">
              <div class="min-w-0">
                <div class="truncate">{s.session.track} <span class="text-muted">· {s.session.car} · {s.session.sessionType}</span></div>
                <div class="text-xs text-muted">{dateTime(s.session.startedAt)} · {audience(s)} · deleted {dateOnly(s.expiresAt)}</div>
              </div>
              <button class="btn-link shrink-0 text-muted hover:text-bad" disabled={removing === s.id} onclick={() => removeSession(s.id)}>Stop sharing</button>
            </div>
          {:else}
            <p class="px-4 py-3 text-muted">{loading ? "Loading…" : "You aren't sharing any sessions."}</p>
          {/each}
        </div>
      </section>
      <section>
        <h3 class="eyebrow mb-3">Laps on the rankings <span class="text-faint">{total || ""}</span></h3>
        <div class="divide-y divide-line card">
          {#each laps as l (l.id)}
            <div class="flex items-center justify-between gap-4 px-4 py-2.5">
              <div class="min-w-0">
                <div class="truncate">
                  <span class="font-semibold tnum">{lapTime(l.lapTime)}</span>
                  {l.track} <span class="text-muted">· {l.car} · {classLabel(l.carClass)}</span>
                </div>
                <div class="text-xs text-muted">
                  {dateTime(l.recordedAt)} · {l.anonymous ? "Anonymous" : "Under your name"}{l.hasTrace ? " · with telemetry" : ""}{l.status === "held" ? " · under review" : ""}
                </div>
              </div>
              <button class="btn-link shrink-0 text-muted hover:text-bad" disabled={removing === l.id} onclick={() => removeLap(l.id)}>Remove</button>
            </div>
          {:else}
            <p class="px-4 py-3 text-muted">{loading ? "Loading…" : "You haven't uploaded any laps."}</p>
          {/each}
        </div>
        {#if laps.length < total}
          <div class="mt-3 text-center"><button class="btn" onclick={more}>Show more ({total - laps.length})</button></div>
        {/if}
      </section>
    </div>
    <footer class="flex shrink-0 justify-end border-t border-line px-6 py-4">
      <button class="btn" onclick={onclose}>Close</button>
    </footer>
  </div>
</dialog>
