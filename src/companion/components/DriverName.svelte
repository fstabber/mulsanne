<script lang="ts">
  import { api } from "../../lib/api";

  /** A ranked driver's name, linking to their public profile when they have one. */
  let { name, profile }: { name: string | null; profile: string | null } = $props();
</script>

{#if name && profile}
  <button class="hover:text-accent-hi hover:underline hover:underline-offset-2" title="Open public profile" onclick={() => api.openSharedPage("driver", profile)}
    >{name}</button
  >
{:else if name}{name}{:else}<span class="font-normal text-muted">Anonymous</span>{/if}
