import { untrack } from "svelte";
import { api } from "./api";
import { config } from "./config.svelte";
import { identity, loadIdentity } from "./identity.svelte";
import type { Friend } from "./types";

/** How often to look for friends going live while the window is visible (ms). */
const REFRESH = 60_000;

class Friends {
  /** Live ones first, then by name. `null` until loaded. */
  list = $state<Friend[] | null>(null);
  openInvites = $state(0);
  error = $state("");
  /** The "Add a friend" dialog is open (rendered by AddFriendDialog). */
  adding = $state(false);
}

export const friends = new Friends();

/** What to call a friend: this PC's nickname, then the name they chose. */
export function friendLabel(f: { nickname?: string | null; name: string | null }): string {
  return f.nickname || f.name || "Anonymous";
}

export async function refreshFriends() {
  try {
    const res = await api.friendsList();
    friends.list = res.friends.sort(
      (a, b) => Number(!!b.live) - Number(!!a.live) || friendLabel(a).localeCompare(friendLabel(b), undefined, { sensitivity: "base" }),
    );
    friends.openInvites = res.openInvites;
    friends.error = "";
  } catch (e) {
    friends.error = String(e);
  }
}

export function forgetFriends() {
  friends.list = null;
  friends.openInvites = 0;
  friends.error = "";
}

/**
 * Keeps the list and who's live current while online features are on and the
 * window is visible. Asks nothing without an identity. Call while a component
 * initialises.
 */
export function watchFriends() {
  $effect(() => {
    if (!config.value.online.enabled) return forgetFriends();
    // Runs again once there's an identity.
    void identity.me;
    const refresh = async () => {
      if (document.hidden) return;
      await loadIdentity();
      if (identity.me) await refreshFriends();
    };
    untrack(() => void refresh());
    const timer = setInterval(refresh, REFRESH);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", refresh);
    };
  });
}
