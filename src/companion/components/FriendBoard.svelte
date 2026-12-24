<script lang="ts">
  import { api } from "../../lib/api";
  import CarRender from "../../lib/CarRender.svelte";
  import CarSilhouette from "../../lib/CarSilhouette.svelte";
  import { dateOnly, lapTime, sectorTime } from "../../lib/format";
  import { friendLabel, friends } from "../../lib/friends.svelte";
  import { identity, loadIdentity } from "../../lib/identity.svelte";
  import { liveryCandidates } from "../../lib/liveries";
  import type { FriendBoardEntry, PersonalBest } from "../../lib/types";
  import { nav } from "../nav.svelte";

  /**
   * The records friends share on one track and class, with this PC's own best
   * among them. Comes from what friends share, not from the rankings, so it
   * never reveals who set an anonymous lap.
   */
  let { track, carClass }: { track: string; carClass: string } = $props();

  let entries = $state<FriendBoardEntry[]>([]);
  let own = $state<PersonalBest[]>([]);
  let loading = $state(false);
  let error = $state("");

  type Row = { key: string; friend: string | null; name: string; car: string; vehFile: string; lapTime: number; s1: number | null; s2: number | null; s3: number | null; recordedAt: number };

  const rows = $derived.by(() => {
    const out: Row[] = entries.map((e) => ({
      ...e,
      key: e.friend,
      name: friendLabel(friends.list?.find((f) => f.id === e.friend) ?? { name: e.name }),
    }));
    const best = own
      .filter((b) => b.fromGame && b.track === track && b.carClass === carClass)
      .sort((a, b) => a.lapTime - b.lapTime)[0];
    if (best) out.push({ ...best, key: "you", friend: null, name: identity.me?.displayName ?? "You", vehFile: "" });
    return out.sort((a, b) => a.lapTime - b.lapTime);
  });

  $effect(() => {
    void load(track, carClass);
  });

  async function load(track: string, carClass: string) {
    loading = true;
    error = "";
    try {
      await loadIdentity();
      own = await api.personalBests();
      if (identity.me) {
        const board = await api.friendBoard(track, carClass);
        // Another board may have been opened meanwhile.
        if (track === nowTrack && carClass === nowClass) entries = board;
      }
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  const nowTrack = $derived(track);
  const nowClass = $derived(carClass);
</script>

{#if error}<p class="mb-3 text-sm text-bad">{error}</p>{/if}
{#if identity.loaded && (!identity.me || friends.list?.length === 0)}
  <div class="card empty-state text-sm">
    <p class="mb-4">See how you compare with your friends. You don't have any here yet.</p>
    <button class="btn btn-primary" onclick={() => (friends.adding = true)}>Add a friend</button>
  </div>
{:else}
  <div class="card overflow-x-auto">
    <table class="data-table whitespace-nowrap">
      <thead>
        <tr>
          <th class="w-14 px-3 py-2">#</th>
          <th class="px-3 py-2">Driver</th>
          <th class="px-3 py-2">Car</th>
          <th class="px-3 py-2 text-right">Time</th>
          <th class="px-3 py-2 text-right">Gap</th>
          <th class="hidden px-3 py-2 2xl:table-cell">Sectors</th>
          <th class="px-3 py-2">Date</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as r, i (r.key)}
          <tr class={r.friend ? "hover:bg-surface-2" : "bg-accent/15"}>
            <td class="px-3 py-2 font-semibold text-muted">{i + 1}</td>
            <td class="px-3 py-2 font-medium">
              {#if r.friend}
                <button
                  class="hover:text-accent-hi hover:underline hover:underline-offset-2"
                  onclick={() => nav.openFriend(r.friend!)}>{r.name}</button
                >
              {:else}{r.name}<span class="ml-1 rounded bg-accent px-1 text-[10px] font-bold text-white">YOU</span>{/if}
            </td>
            <td class="px-3 py-1">
              <div class="flex items-center gap-3">
                <span class="flex h-9 w-[84px] shrink-0 items-center justify-center">
                  <CarRender file={liveryCandidates(r.vehFile, r.car, carClass)} view="thumb" alt="" class="h-9 w-[84px] object-contain">
                    {#snippet fallback()}<CarSilhouette class="h-7 w-[72px] text-muted" />{/snippet}
                  </CarRender>
                </span>
                {r.car}
              </div>
            </td>
            <td class={["px-3 py-2 text-right font-semibold", i === 0 && "text-best"]}>{lapTime(r.lapTime)}</td>
            <td class="px-3 py-2 text-right text-muted">{i === 0 ? "–" : `+${(r.lapTime - rows[0].lapTime).toFixed(3)}`}</td>
            <td class="hidden px-3 py-2 text-muted 2xl:table-cell">{sectorTime(r.s1)} · {sectorTime(r.s2)} · {sectorTime(r.s3)}</td>
            <td class="px-3 py-2 text-muted">{dateOnly(r.recordedAt)}</td>
          </tr>
        {:else}
          <tr><td colspan="7" class="px-3 py-8 text-center text-muted">{loading ? "Loading…" : "None of your friends share a record here."}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
  <p class="mt-3 text-xs text-muted">The records your friends share with you. Being on this list says nothing about who's on the public rankings.</p>
{/if}
