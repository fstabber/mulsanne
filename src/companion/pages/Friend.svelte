<script lang="ts">
  import { api } from "../../lib/api";
  import CarRender from "../../lib/CarRender.svelte";
  import { config } from "../../lib/config.svelte";
  import { confirm } from "../../lib/confirm.svelte";
  import { classLabel, dateTime, lapTime } from "../../lib/format";
  import { friendLabel, friends, refreshFriends } from "../../lib/friends.svelte";
  import { liveryCandidates } from "../../lib/liveries";
  import TrackHero from "../../lib/TrackHero.svelte";
  import TrackOutline from "../../lib/TrackOutline.svelte";
  import type { Friend, FriendRecord, FriendSession, PersonalBest, SharedSessionDetail } from "../../lib/types";
  import FriendAvatar from "../components/FriendAvatar.svelte";
  import FriendRecords from "../components/FriendRecords.svelte";
  import SharedLaps from "../components/SharedLaps.svelte";
  import { nav } from "../nav.svelte";

  /** One friend: what they share, and how you compare. Picked in the sidebar. */

  const PODIUM = ["#e6b422", "#b8bcc6", "#c8834a"];

  const online = $derived(config.value.online);
  const current = $derived(friends.list?.find((f) => f.id === nav.friendId) ?? null);
  const currentId = $derived(current?.id ?? null);

  let sessions = $state<FriendSession[]>([]);
  let records = $state<FriendRecord[]>([]);
  let own = $state<PersonalBest[]>([]);
  let loading = $state(false);
  /** `sessions` and `records` are this friend's, so newer than the counts in the list. */
  let loaded = $state(false);
  let error = $state("");
  /** The open session, and its laps once they're there. */
  let openId = $state<string | null>(null);
  let detail = $state<SharedSessionDetail | null>(null);
  let renaming = $state(false);
  let nickname = $state("");

  /** Shown in the header: what they drove last. */
  const latest = $derived(sessions[0]?.session ?? records[0] ?? null);

  $effect(() => {
    void load(currentId);
  });

  async function load(id: string | null) {
    sessions = [];
    records = [];
    openId = null;
    renaming = false;
    loaded = false;
    error = "";
    if (!id) return;
    loading = true;
    try {
      const [s, r, mine] = await Promise.all([api.friendSessions(id), api.friendRecords(id), api.personalBests()]);
      // Another friend may have been opened meanwhile.
      if (id === currentId) [sessions, records, own, loaded] = [s, r, mine, true];
    } catch (e) {
      if (id === currentId) error = String(e);
    } finally {
      if (id === currentId) loading = false;
    }
  }

  async function toggleSession(id: string) {
    detail = null;
    openId = openId === id ? null : id;
    if (!openId || !current) return;
    try {
      const res = await api.friendSession(current.id, id);
      if (openId === id) detail = res;
    } catch (e) {
      openId = null;
      error = String(e);
    }
  }

  async function rename(f: Friend) {
    renaming = false;
    await api.friendsRename(f.id, nickname.trim() || null);
    await refreshFriends();
  }

  async function remove(f: Friend) {
    const ok = await confirm({
      title: `Remove ${friendLabel(f)}?`,
      message: "You stop seeing each other's sessions, records and live timing right away. They aren't told.",
      note: "Links you sent them keep working until you stop sharing those.",
      confirmLabel: "Remove friend",
      danger: true,
    });
    if (!ok) return;
    try {
      await api.friendsRemove(f.id);
      await refreshFriends();
    } catch (e) {
      error = String(e);
    }
  }

  const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
  const youShare = $derived([
    ["Sessions", online.friends.sessions === "auto" ? "Every session" : "When you choose"],
    ["Records", online.friends.records ? "On" : "Off"],
    ["Live timing", online.friends.live ? "While you share it" : "Off"],
  ]);
</script>

