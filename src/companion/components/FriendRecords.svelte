<script lang="ts">
  import { classColor, classLabel, classOrder, lapTime } from "../../lib/format";
  import type { FriendRecord, PersonalBest } from "../../lib/types";

  /** A friend's records next to this PC's best lap in the same class. */
  let { records, own }: { records: FriendRecord[]; own: PersonalBest[] } = $props();

  const board = (r: { track: string; carClass: string }) => `${r.track}\n${r.carClass}`;

  /** This PC's best game lap per track and class. */
  const best = $derived.by(() => {
    const m = new Map<string, number>();
    for (const b of own) if (b.fromGame) m.set(board(b), Math.min(b.lapTime, m.get(board(b)) ?? Infinity));
    return m;
  });

  const tracks = $derived.by(() => {
    const m = new Map<string, FriendRecord[]>();
    for (const r of records) m.set(r.track, [...(m.get(r.track) ?? []), r]);
    for (const rows of m.values()) rows.sort((a, b) => classOrder(a.carClass) - classOrder(b.carClass) || a.lapTime - b.lapTime);
    return [...m].sort(([a], [b]) => a.localeCompare(b));
  });
</script>

{#each tracks as [track, rows] (track)}
  <div class="border-t border-line px-4 py-3 first:border-t-0">
    <h3 class="mb-1 truncate font-display text-[16px] font-semibold tracking-[0.02em] uppercase">{track}</h3>
    {#each rows as r (r.car)}
      {@const mine = best.get(board(r))}
      <div class="flex items-center gap-2.5 py-1">
        <span class="h-7 w-1 shrink-0 rounded-full" style:background={classColor(r.carClass)}></span>
        <div class="min-w-0 flex-1">
          <div class="truncate text-sm">{r.car}</div>
          <div class="text-xs text-muted">{classLabel(r.carClass)}</div>
        </div>
        <div class="shrink-0 text-right tnum">
          <div class="font-semibold">{lapTime(r.lapTime)}</div>
          <div class="text-xs text-muted">
            {#if mine}
              {@const gap = mine - r.lapTime}
              You {lapTime(mine)}
              <span class={["ml-0.5 font-semibold", gap <= 0 ? "text-good" : "text-bad"]}>{gap > 0 ? "+" : gap < 0 ? "−" : "±"}{Math.abs(gap).toFixed(3)}</span>
            {:else}You have no lap here{/if}
          </div>
        </div>
      </div>
    {/each}
  </div>
{/each}
