<script lang="ts">
  import { friendLabel } from "../../lib/friends.svelte";
  import type { Friend } from "../../lib/types";

  /** Initials on a colour of their own, with a ring while they're live. */
  let { friend, size = 26 }: { friend: Friend; size?: number } = $props();

  // Livery-like pairs that stay readable under white initials.
  const COLORS = [
    ["#b3121f", "#e8434e"],
    ["#1d4fa8", "#4a86ea"],
    ["#146b4a", "#2ea877"],
    ["#8a5a0b", "#d08f1e"],
    ["#6a2c9c", "#9d5bd6"],
    ["#0f6674", "#249fb2"],
    ["#9c2c6b", "#d65b9f"],
    ["#4a5160", "#7b8496"],
  ];
  const color = $derived(COLORS[[...friend.id].reduce((sum, c) => (sum * 31 + c.charCodeAt(0)) >>> 0, 7) % COLORS.length]);

  /** "T. Kristensen" -> "TK", "Misty_Hairpin_2207" -> "MH", "Anonymous" -> "A". */
  const initials = $derived(
    friendLabel(friend)
      .split(/[^\p{L}\p{N}]+/u)
      .filter(Boolean)
      .slice(0, 2)
      .map((word) => [...word][0].toUpperCase())
      .join("") || "?",
  );
</script>

<span
  class={["relative flex shrink-0 items-center justify-center rounded-full font-display leading-none font-bold text-white", friend.live && "ring-2 ring-bad ring-offset-2 ring-offset-surface"]}
  style:width="{size}px"
  style:height="{size}px"
  style:font-size="{Math.round(size * 0.44)}px"
  style:background="linear-gradient(115deg, {color[0]} 0 60%, {color[1]} 60% 72%, {color[0]} 72%)"
  aria-hidden="true">{initials}</span
>