<div class="page">
  {#if !current}
    <div class="card empty-state text-sm">
      {#if friends.error && !friends.list}
        <p class="mb-4 text-bad">{friends.error}</p>
        <button class="btn" onclick={refreshFriends}>Try again</button>
      {:else if online.enabled && !friends.list}
        Loading…
      {:else}
        <p class="mb-4">{friends.list?.length ? "Pick a friend in the sidebar, or add another." : "You haven't added any friends yet."}</p>
        <button class="btn btn-primary" onclick={() => (friends.adding = true)}>Add a friend</button>
      {/if}
    </div>
  {:else}
    <div class="mb-6 card overflow-hidden">
      <TrackHero
        track={latest?.track ?? ""}
        file={latest ? liveryCandidates(latest.vehFile, latest.car, latest.carClass) : null}
        alt={latest?.car}
        contentClass="min-w-[330px]"
      >
        <div class="flex items-center gap-4">
          <FriendAvatar friend={current} size={64} />
          <div class="min-w-0">
            <h1 class="-mb-1 truncate pb-1.5 page-title normal-case!">{friendLabel(current)}</h1>
            <p class="mt-1 truncate text-sm text-soft">
              {#if current.live}<span class="font-semibold text-bad">Live now</span>
              {:else}{plural(loaded ? sessions.length : current.sessions, "session")} · {plural(loaded ? records.length : current.records, "record")}{/if}
              {#if current.nickname}<span class="text-muted">· goes by {current.name ?? "Anonymous"}</span>{/if}
            </p>
          </div>
        </div>
        {#if renaming}
          <form
            class="mt-4 flex items-center gap-2"
            onsubmit={(event) => {
              event.preventDefault();
              rename(current);
            }}
          >
            <!-- svelte-ignore a11y_autofocus -->
            <input class="field w-52" maxlength="32" placeholder="Nickname, only you see it" aria-label="Nickname, only you see it" autofocus bind:value={nickname} />
            <button type="submit" class="btn btn-primary">Save</button>
            <button type="button" class="btn" onclick={() => (renaming = false)}>Cancel</button>
          </form>
        {:else}
          <div class="mt-4 flex items-center gap-2">
            {#if current.live}
              <button class="btn btn-primary" onclick={() => api.openSharedPage("live", current.live!)}>Watch live</button>
            {/if}
            <button
              class={current.live ? "btn-link text-muted hover:text-fg" : "btn"}
              title="Give them a nickname, only on this PC"
              onclick={() => {
                nickname = current.nickname ?? "";
                renaming = true;
              }}>Rename</button
            >
            <button class={[current.live ? "btn-link text-muted" : "btn", "hover:text-bad"]} onclick={() => remove(current)}>Remove</button>
          </div>
        {/if}
      </TrackHero>
    </div>
    {#if error}<p class="mb-4 text-sm text-bad" role="alert">{error}</p>{/if}

    <div class="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_340px]">
      <section>
        <h2 class="mb-3 section-title">Sessions</h2>
        <div class="flex flex-col gap-2">
          {#each sessions as { id, session: s } (id)}
            {@const open = openId === id}
            <div class="card overflow-hidden">
              <button class="flex w-full items-center gap-4 py-3 pr-4 pl-3 text-left hover:bg-surface-2" aria-expanded={open} onclick={() => toggleSession(id)}>
                <span class="flex size-12 shrink-0 items-center justify-center rounded-md bg-surface-2">
                  <TrackOutline track={s.track} hideMissing class="size-9 text-fg/70" />
                </span>
                <span class="min-w-0 flex-1">
                  <span class="block truncate font-display text-[18px] leading-tight font-semibold tracking-[0.02em] uppercase">{s.track}</span>
                  <span class="block truncate text-xs text-soft">{s.sessionType} · {s.car} · {classLabel(s.carClass)}</span>
                  <span class="block truncate text-xs text-muted">{dateTime(s.startedAt)} · {plural(s.lapCount, "lap")}</span>
                </span>
                <CarRender file={liveryCandidates(s.vehFile, s.car, s.carClass)} view="thumb" class="hidden h-10 w-[100px] shrink-0 object-contain xl:block" />
                {#if s.position != null}
                  <span class="w-14 shrink-0 text-center" title={s.classPosition != null && s.classPosition !== s.position ? `P${s.classPosition} in class` : undefined}>
                    <span class="block font-display text-2xl leading-none font-bold" style:color={PODIUM[s.position - 1]}>P{s.position}</span>
                    {#if s.cars}<span class="mt-0.5 block text-[11px] text-muted">of {s.cars}</span>{/if}
                  </span>
                {/if}
                <span class="w-[86px] shrink-0 text-right">
                  <span class="block font-semibold text-best tnum">{lapTime(s.bestLap)}</span>
                  <span class="block text-[11px] text-muted">Best lap</span>
                </span>
                <svg viewBox="0 0 12 12" class={["size-3 shrink-0 text-muted transition-transform", open && "rotate-180"]} aria-hidden="true">
                  <path d="M2.5 4.5 6 8l3.5-3.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
                </svg>
              </button>
              {#if open}
                <div class="border-t border-line">
                  {#if detail}<SharedLaps laps={detail.laps} />{:else}<p class="px-4 py-3 text-sm text-muted">Loading…</p>{/if}
                </div>
              {/if}
            </div>
          {:else}
            <p class="card px-4 py-8 text-center text-sm text-muted">{loading ? "Loading…" : "No sessions shared with you."}</p>
          {/each}
        </div>
      </section>

      <div class="flex flex-col gap-6">
        <section>
          <h2 class="mb-3 section-title">Records vs yours</h2>
          <div class="card">
            {#if records.length}
              <FriendRecords {records} {own} />
            {:else}
              <p class="px-4 py-8 text-center text-sm text-muted">{loading ? "Loading…" : "No records shared with you."}</p>
            {/if}
          </div>
        </section>
        <section class="card p-4 text-sm">
          <div class="mb-2 flex items-center justify-between">
            <h2 class="eyebrow">Friends see your</h2>
            <button class="-my-1 -mr-2 btn-link text-accent-hi" onclick={() => nav.openSharingSettings()}>Change</button>
          </div>
          <dl class="space-y-1">
            {#each youShare as [what, when] (what)}
              <div class="flex justify-between"><dt class="text-muted">{what}</dt><dd>{when}</dd></div>
            {/each}
          </dl>
        </section>
      </div>
    </div>
  {/if}
</div>
