// Browser-only preview: fakes the Tauri backend with demo fixtures so the UI can
// be developed in a normal browser (`pnpm dev`, then open http://localhost:1420
// or http://localhost:1420/#overlay; add ?nolive to simulate the game not running,
// ?nolaps for a fresh install with nothing recorded, ?seen=0.6.0 to show the
// introduction to friends as if updating from that version (add &intro=done for
// the changelog), ?screenshot for website screenshots
// (no demo labels), ?sharing to start with online features
// on, friends, and live timing being shared, ?usageMinutes=30 to show the GitHub
// star popup after the usage threshold, ?page=rankings to
// open a page directly).
// Generate fixtures first:
//   cd src-tauri && cargo run --example export_fixtures -- ../src/dev/fixtures
import { emit } from "@tauri-apps/api/event";
import { mockConvertFileSrc, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { version } from "../../package.json";

/** `inApp`: inside the real Tauri window (`VITE_DEMO=1 pnpm tauri dev`), where the demo-tauri shims route commands here. */
export async function install(inApp = false) {
  const res = await fetch(new URL("./fixtures/fixtures.json", import.meta.url));
  if (!res.ok) {
    console.warn("dev mock: fixtures missing, run the export_fixtures example");
    return;
  }
  const params = new URLSearchParams(location.search);
  // ?page=overlays opens that page directly.
  if (params.has("page")) (await import("../companion/nav.svelte")).nav.page = params.get("page") as never;
  // ?page=friend&friend=f1 opens a friend (with ?sharing).
  if (params.has("friend")) (await import("../companion/nav.svelte")).nav.friendId = params.get("friend");
  // ?screenshot presents the demo as a real session at Le Mans, for website and
  // README screenshots: no "Demo data" labels and the game's own track name.
  let text = await res.text();
  if (params.has("screenshot"))
    text = text.replaceAll('"source":"demo"', '"source":"lmu"').replaceAll("Le Mans (Demo)", "Circuit de la Sarthe");
  const fx = JSON.parse(text);
  const sharing = params.has("sharing") || inApp;
  let config: unknown = {
    ...(sharing && { online: { enabled: true, friends: { sessions: "manual", records: true, live: true } } }),
    general: {
      ...(params.has("seen") && { lastSeenVersion: params.get("seen") }),
      ...(params.get("intro") === "done" && { friendsIntroDone: true }),
      ...(params.has("usageMinutes") && { starPromptUsageMs: Number(params.get("usageMinutes")) * 60_000 }),
    },
  };
  let editMode = location.hash.includes("edit");
  const noLive = params.has("nolive");
  if (params.has("nolaps")) Object.assign(fx, { sessions: [], laps: [], traces: {}, results: {}, personalBests: [], filters: { tracks: [], cars: [] } });
  let previewFrame = 0;
  const now = () => Math.floor(Date.now() / 1000);
  const day = 86_400;
  type Me = { id: string; displayName: string | null; createdAt: number; profileId: string | null };
  let onlineMe: Me | null = sharing ? { id: "mock-user", displayName: "Late_Apex_4821", createdAt: now(), profileId: null } : null;
  const needMe = () => {
    if (!onlineMe) throw "Online features are not set up on this PC";
    return onlineMe;
  };
  // Friends share the fixture session and variations of the personal bests.
  const friend = (id: string, name: string | null, live: string | null = null) => ({
    id, name, nickname: null as string | null, sessions: 3, records: fx.personalBests.length + (id === "f1" ? 2 : 1), live,
  });
  let friends = sharing
    ? [friend("f1", "Misty_Hairpin_2207", "3f2a9c4e1b7d4f0a8e6c2d1b9a7f5e3c"), friend("f2", "T. Kristensen"), { ...friend("f3", null), sessions: 0, records: 0 }]
    : [];
  let openInvites = 0;
  const FRIEND_CARS: Record<string, [string, string]> = {
    f1: ["50_26_FERR45066807", "Ferrari 499P"],
    f2: ["7_26_TOYOT18793560", "Toyota TR010 Hybrid"],
  };
  const FRIEND_TRACKS: Record<string, [string, string, string, string, number][]> = {
    f1: [
      ["Circuit de Spa-Francorchamps", "Ferrari 499P", "Hypercar", "50_26_FERR45066807", 122.918],
      ["Autodromo Nazionale Monza", "Oreca 07 Gibson", "LMP2", "24_26_NIEL37A85D27", 99.204],
    ],
    f2: [["Autodromo Nazionale Monza", "Toyota TR010 Hybrid", "Hypercar", "7_26_TOYOT18793560", 95.871]],
  };
  const friendRecords = (id: string) => {
    if (!FRIEND_CARS[id]) return [];
    const record = (track: string, car: string, carClass: string, vehFile: string, t: number, daysAgo: number) =>
      ({ track, car, carClass, vehFile, lapTime: t, s1: t * 0.3, s2: t * 0.4, s3: t * 0.3, recordedAt: now() - daysAgo * day });
    const [vehFile, car] = FRIEND_CARS[id];
    return [
      ...fx.personalBests.map((b: any) => record(b.track, car, b.carClass, vehFile, b.lapTime * (id === "f1" ? 0.996 : 1.007), 3)),
      ...FRIEND_TRACKS[id].map(([track, c, cls, veh, t], i) => record(track, c, cls, veh, t, 9 + i * 6)),
    ];
  };
  /** The fixture laps, scaled to the session's best. */
  const friendLaps = (bestLap: number) => {
    const k = bestLap / Math.min(...fx.laps.map((l: any) => l.lapTime));
    return [...fx.laps]
      .sort((a: any, b: any) => a.lapNumber - b.lapNumber)
      .map((l: any) => ({ number: l.lapNumber, lapTime: l.lapTime * k, s1: l.s1 && l.s1 * k, s2: l.s2 && l.s2 * k, s3: l.s3 && l.s3 * k, valid: l.valid, outLap: l.outLap, inLap: l.inLap }));
  };
  const summary = (s: any, over = {}) => ({
    track: s.track, sessionType: s.sessionType, car: s.car, carClass: s.carClass, vehFile: s.vehFile, startedAt: s.startedAt,
    position: s.position ?? null, classPosition: s.classPosition ?? null, cars: s.position ? 22 : null, lapCount: s.lapCount, bestLap: s.bestLap, ...over,
  });
  const friendSessions = (id: string) => {
    if (!FRIEND_CARS[id] || !fx.sessions.length) return [];
    const [vehFile, car] = FRIEND_CARS[id];
    const [track, car2, carClass, veh2, bestLap] = FRIEND_TRACKS[id][0];
    const drive = (over: object) => summary(fx.sessions[0], { position: null, classPosition: null, cars: null, ...over });
    return [
      drive({ vehFile, car, carClass: "Hypercar", sessionType: "Race", position: id === "f1" ? 2 : 7, classPosition: id === "f1" ? 2 : 5, cars: 22, startedAt: now() - day }),
      drive({ vehFile, car, carClass: "Hypercar", sessionType: "Qualifying", startedAt: now() - day - 2400 }),
      drive({ track, vehFile: veh2, car: car2, carClass, bestLap, sessionType: "Practice", startedAt: now() - 6 * day }),
    ].map((session, i) => ({ id: `${id}-s${i}`, session }));
  };
  const shares = new Map<number, any>();
  const onlineLaps = () => [
    ...[...uploadStates.values()].filter((u) => u.remoteId).map((u) => {
      const l = fx.laps.find((x: any) => x.id === u.lapId) ?? fx.personalBests.find((b: any) => b.lapId === u.lapId);
      return { id: u.remoteId, track: l.track, car: l.car, carClass: l.carClass, sessionType: "Race", lapTime: l.lapTime, anonymous: false, status: "ranked", hasTrace: true, recordedAt: l.recordedAt };
    }),
    ...orphans,
  ];
  // Uploaded once; the session is no longer on this PC.
  let orphans = sharing
    ? [{ id: "orphan-1", track: "Autodromo Nazionale Monza", car: "Oreca 07 Gibson", carClass: "LMP2", sessionType: "Practice", lapTime: 101.482, anonymous: true, status: "ranked", hasTrace: false, recordedAt: now() - 40 * day }]
    : [];
  const newShare = () => ({
    id: "3f2a9c4e1b7d4f0a8e6c2d1b9a7f5e3c",
    url: "https://mulsanne.xyz/live#3f2a9c4e1b7d4f0a8e6c2d1b9a7f5e3c",
    expiresAt: Math.floor(Date.now() / 1000) + 26 * 3600,
    viewers: 3,
    friends: (config as any)?.online?.friends?.live ?? false,
    error: null,
    ended: false,
  });
  let share: ReturnType<typeof newShare> | null = sharing ? newShare() : null;
  const uploadStates = new Map<number, { lapId: number; status: string; remoteId: string | null; error: string | null; trace: string | null }>();

  if (!inApp) {
    mockWindows("main");
    mockConvertFileSrc("linux");
  }
  const handler = (cmd: string, args: any) => {
      switch (cmd) {
        case "plugin:app|version":
          return version;
        case "plugin:opener|open_url":
          window.open(args.url, "_blank", "noopener,noreferrer");
          return;
        case "get_snapshot":
          return noLive ? null : fx.frames[0];
        case "get_preview_snapshot":
          return fx.frames[previewFrame++ % fx.frames.length];
        case "get_status":
          return { demo: !params.has("screenshot"), editMode, overlayVisible: true, gameFocused: false, experimentalLinux: false, waylandOverlay: false, titleBar: "app", decorationLayout: null, dataDir: "C:\\mock" };
        case "list_monitors":
          return [
            { name: "\\\\.\\DISPLAY1", width: 2560, height: 1440, x: 0, y: 0, primary: true },
            { name: "\\\\.\\DISPLAY2", width: 1920, height: 1080, x: 2560, y: 0, primary: false },
          ];
        case "get_config":
          return config;
        case "save_config":
          config = args.config;
          emit("config-changed", config);
          return;
        case "set_edit_mode":
          editMode = args.enabled;
          emit("edit-mode", editMode);
          return;
        case "list_sessions":
          // Fixtures come from the demo sim; present them as game data so online uploads can be previewed.
          return fx.sessions.map((s: any) => ({ ...s, source: "lmu", gameVersion: 1124 }));
        case "list_laps":
          return fx.laps;
        case "session_results":
          return fx.results?.[String(args.sessionId)] ?? [];
        case "list_track_laps":
          return [...fx.laps].sort((a: any, b: any) => a.lapTime - b.lapTime);
        case "get_lap_trace":
          return fx.traces[String(args.lapId)];
        case "personal_bests":
          return fx.personalBests.map((b: any) => ({ ...b, fromGame: true }));
        case "get_filters":
          return fx.filters;
        case "get_track_map":
          return fx.trackMap;
        case "daily_races": {
          const at = (min: number) => Math.ceil(Date.now() / 300_000) * 300_000 + min * 60_000;
          const race = (name: string, tier: string, track: string, duration: string, first: number, every: number) => ({
            name, tier, track, duration, image: null,
            starts: [0, 1, 2, 3].map((i) => at(first + i * every)).filter((t) => t < at(0) + 4 * 3_600_000),
          });
          const races = [
            race("Logitech McLaren G Challenge Winter - Q2", "beginner", "Monza", "30 minutes", 15, 45),
            race("Hypercar Fixed", "beginner", "Le Mans", "32 minutes", 5, 45),
            race("LMGT3 Fixed", "beginner", "Fuji Wec 2023", "32 minutes", 25, 45),
            race("ELMS Sprint Trophy", "intermediate", "Spa Francorchamps", "44 minutes", 10, 60),
            race("LMGT3 Sprint Cup", "intermediate", "Laguna Seca", "44 minutes", 30, 60),
            race("Prototype Fixed", "intermediate", "Long Beach 2026", "44 minutes", 40, 60),
            race("One Stint Sprint", "advanced", "Bahrain Wec 2023", "55 minutes", 20, 90),
            race("ELMS Super 60", "advanced", "Portimao Wec 2023", "1h 13 minutes", 50, 90),
            race("WEC-Xperience", "advanced", "Silverstone 2025", "1h 14 minutes", 70, 90),
          ];
          return { races, fetchedAt: Date.now() };
        }
        case "online_register":
          onlineMe ??= { id: "mock-user", displayName: args.displayName ?? null, createdAt: now(), profileId: null };
          return { ...onlineMe };
        case "online_restore":
          if (args.code.replace(/[^a-z0-9]/gi, "").length !== 55) throw "That isn't a complete recovery code";
          onlineMe = { id: "mock-user", displayName: "Late_Apex_4821", createdAt: now(), profileId: null };
          return { ...onlineMe };
        case "online_me":
          return onlineMe && { ...onlineMe };
        case "online_set_display_name":
          needMe().displayName = args.displayName?.trim() || null;
          return { ...onlineMe };
        case "online_set_profile":
          if (args.enabled && !needMe().displayName) throw "A public profile needs a display name; set one first";
          needMe().profileId = args.enabled ? "9d1c7a52e0b84f6f8a3b5c1d2e4f6a70" : null;
          return { ...onlineMe };
        case "online_recovery_code":
          needMe();
          return "7K3QX-M9TVB-2HRWD-5NPEA-8YJ4S-C6G1Z-QFXK7-3VB9T-M2HWR-D5NPE-A8YJ4";
        case "online_delete_data":
          onlineMe = null;
          friends = [];
          openInvites = 0;
          orphans = [];
          uploadStates.clear();
          shares.clear();
          emit("lap-uploads-changed", null);
          emit("session-shares-changed", null);
          return;
        case "online_laps":
          return { laps: onlineLaps(), total: onlineLaps().length };
        case "online_sessions":
          return [...shares.values()].filter((s) => s.status === "shared").map((s) => ({
            id: `share-${s.sessionId}`, friends: s.friends, linkId: s.link ? "mock" : null, expiresAt: s.expiresAt,
            session: summary(fx.sessions.find((x: any) => x.id === s.sessionId)),
          }));
        case "remove_online_lap":
          orphans = orphans.filter((l) => l.id !== args.remoteId);
          for (const [id, u] of uploadStates) if (u.remoteId === args.remoteId) uploadStates.delete(id);
          emit("lap-uploads-changed", null);
          return;
        case "remove_online_session":
          shares.delete(Number(args.remoteId.replace("share-", "")));
          emit("session-shares-changed", null);
          return;
        case "session_shares":
          return [...shares.values()];
        case "share_session": {
          const { sessionId, friends, link } = args;
          if (!friends && !link) shares.delete(sessionId);
          else {
            const url = "https://mulsanne.xyz/session#b41f0c9e7d2a4e58a6c3f1d09b7e2a64";
            shares.set(sessionId, { sessionId, friends, link, url: link ? url : null, status: "shared", expiresAt: now() + 90 * day, error: null });
          }
          emit("session-shares-changed", null);
          return;
        }
        case "delete_session":
          fx.sessions = fx.sessions.filter((s: any) => s.id !== args.sessionId);
          shares.delete(args.sessionId);
          return;
        case "delete_lap":
          fx.laps = fx.laps.filter((l: any) => l.id !== args.lapId);
          uploadStates.delete(args.lapId);
          emit("lap-uploads-changed", null);
          return;
        case "friends_list":
          needMe();
          return { friends: structuredClone(friends), openInvites };
        case "friends_invite":
          openInvites++;
          return { url: "https://mulsanne.xyz/friend#Vt3kq8ZrN1xWm5LbYc0dHg", expiresAt: now() + 7 * day };
        case "friends_cancel_invites":
          openInvites = 0;
          return;
        case "friends_accept": {
          if (!/#[\w-]{22}$/.test(args.invite.trim())) throw "That isn't a friend invite. Paste the whole link you were sent.";
          const added = friend("f2", "T. Kristensen");
          friends = [...friends.filter((f) => f.id !== added.id), added];
          return added;
        }
        case "friends_remove":
          friends = friends.filter((f) => f.id !== args.id);
          return;
        case "friends_rename":
          friends = friends.map((f) => (f.id === args.id ? { ...f, nickname: args.name } : f));
          return;
        case "friend_sessions":
          return friendSessions(args.id);
        case "friend_session": {
          const session = friendSessions(args.id).find((s) => s.id === args.sessionId)!.session;
          return { session, laps: friendLaps(session.bestLap) };
        }
        case "friend_records":
          return friendRecords(args.id);
        case "friend_board":
          return friends.flatMap((f) =>
            friendRecords(f.id)
              .filter((r: any) => r.track === args.track && r.carClass === args.carClass)
              .map((r: any) => ({ ...r, friend: f.id, name: f.name })),
          );
        case "open_shared_page":
          window.open(`https://mulsanne.xyz/${args.kind}#${args.id}`, "_blank", "noopener,noreferrer");
          return;
        case "upload_laps": {
          const ids: number[] = args.lapIds.filter((id: number) => !uploadStates.has(id));
          for (const id of ids) uploadStates.set(id, { lapId: id, status: "queued", remoteId: null, error: null, trace: null });
          emit("lap-uploads-changed", null);
          setTimeout(() => {
            for (const id of ids) uploadStates.set(id, { lapId: id, status: "ranked", remoteId: `mock-${id}`, error: null, trace: null });
            emit("lap-uploads-changed", null);
          }, 800);
          return ids.length;
        }
        case "ranked_lap_trace": {
          // Another driver's lap: a fixture lap made ~2% faster.
          const t = Object.values(fx.traces)[1] as any;
          return { ...t, t: t.t.map((x: number) => x * 0.98), speed: t.speed.map((x: number) => x * 1.02) };
        }
        case "live_share_start":
          share = newShare();
          return share;
        case "live_share_stop":
          share = null;
          emit("live-share-changed", null);
          return;
        case "live_share_status":
          return share;
        case "live_share_set_friends":
          if (share) {
            share = { ...share, friends: args.friends };
            emit("live-share-changed", share);
          }
          return;
        case "live_share_open":
          if (share) window.open(share.url, "_blank", "noopener,noreferrer");
          return;
        case "lap_upload_states":
          return [...uploadStates.values()];
        case "remove_lap_upload":
          uploadStates.delete(args.lapId);
          emit("lap-uploads-changed", null);
          return;
        case "car_liveries":
          return ["36_26_ALPI20490502", "51_25_AFCO7A98A690", "83_26_AFCO45368276"];
        case "leaderboard_boards": {
          const pbs: any[] = fx.personalBests;
          const own = pbs.map((b) => ({ track: b.track, carClass: b.carClass, drivers: 12, bestLap: b.lapTime - 1.234, gameVersions: [1124, 1123] }));
          // The server sends one board per track and class, in no particular order.
          const extra = [
            ["Road America", "GT3", 128.4],
            ["Road America", "LMP2_ELMS", 114.9],
            ["Road America", "Hypercar", 110.2],
            ["Autodromo Nazionale Monza", "LMP2", 99.8],
            ["Autodromo Nazionale Monza", "LMP2_ELMS", 98.9],
            ["Autodromo Nazionale Monza", "GT3", 106.1],
          ].map(([track, carClass, bestLap]) => ({ track, carClass, drivers: 4, bestLap, gameVersions: [1124] }));
          return [...extra.slice(3), ...own, ...extra.slice(0, 3)];
        }
        case "leaderboard": {
          const q = args.query;
          const pb = (fx.personalBests as any[]).find((b) => b.track === q.track && b.carClass === q.carClass);
          const names = ["T. Kristensen", null, "J. Ickx", "F. Alonso", null, "A. McNish", "S. Buemi", "D. Bell"];
          // A different car, team and livery per driver, from the game's 2026 renders: [veh file, car, vehicle name].
          const oreca = "Oreca 07 Gibson";
          const cars: Record<string, [string, string, string][]> = {
            Hypercar: [
              ["50_26_FERR45066807", "Ferrari 499P", "Ferrari AF Corse 2026 #50:LM"],
              ["7_26_TOYOT18793560", "Toyota TR010 Hybrid", "Toyota Gazoo Racing 2026 #7:LM"],
              // Older uploads carry no livery file, only the vehicle name.
              ["", "Ferrari 499P", "AF Corse 2026 #83:LM"],
              ["12_26_JOTA50003117", "Cadillac V-Series.R", "Cadillac Hertz Team Jota 2026 #12:LM"],
              ["36_26_ALPI20490502", "Alpine A424", "Alpine Endurance Team 2026 #36:LM"],
              ["20_26_WRT_40613364", "BMW M Hybrid V8", "BMW M Team WRT 2026 #20:LM"],
              ["007_26_THO22699059", "Aston Martin Valkyrie", "Aston Martin THOR Team 2026 #007:LM"],
              ["93_26_PEUG26011673", "Peugeot 9X8", "Peugeot TotalEnergies 2026 #93:LM"],
            ],
            LMP2: [
              ["24_26_NIEL37A85D27", oreca, "Nielsen Racing 2026 #24:ELMS"],
              ["43_26_INTEBFEF5F1A", oreca, "Inter Europol Competition 2026 #43:ELMS"],
              ["22_26_UNIT48490510", oreca, "United Autosports 2026 #22:ELMS"],
              ["30_26_DUQU13852371", oreca, "Duqueine Team 2026 #30:ELMS"],
              ["28_26_IDEC52704256", oreca, "IDEC Sport 2026 #28:ELMS"],
              ["25_26_APR_14077374", oreca, "Algarve Pro Racing 2026 #25:ELMS"],
              ["37_26_CLX_55395349", oreca, "CLX Motorsport 2026 #37:ELMS"],
              ["47_26_CLX_33830875", oreca, "CLX Motorsport 2026 #47:ELMS"],
            ],
            GT3: [
              ["92_26_MANT22466058", "Porsche 911 GT3 R", "Manthey 2026 #92:LM"],
              ["33_26_TFSP74306766", "Corvette Z06 GT3.R", "TF Sport 2026 #33:LM"],
              ["21_26_AFCO31910023", "Ferrari 296 GT3", "Vista AF Corse 2026 #21:LM"],
              ["87_26_AKKO35783817", "Lexus RC F GT3", "Akkodis ASP Team 2026 #87:LM"],
              ["88_26_PROT11517799", "Ford Mustang GT3", "Proton Competition 2026 #88:LM"],
              ["69_26_WRT_29233637", "BMW M4 GT3", "Team WRT 2026 #69:LM"],
              ["27_26_THOR22130173", "Aston Martin Vantage AMR GT3", "Heart of Racing Team 2026 #27:LM"],
              ["61_26_IRON17109319", "Mercedes-AMG GT3", "Iron Lynx 2026 #61:LM"],
            ],
          };
          const pool = cars[q.carClass === "LMP2_ELMS" ? "LMP2" : q.carClass] ?? cars.Hypercar;
          const entries = names.map((driver, i) => {
            const t = (pb?.lapTime ?? 100) - 1.234 + i * 0.41;
            const [vehFile, car, vehicleName] = pool[i];
            return {
              rank: i + 1, lapId: `other-${i}`, driver, car, vehicleName,
              vehFile, sessionType: i % 2 ? "Race" : "Practice",
              gameVersion: i < 5 ? 1124 : 1123,
              hasTrace: i !== 2,
              lapTime: t, s1: t * 0.3, s2: t * 0.4, s3: t * 0.3, recordedAt: now() - i * day, profile: i === 2 ? "9d1c7a52e0b84f6f8a3b5c1d2e4f6a71" : null,
            };
          });
          const mine = pb && uploadStates.get(pb.lapId)?.remoteId;
          if (mine) {
            entries.splice(3, 0, { ...entries[3], lapId: mine, driver: onlineMe?.displayName ?? null, lapTime: pb.lapTime, s1: pb.s1, s2: pb.s2, s3: pb.s3 });
            entries.forEach((e, i) => (e.rank = i + 1));
          }
          const filtered = entries.filter(
            (e) => (!q.sessionType || e.sessionType === q.sessionType) && (!q.gameVersion || e.gameVersion === q.gameVersion),
          );
          return { entries: filtered, total: filtered.length };
        }
        default:
          return null;
      }
    };
  if (inApp) (globalThis as any).__MULSANNE_DEMO_IPC__ = handler;
  else mockIPC(handler, { shouldMockEvents: true });

  if (noLive) return;
  let i = 0;
  setInterval(() => {
    emit("snapshot", fx.frames[i++ % fx.frames.length]);
  }, 50);
}
