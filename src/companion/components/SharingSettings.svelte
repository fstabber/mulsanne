<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import type { Snippet } from "svelte";
  import { api } from "../../lib/api";
  import { config, saveConfig, saveConfigNow } from "../../lib/config.svelte";
  import { confirm } from "../../lib/confirm.svelte";
  import { forgetFriends } from "../../lib/friends.svelte";
  import { ensureIdentity, forgetIdentity, identity, loadIdentity, promptIdentity } from "../../lib/identity.svelte";
  import { showLiveToFriends } from "../../lib/liveShare";
  import { displayNameError, generateName, PRIVACY_URL } from "../../lib/online";
  import OnlineDataDialog from "./OnlineDataDialog.svelte";
  import Select from "./Select.svelte";
  import Toggle from "./Toggle.svelte";

  /** Everything about what leaves this PC, grouped by who gets to see it. */

  const online = $derived(config.value.online);
  const me = $derived(identity.me);

  let name = $state("");
  let busy = $state(false);
  let error = $state("");
  let code = $state("");
  let copied = $state("");
  let dataOpen = $state(false);

  const nameError = $derived(displayNameError(name));
  const nameChanged = $derived(me !== null && name.trim() !== (me.displayName ?? ""));
  const sharesTimes = $derived(online.friends.records || online.friends.sessions === "auto");

  $effect(() => {
    if (online.enabled) void loadIdentity();
  });
  $effect(() => {
    name = me?.displayName ?? "";
  });

  async function run(action: () => Promise<unknown>) {
    busy = true;
    error = "";
    try {
      await action();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function setEnabled(enabled: boolean) {
    online.enabled = enabled;
    code = "";
    saveConfig();
  }

  /** Applies a changed sharing setting. Turning one on needs an identity; `undo` puts it back without one. */
  async function change(turnedOn: boolean, undo: () => void) {
    if (turnedOn && !(await ensureIdentity())) return undo();
    await run(async () => {
      await saveConfigNow();
      await api.syncSharing();
    });
  }

  const saveName = () => run(async () => (identity.me = await api.onlineSetDisplayName(name.trim() || null)));

  async function setProfile(enabled: boolean) {
    if (!(await ensureIdentity())) return;
    await run(async () => (identity.me = await api.onlineSetProfile(enabled)));
  }

  async function copy(what: string, text: string) {
    await navigator.clipboard.writeText(text);
    copied = what;
    setTimeout(() => (copied = ""), 2000);
  }

  async function deleteData() {
    const ok = await confirm({
      title: "Delete everything online?",
      message:
        "Your ranked laps, shared sessions, friends' records, friends and public profile are deleted from the server, along with this PC's online identity. Recovery codes for it stop working.",
      note: "Your laps and sessions on this PC stay. This can't be undone.",
      confirmLabel: "Delete everything",
      danger: true,
    });
    if (!ok) return;
    await run(async () => {
      await api.onlineDeleteData();
      forgetIdentity();
      forgetFriends();
      code = "";
      // Going online again later starts from nothing shared.
      Object.assign(online, { enabled: false, lapUpload: "manual", friends: { sessions: "manual", records: false, live: false } });
      saveConfig();
    });
  }
</script>

{#snippet group(title: string, audience: string, rows: Snippet)}
  <div class="card text-sm">
    <div class="flex items-center justify-between gap-4 rounded-t-[9px] border-b border-line bg-surface-2 px-4 py-2.5">
      <h3 class="font-display text-[17px] font-semibold tracking-[0.04em] uppercase">{title}</h3>
      <span class="text-xs text-muted">{audience}</span>
    </div>
    <div class="divide-y divide-line">{@render rows()}</div>
  </div>
{/snippet}

{#snippet row(title: string, description: string, control: Snippet)}
  <div class="flex items-center justify-between gap-6 p-4">
    <div>
      <div class="font-medium">{title}</div>
      <div class="text-muted">{description}</div>
    </div>
    <div class="flex shrink-0 items-center gap-2">{@render control()}</div>
  </div>
{/snippet}

<div class="flex flex-col gap-4">
  <div class="card text-sm">
    <div class="flex items-center justify-between gap-6 p-4">
      <div>
        <div class="font-medium">Online features</div>
        <div class="text-muted">
          Lap rankings, friends and live timing. While off, Mulsanne doesn't contact its server. While on, nothing of
          yours goes online until you upload or share it.
          <button class="text-accent-hi underline underline-offset-2 hover:text-fg" onclick={() => openUrl(PRIVACY_URL)}>Privacy notice</button>
        </div>
      </div>
      <Toggle checked={online.enabled} label="Online features" onchange={setEnabled} />
    </div>
  </div>

  {#if online.enabled}
    {#snippet uploadsControl()}
      <Select
        bind:value={online.lapUpload}
        onchange={(v) => change(v === "auto", () => (online.lapUpload = "manual"))}
        label="Upload laps"
        options={[
          { value: "manual", label: "When I choose" },
          { value: "auto", label: "Every clean lap" },
        ]}
      />
    {/snippet}
    {#snippet anonymousControl()}
      <Toggle checked={online.anonymous} label="Upload anonymously" onchange={(v) => { online.anonymous = v; saveConfig(); }} />
    {/snippet}
    {#snippet tracesControl()}
      <Toggle checked={online.uploadTraces} label="Upload telemetry" onchange={(v) => { online.uploadTraces = v; saveConfig(); }} />
    {/snippet}
    {#snippet profileControl()}
      {#if me?.profileId}
        <button class="btn" onclick={() => copy("profile", `https://mulsanne.xyz/driver#${me.profileId}`)}>{copied === "profile" ? "Copied" : "Copy link"}</button>
        <button class="btn" onclick={() => run(() => api.openSharedPage("driver", me.profileId!))}>Open</button>
      {/if}
      <Toggle checked={!!me?.profileId} label="Public profile" onchange={setProfile} />
    {/snippet}
    {#snippet rankings()}
      {@render row("Upload laps", "Clean flying laps from the game. Pick them in Sessions and Records, or send every one as you drive.", uploadsControl)}
      {@render row(
        "Upload anonymously",
        me && !me.displayName
          ? "You have no display name, so your laps show as Anonymous either way."
          : "Laps you upload from now on show as Anonymous instead of your name. Laps already uploaded keep their setting.",
        anonymousControl,
      )}
      {@render row("Upload telemetry", "Speed, inputs and line of your best lap on each track and class, so others can compare against it.", tracesControl)}
      {@render row("Public profile", "A page with your name and the laps ranked under it. Nothing you share with friends, and no anonymous laps.", profileControl)}
    {/snippet}
    {@render group("Rankings", "Everyone can see this", rankings)}

    {#snippet sessionsControl()}
      <Select
        bind:value={online.friends.sessions}
        onchange={(v) => change(v === "auto", () => (online.friends.sessions = "manual"))}
        label="Share sessions with friends"
        options={[
          { value: "manual", label: "When I choose" },
          { value: "auto", label: "Every session" },
        ]}
      />
    {/snippet}
    {#snippet recordsControl()}
      <Toggle
        checked={online.friends.records}
        label="Share records with friends"
        onchange={(v) => {
          online.friends.records = v;
          void change(v, () => (online.friends.records = false));
        }}
      />
    {/snippet}
    {#snippet liveControl()}
      <Toggle checked={online.friends.live} label="Show live timing to friends" onchange={(v) => run(() => showLiveToFriends(v))} />
    {/snippet}
    {#snippet friendsRows()}
      {@render row("Sessions", "Your laps, car and result, never anyone's in-game name. \"Every session\" shares new ones after you've finished driving. The server deletes them after 90 days.", sessionsControl)}
      {@render row("Records", "Your best clean lap for every track and car. This doesn't put them on the rankings.", recordsControl)}
      {@render row("Live timing", "While you're sharing live timing, friends see that you're live and can watch without the link.", liveControl)}
      {#if online.anonymous && sharesTimes}
        <p class="p-4 text-warn">
          You upload to the rankings anonymously, but friends see your lap times here. A friend could recognise an
          anonymous lap by its time.
        </p>
      {/if}
    {/snippet}
    {@render group("Friends", "Only your friends can see this", friendsRows)}

    {#snippet codeControl()}
      {#if code}
        <button class="btn" onclick={() => copy("code", code)}>{copied === "code" ? "Copied" : "Copy"}</button>
        <button class="btn" onclick={() => (code = "")}>Hide</button>
      {:else}
        <button class="btn" onclick={() => run(async () => (code = await api.onlineRecoveryCode()))}>Show</button>
      {/if}
    {/snippet}
    {#snippet dataControl()}
      <button class="btn" onclick={() => (dataOpen = true)}>Review…</button>
    {/snippet}
    {#snippet deleteControl()}
      <button class="btn hover:text-bad" disabled={busy} onclick={deleteData}>Delete…</button>
    {/snippet}
    {#snippet you()}
      {#if me}
        <form
          class="flex items-center justify-between gap-6 p-4"
          onsubmit={(event) => {
            event.preventDefault();
            if (nameChanged && !nameError && !busy) saveName();
          }}
        >
          <div>
            <div class="font-medium">Display name</div>
            <div class="text-muted">Shown to friends and on the rankings. Leave empty to appear as Anonymous.</div>
            {#if nameError}
              <div class="mt-1 text-bad">{nameError}</div>
            {/if}
          </div>
          <div class="flex shrink-0 items-center gap-2">
            <input class="field w-44" maxlength="32" placeholder="Anonymous" aria-label="Display name" bind:value={name} />
            <button type="button" class="btn" title="Suggest another name" onclick={() => (name = generateName())}>New name</button>
            <button type="submit" class="btn" disabled={!nameChanged || !!nameError || busy}>Save</button>
          </div>
        </form>
        {@render row("Recovery code", "Moves your name, friends and uploads to another PC, or back after a reinstall. Without it they can't be recovered. Anyone who has it can act as you.", codeControl)}
        {#if code}
          <p class="p-4 font-mono text-[13px] leading-relaxed break-all text-fg select-text">{code}</p>
        {/if}
        {@render row("What's online", "Every lap and session of yours on the server, also ones you've deleted from this PC.", dataControl)}
        {@render row("Delete my online data", "Removes all of it from the server and turns online features off.", deleteControl)}
      {:else if identity.error}
        <div class="flex items-center justify-between gap-6 p-4">
          <div class="text-bad">{identity.error}</div>
          <div class="flex shrink-0 gap-2">
            <button class="btn" onclick={() => loadIdentity()}>Try again</button>
            <button class="btn" onclick={promptIdentity}>Set up again</button>
          </div>
        </div>
      {:else if identity.loaded}
        <div class="flex items-center justify-between gap-6 p-4">
          <div>
            <div class="font-medium">Nothing of yours is online</div>
            <div class="text-muted">
              The server doesn't know this PC. An identity is made the first time you upload or share, or when you bring
              yours from another PC with a recovery code.
            </div>
          </div>
          <button class="btn shrink-0" onclick={promptIdentity}>Set up</button>
        </div>
      {:else}
        <div class="p-4 text-muted">Connecting…</div>
      {/if}
    {/snippet}
    {@render group("You", "No account, just a key on this PC", you)}
  {/if}
  {#if error}
    <p class="text-sm text-bad" role="alert">{error}</p>
  {/if}
</div>

<OnlineDataDialog open={dataOpen} onclose={() => (dataOpen = false)} />
