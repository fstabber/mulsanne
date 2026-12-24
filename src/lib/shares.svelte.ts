import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { SessionShare } from "./types";

/** How sessions on this PC are shared, keyed by session id. */
class Shares {
  bySession = $state<Record<number, SessionShare>>({});
}

export const shares = new Shares();

let started = false;

async function refresh() {
  const all = await api.sessionShares();
  shares.bySession = Object.fromEntries(all.map((s) => [s.sessionId, s]));
}

/** Loads the shares and keeps them current. Safe to call repeatedly. */
export function watchShares() {
  if (started) return;
  started = true;
  void refresh();
  void listen("session-shares-changed", () => void refresh());
}

/** The share while others can see it: not stopped, waiting or expired. */
export function activeShare(sessionId: number): SessionShare | null {
  const s = shares.bySession[sessionId];
  return s?.status === "shared" && (s.expiresAt ?? 0) * 1000 > Date.now() ? s : null;
}
