<script lang="ts">
  import { lapTime, sectorTime } from "../../lib/format";
  import type { SharedLap } from "../../lib/types";

  /** The laps of a session a friend shared. */
  let { laps }: { laps: SharedLap[] } = $props();

  const clean = (l: SharedLap) => l.valid && !l.outLap && !l.inLap;
  const best = $derived.by(() => {
    const min = (f: (l: SharedLap) => number | null) => Math.min(...laps.filter(clean).map((l) => f(l) || Infinity));
    return { lap: min((l) => l.lapTime), sectors: [min((l) => l.s1), min((l) => l.s2), min((l) => l.s3)] };
  });
</script>

<table class="data-table">
  <thead>
    <tr>
      <th class="px-4 py-2">Lap</th>
      <th class="px-4 py-2">Time</th>
      <th class="px-4 py-2">S1</th>
      <th class="px-4 py-2">S2</th>
      <th class="px-4 py-2">S3</th>
    </tr>
  </thead>
  <tbody>
    {#each laps as l (l.number)}
      <tr>
        <td class="px-4 py-1.5">
          {l.number}
          {#if l.outLap}<span class="ml-1 rounded bg-surface-3 px-1 text-[10px] text-muted">OUT</span>{/if}
          {#if l.inLap}<span class="ml-1 rounded bg-surface-3 px-1 text-[10px] text-muted">IN</span>{/if}
        </td>
        <td class={["px-4 py-1.5 font-semibold", !l.valid && "text-bad line-through decoration-1", clean(l) && l.lapTime === best.lap && "text-best"]}
          >{lapTime(l.lapTime)}</td
        >
        {#each [l.s1, l.s2, l.s3] as s, i (i)}
          <td class={["px-4 py-1.5", clean(l) && s === best.sectors[i] && "text-good"]}>{sectorTime(s)}</td>
        {/each}
      </tr>
    {/each}
  </tbody>
</table>
