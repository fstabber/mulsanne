import { api } from "./api";
import { config, saveConfigNow } from "./config.svelte";
import type { OnlineMe } from "./types";

/**
 * This PC's online identity: a key, not an account. Reading the rankings
 * needs none; it's set up the first time something is uploaded or shared.
 */
class Identity {
  me = $state<OnlineMe | null>(null);
  /** Asked the server (or found there is none). */
  loaded = $state(false);
  error = $state("");
  /** The set-up dialog is open (rendered by IdentityDialog). */
  prompting = $state(false);
}

export const identity = new Identity();

let loading: Promise<void> | null = null;
let settle: ((ok: boolean) => void) | null = null;

/** Loads the identity once. Only talks to the server while online features are on. */
export function loadIdentity(): Promise<void> {
  if (!config.value.online.enabled || identity.loaded) return Promise.resolve();
  loading ??= api
    .onlineMe()
    .then(
      (me) => {
        identity.me = me;
        identity.loaded = true;
        identity.error = "";
      },
      (e) => {
        identity.error = String(e);
      },
    )
    .finally(() => (loading = null));
  return loading;
}

/** Opens the set-up dialog. Resolves to whether there is an identity afterwards. */
export function promptIdentity(): Promise<boolean> {
  settle?.(false);
  identity.prompting = true;
  return new Promise((resolve) => (settle = resolve));
}

/**
 * Call before anything that needs an identity. Asks the user to set one up,
 * and turn online features on, when needed; false when they'd rather not.
 */
export async function ensureIdentity(): Promise<boolean> {
  if (config.value.online.enabled) {
    await loadIdentity();
    // With an error (offline) the action itself reports what's wrong.
    if (identity.me || identity.error) return true;
  }
  return promptIdentity();
}

/** Closes the dialog; with `me`, turns online features on. */
export async function settleIdentity(me: OnlineMe | null) {
  if (me) {
    identity.me = me;
    identity.loaded = true;
    identity.error = "";
    config.value.online.enabled = true;
    // Whatever asked for the identity runs next, and the backend reads the setting from disk.
    await saveConfigNow();
  }
  identity.prompting = false;
  settle?.(me !== null);
  settle = null;
}

export function forgetIdentity() {
  identity.me = null;
  identity.loaded = false;
  identity.error = "";
}
