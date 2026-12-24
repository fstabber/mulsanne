import { invoke } from "@tauri-apps/api/core";
import type {
  BoardSummary,
  DailySchedule,
  Filters,
  Friend,
  FriendBoardEntry,
  FriendInvite,
  FriendList,
  FriendRecord,
  FriendSession,
  LapRecord,
  LapTrace,
  Leaderboard,
  MonitorInfo,
  OnlineLap,
  OnlineMe,
  OnlineSession,
  PersonalBest,
  ResultEntry,
  SessionShare,
  SessionSummary,
  SharedSessionDetail,
  ShareStatus,
  Snapshot,
  Status,
  TrackMap,
  UploadState,
} from "./types";

export const api = {
  getSnapshot: () => invoke<Snapshot>("get_snapshot"),
  getStatus: () => invoke<Status>("get_status"),
  latestRelease: () => invoke<{ version: string; notes: string }>("latest_release"),
  getConfig: () => invoke<unknown>("get_config"),
  saveConfig: (config: unknown) => invoke<void>("save_config", { config }),
  setEditMode: (enabled: boolean) => invoke<void>("set_edit_mode", { enabled }),
  setOverlayVisible: (visible: boolean) => invoke<void>("set_overlay_visible", { visible }),
  setDemoMode: (enabled: boolean) => invoke<void>("set_demo_mode", { enabled }),
  setShortcut: (action: "edit" | "visibility", accelerator: string) =>
    invoke<void>("set_shortcut", { action, accelerator }),
  listMonitors: () => invoke<MonitorInfo[]>("list_monitors"),
  getPreviewSnapshot: () => invoke<Snapshot>("get_preview_snapshot"),
  listSessions: (opts: { track?: string | null; car?: string | null; limit?: number; offset?: number } = {}) =>
    invoke<SessionSummary[]>("list_sessions", opts),
  listLaps: (sessionId: number) => invoke<LapRecord[]>("list_laps", { sessionId }),
  listTrackLaps: (track: string, car?: string | null, validOnly = false, limit = 200) =>
    invoke<LapRecord[]>("list_track_laps", { track, car, validOnly, limit }),
  getLapTrace: (lapId: number) => invoke<LapTrace>("get_lap_trace", { lapId }),
  personalBests: () => invoke<PersonalBest[]>("personal_bests"),
  getFilters: () => invoke<Filters>("get_filters"),
  getTrackMap: (track: string) => invoke<TrackMap | null>("get_track_map", { track }),
  /** `removeOnline` also deletes the server's copies. */
  deleteLap: (lapId: number, removeOnline: boolean) => invoke<void>("delete_lap", { lapId, removeOnline }),
  deleteSession: (sessionId: number, removeOnline: boolean) => invoke<void>("delete_session", { sessionId, removeOnline }),
  sessionResults: (sessionId: number) => invoke<ResultEntry[]>("session_results", { sessionId }),
  dailyRaces: (force = false) => invoke<DailySchedule>("daily_races", { force }),
  onlineRegister: (displayName: string | null) => invoke<OnlineMe>("online_register", { displayName }),
  /** `null` when this PC has no online identity yet. */
  onlineMe: () => invoke<OnlineMe | null>("online_me"),
  onlineSetDisplayName: (displayName: string | null) => invoke<OnlineMe>("online_set_display_name", { displayName }),
  onlineDeleteData: () => invoke<void>("online_delete_data"),
  onlineRecoveryCode: () => invoke<string>("online_recovery_code"),
  onlineRestore: (code: string) => invoke<OnlineMe>("online_restore", { code }),
  onlineSetProfile: (enabled: boolean) => invoke<OnlineMe>("online_set_profile", { enabled }),
  onlineLaps: (offset = 0) => invoke<{ laps: OnlineLap[]; total: number }>("online_laps", { offset }),
  onlineSessions: () => invoke<OnlineSession[]>("online_sessions"),
  removeOnlineLap: (remoteId: string) => invoke<void>("remove_online_lap", { remoteId }),
  removeOnlineSession: (remoteId: string) => invoke<void>("remove_online_session", { remoteId }),
  friendsList: () => invoke<FriendList>("friends_list"),
  friendsInvite: () => invoke<FriendInvite>("friends_invite"),
  friendsCancelInvites: () => invoke<void>("friends_cancel_invites"),
  friendsAccept: (invite: string) => invoke<Friend>("friends_accept", { invite }),
  friendsRemove: (id: string) => invoke<void>("friends_remove", { id }),
  friendsRename: (id: string, name: string | null) => invoke<void>("friends_rename", { id, name }),
  friendSessions: (id: string) => invoke<FriendSession[]>("friend_sessions", { id }),
  friendSession: (id: string, sessionId: string) => invoke<SharedSessionDetail>("friend_session", { id, sessionId }),
  friendRecords: (id: string) => invoke<FriendRecord[]>("friend_records", { id }),
  friendBoard: (track: string, carClass: string) => invoke<FriendBoardEntry[]>("friend_board", { track, carClass }),
  sessionShares: () => invoke<SessionShare[]>("session_shares"),
  /** Neither audience stops sharing. */
  shareSession: (sessionId: number, friends: boolean, link: boolean) =>
    invoke<void>("share_session", { sessionId, friends, link }),
  /** Applies changed sharing settings now. */
  syncSharing: () => invoke<void>("sync_sharing"),
  openSharedPage: (kind: "live" | "session" | "driver", id: string) => invoke<void>("open_shared_page", { kind, id }),
  uploadLaps: (lapIds: number[]) => invoke<number>("upload_laps", { lapIds }),
  lapUploadStates: () => invoke<UploadState[]>("lap_upload_states"),
  removeLapUpload: (lapId: number) => invoke<void>("remove_lap_upload", { lapId }),
  liveShareStart: () => invoke<ShareStatus>("live_share_start"),
  liveShareStop: () => invoke<void>("live_share_stop"),
  liveShareStatus: () => invoke<ShareStatus | null>("live_share_status"),
  liveShareOpen: () => invoke<void>("live_share_open"),
  liveShareSetFriends: (friends: boolean) => invoke<void>("live_share_set_friends", { friends }),
  leaderboard: (query: {
    track: string;
    carClass: string;
    car?: string | null;
    sessionType?: string | null;
    gameVersion?: number | null;
    limit?: number;
    offset?: number;
  }) => invoke<Leaderboard>("leaderboard", { query }),
  leaderboardBoards: () => invoke<BoardSummary[]>("leaderboard_boards"),
  carLiveries: () => invoke<string[]>("car_liveries"),
  rankedLapTrace: (remoteId: string) => invoke<LapTrace>("ranked_lap_trace", { remoteId }),
};
