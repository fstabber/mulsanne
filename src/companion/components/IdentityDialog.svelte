<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { untrack } from "svelte";
  import { api } from "../../lib/api";
  import { identity, settleIdentity } from "../../lib/identity.svelte";
  import { displayNameError, generateName, PRIVACY_URL } from "../../lib/online";

  /** Sets up this PC's online identity. Opened by `promptIdentity` in identity.svelte.ts. */

  let dialog: HTMLDialogElement;
  let name = $state("");
  let code = $state("");
  let restoring = $state(false);
  let busy = $state(false);
  let error = $state("");
  const nameError = $derived(displayNameError(name));

  $effect(() => {
    if (identity.prompting) {
      error = "";
      code = "";
      restoring = false;
      // Suggest a name; the user can keep it, roll another, or clear it.
      if (!untrack(() => name)) name = generateName();
      if (!dialog.open) dialog.showModal();
    } else if (dialog.open) dialog.close();
  });

  async function submit() {
    busy = true;
    error = "";
    try {
      await settleIdentity(restoring ? await api.onlineRestore(code) : await api.onlineRegister(name.trim() || null));
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="identity-title"
  class="m-auto w-[min(34rem,calc(100vw-3rem))] max-h-[calc(100vh-3rem)] overflow-hidden rounded-xl border border-line bg-surface p-0 text-fg shadow-2xl backdrop:bg-black/70"
  onclose={() => {
    if (identity.prompting) void settleIdentity(null);
  }}
>
  <form
    class="flex max-h-[calc(100vh-3rem-2px)] flex-col"
    onsubmit={(event) => {
      event.preventDefault();
      if (!busy && (restoring ? code.trim() : !nameError)) submit();
    }}
  >
    <header class="shrink-0 border-b border-line p-6">
      <div class="mb-1.5 eyebrow text-accent-hi">No account needed</div>
      <h2 id="identity-title" class="page-title">{restoring ? "Use a recovery code" : "Before you go online"}</h2>
    </header>

    <div class="min-h-0 space-y-4 overflow-y-auto p-6 text-sm leading-relaxed text-muted">
      {#if restoring}
        <p>
          Brings your display name, friends and uploads from another PC. Find the code there under
          <span class="text-fg">Settings → Sharing &amp; privacy → Recovery code</span>. Your recorded laps stay on the
          other PC.
        </p>
        <label class="block">
          <span class="mb-1 block font-medium text-fg">Recovery code</span>
          <textarea class="field w-full font-mono text-sm" rows="3" spellcheck="false" autocomplete="off" bind:value={code}></textarea>
        </label>
      {:else}
        <p>
          To upload or share, Mulsanne makes a private key on this PC and registers it with its server. There's no
          email, password or account, and this turns online features on.
        </p>
        <ul class="list-disc space-y-2 pl-5 marker:text-accent">
          <li>Besides the public part of that key, only your display name is sent now, if you set one.</li>
          <li>Laps, sessions and live timing go online when you upload or share them, or turn that on for all of them.</li>
          <li>You choose separately what goes to the public rankings and what your friends see.</li>
          <li>You can see and delete everything you've put online in Settings at any time.</li>
        </ul>

        <label class="block">
          <span class="mb-1 block font-medium text-fg">Display name <span class="font-normal text-muted">(optional)</span></span>
          <span class="flex gap-2">
            <input class="field min-w-0 flex-1" maxlength="32" placeholder="Anonymous" bind:value={name} />
            <button type="button" class="btn shrink-0" title="Suggest another name" onclick={() => (name = generateName())}>New name</button>
          </span>
        </label>
        <p class="text-xs">A suggested name, so your real name isn't needed. Clear it to appear as Anonymous.</p>
        {#if nameError}
          <p class="text-bad">{nameError}</p>
        {/if}
      {/if}
      {#if error}
        <p class="text-bad" role="alert">{error}</p>
      {/if}
      <p class="flex flex-wrap gap-x-4 gap-y-1">
        <button type="button" class="text-accent-hi underline underline-offset-2 hover:text-fg" onclick={() => openUrl(PRIVACY_URL)}
          >Read the privacy notice</button
        >
        <button
          type="button"
          class="text-accent-hi underline underline-offset-2 hover:text-fg"
          onclick={() => {
            restoring = !restoring;
            error = "";
          }}>{restoring ? "Set up as new instead" : "I have a recovery code"}</button
        >
      </p>
    </div>

    <footer class="flex shrink-0 justify-end gap-2 border-t border-line p-6">
      <button type="button" class="btn" onclick={() => settleIdentity(null)}>Cancel</button>
      <button type="submit" class="btn btn-primary" disabled={busy || (restoring ? !code.trim() : !!nameError)}>
        {busy ? "One moment…" : restoring ? "Use this code" : "Continue"}
      </button>
    </footer>
  </form>
</dialog>
