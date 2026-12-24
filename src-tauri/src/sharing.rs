//! What this PC shares with friends and by link, and keeping the server's
//! copy in step: shared sessions, records for friends, and removals.
//!
//! Friends and the public rankings are separate. Sharing here never ranks a
//! lap, and ranking one (`lap_uploads`) never shows it to friends.
//!
//! Nothing here says when someone is driving: a session goes to friends on
//! its own only after it's over ([`IDLE`]).

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ed25519_dalek::SigningKey;
use reqwest::{Method, StatusCode};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::db::{err, livery_key, Db, DbResult};
use crate::friends::{FriendRecord, SharedLap, SharedSummary};
use crate::online::{self, RequestError, Settings};
use crate::AppState;

pub const EVENT: &str = "session-shares-changed";
/// A session is over when it has had no new lap for this long (s), or a newer
/// one has started. Longer than any lap behind the safety car.
const IDLE: i64 = 20 * 60;
/// How long the answer to "do I have friends?" is good for.
const FRIENDS_CHECK: Duration = Duration::from_secs(10 * 60);
/// Records per request; the server's limit.
const MAX_SYNC: usize = 200;

pub const SCHEMA: &str = r#"
-- Sessions shared with friends or by link.
CREATE TABLE IF NOT EXISTS session_shares (
    session_id  INTEGER PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
    remote_id   TEXT NOT NULL,      -- UUID picked here; the server knows the share by it
    friends     INTEGER NOT NULL,
    link        INTEGER NOT NULL,
    link_id     TEXT,
    -- queued (waits until the session is over) | shared | rejected | stopped (never shared on its own again)
    status      TEXT NOT NULL,
    sent        TEXT,               -- `SESSION_STATE` when it was last sent
    expires_at  INTEGER,
    error       TEXT
);
-- Laps and sessions to delete from the server; their local copies may be gone.
CREATE TABLE IF NOT EXISTS remote_removals (
    kind       TEXT NOT NULL,       -- lap | session
    remote_id  TEXT NOT NULL,
    PRIMARY KEY (kind, remote_id)
);
-- Records friends can see now, as this PC last sent them.
CREATE TABLE IF NOT EXISTS friend_records_sent (
    track        TEXT NOT NULL,
    car          TEXT NOT NULL,
    lap_time     REAL NOT NULL,
    recorded_at  INTEGER NOT NULL,
    PRIMARY KEY (track, car)
);
-- What this PC calls friends. Never sent.
CREATE TABLE IF NOT EXISTS friend_names (
    friend_id  TEXT PRIMARY KEY,
    name       TEXT NOT NULL
);
"#;

/// Changes when a session gains or loses laps or gets results. Needs `sessions s`.
const SESSION_STATE: &str = "((SELECT COUNT(*) FROM laps WHERE session_id = s.id) || ':' || COALESCE(s.results, ''))";

/// How a local session is shared, for the companion.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionShare {
    pub session_id: i64,
    pub friends: bool,
    pub link: bool,
    /// `https://mulsanne.xyz/session#…`
    pub url: Option<String>,
    pub status: String,
    pub expires_at: Option<i64>,
    pub error: Option<String>,
}

/// A session to send to the server.
#[derive(Debug, Clone, PartialEq)]
pub struct OutgoingSession {
    pub session_id: i64,
    pub remote_id: String,
    pub friends: bool,
    pub link: bool,
    pub state: String,
    pub summary: SharedSummary,
    pub laps: Vec<SharedLap>,
}

/// What changed in this PC's records since friends last got them.
#[derive(Debug, Default, PartialEq)]
pub struct RecordChanges {
    /// `(track, car)` whose record is gone or slower now.
    pub removed: Vec<(String, String)>,
    pub records: Vec<FriendRecord>,
}

#[derive(Deserialize)]
struct Shared {
    link_id: Option<String>,
    expires_at: i64,
}

/// Whether the driver has friends, so nothing is sent for nobody to see.
#[derive(Default)]
pub struct FriendCheck(Mutex<Option<(Instant, bool)>>);

impl FriendCheck {
    pub fn set(&self, any: bool) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), any));
    }

    pub fn forget(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn get(&self) -> Option<bool> {
        let checked = *self.0.lock().unwrap_or_else(|e| e.into_inner());
        checked.filter(|(at, _)| at.elapsed() < FRIENDS_CHECK).map(|(_, any)| any)
    }
}

fn new_uuid() -> Result<String, String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| format!("Could not generate an id: {e}"))?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    Ok(format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]))
}

impl Db {
    pub fn session_shares(&self) -> DbResult<Vec<SessionShare>> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare("SELECT session_id, friends, link, link_id, status, expires_at, error FROM session_shares")
            .map_err(err)?;
        let rows = stmt
            .query_map([], |r| {
                let link_id: Option<String> = r.get(3)?;
                Ok(SessionShare {
                    session_id: r.get(0)?,
                    friends: r.get(1)?,
                    link: r.get(2)?,
                    url: link_id.and_then(|id| crate::friends::page_url("session", &id).ok()),
                    status: r.get(4)?,
                    expires_at: r.get(5)?,
                    error: r.get(6)?,
                })
            })
            .map_err(err)?;
        rows.collect::<Result<_, _>>().map_err(err)
    }

    /// Queues a session for friends, to go out when it's over. Leaves
    /// sessions alone that are shared already or that the user stopped sharing.
    pub fn queue_session_share(&self, session_id: i64) -> DbResult<bool> {
        let added = self
            .conn()
            .execute(
                "INSERT OR IGNORE INTO session_shares (session_id, remote_id, friends, link, status)
                 SELECT id, ?2, 1, 0, 'queued' FROM sessions WHERE id = ?1 AND source = 'lmu'",
                params![session_id, new_uuid()?],
            )
            .map_err(err)?;
        Ok(added > 0)
    }

    /// Drops sessions queued by "every session" after it was turned off.
    pub fn drop_queued_shares(&self) -> DbResult<bool> {
        let dropped = self.conn().execute("DELETE FROM session_shares WHERE status = 'queued'", []).map_err(err)?;
        Ok(dropped > 0)
    }

    /// The session as others will see it, or `None` for demo data and
    /// sessions without laps.
    pub fn outgoing_session(&self, session_id: i64, friends: bool, link: bool) -> DbResult<Option<OutgoingSession>> {
        let laps: Vec<SharedLap> = self
            .list_laps(session_id)?
            .into_iter()
            .map(|l| SharedLap {
                number: l.lap_number,
                lap_time: l.lap_time,
                s1: l.s1,
                s2: l.s2,
                s3: l.s3,
                valid: l.valid,
                out_lap: l.out_lap,
                in_lap: l.in_lap,
            })
            .collect();
        if laps.is_empty() {
            return Ok(None);
        }
        let fresh_id = new_uuid()?;
        self.conn()
            .query_row(
                &format!(
                    "SELECT s.track, s.session_type, s.car, s.car_class, s.veh_file, s.started_at, r.position, r.class_position,
                            (SELECT COUNT(*) FROM session_results WHERE session_id = s.id), x.remote_id, {SESSION_STATE}
                     FROM sessions s
                     LEFT JOIN session_results r ON r.session_id = s.id AND r.is_player = 1
                     LEFT JOIN session_shares x ON x.session_id = s.id
                     WHERE s.id = ?1 AND s.source = 'lmu'"
                ),
                params![session_id],
                |r| {
                    let cars: i32 = r.get(8)?;
                    Ok(OutgoingSession {
                        session_id,
                        remote_id: r.get::<_, Option<String>>(9)?.unwrap_or(fresh_id),
                        friends,
                        link,
                        state: r.get(10)?,
                        summary: SharedSummary {
                            track: r.get(0)?,
                            session_type: r.get(1)?,
                            car: r.get(2)?,
                            car_class: r.get(3)?,
                            veh_file: livery_key(r.get(4)?),
                            started_at: r.get(5)?,
                            position: r.get(6)?,
                            class_position: r.get(7)?,
                            cars: (cars > 0).then_some(cars),
                            lap_count: laps.len() as i64,
                            best_lap: None,
                        },
                        laps,
                    })
                },
            )
            .optional()
            .map_err(err)
    }

    /// The next session to send: queued ones that are over, then shared ones
    /// that changed since. Expired shares stay expired.
    pub fn next_session_share(&self, now: i64) -> DbResult<Option<OutgoingSession>> {
        let next: Option<(i64, bool, bool)> = self
            .conn()
            .query_row(
                &format!(
                    "SELECT x.session_id, x.friends, x.link FROM session_shares x JOIN sessions s ON s.id = x.session_id
                     WHERE (x.status = 'queued' OR (x.status = 'shared' AND x.expires_at > ?1 AND x.sent <> {SESSION_STATE}))
                       AND EXISTS (SELECT 1 FROM laps WHERE session_id = s.id)
                       AND ((SELECT MAX(recorded_at) FROM laps WHERE session_id = s.id) + ?2 <= ?1
                            OR EXISTS (SELECT 1 FROM sessions n WHERE n.started_at > s.started_at AND n.source = 'lmu'))
                     ORDER BY x.status = 'shared', s.started_at LIMIT 1"
                ),
                params![now, IDLE],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(err)?;
        match next {
            Some((id, friends, link)) => self.outgoing_session(id, friends, link),
            None => Ok(None),
        }
    }

    pub fn set_session_shared(&self, s: &OutgoingSession, link_id: Option<&str>, expires_at: i64) -> DbResult<()> {
        self.conn()
            .execute(
                "INSERT INTO session_shares (session_id, remote_id, friends, link, link_id, status, sent, expires_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'shared', ?6, ?7)
                 ON CONFLICT(session_id) DO UPDATE SET friends = excluded.friends, link = excluded.link,
                     link_id = excluded.link_id, status = 'shared', sent = excluded.sent,
                     expires_at = excluded.expires_at, error = NULL",
                params![s.session_id, s.remote_id, s.friends, s.link, link_id, s.state, expires_at],
            )
            .map_err(err)?;
        Ok(())
    }

    fn set_share_rejected(&self, session_id: i64, error: &str) -> DbResult<()> {
        self.conn()
            .execute(
                "UPDATE session_shares SET status = 'rejected', error = ?2 WHERE session_id = ?1",
                params![session_id, error],
            )
            .map_err(err)?;
        Ok(())
    }

    /// Marks a session as not shared and queues the server's copy for
    /// deletion. It keeps its row, so "every session" doesn't share it again,
    /// but gets a new id, so sharing it later can't collide with the removal.
    pub fn stop_session_share(&self, session_id: i64) -> DbResult<()> {
        let mut conn = self.conn();
        let tx = conn.transaction().map_err(err)?;
        tx.execute(
            "INSERT OR IGNORE INTO remote_removals (kind, remote_id)
             SELECT 'session', remote_id FROM session_shares WHERE session_id = ?1 AND status <> 'stopped'",
            params![session_id],
        )
        .map_err(err)?;
        tx.execute(
            "UPDATE session_shares SET status = 'stopped', remote_id = ?2, friends = 0, link = 0, link_id = NULL,
                 sent = NULL, expires_at = NULL, error = NULL WHERE session_id = ?1",
            params![session_id, new_uuid()?],
        )
        .map_err(err)?;
        tx.commit().map_err(err)
    }

    /// The local session behind a share on the server, if this PC has it.
    pub fn session_of_share(&self, remote_id: &str) -> DbResult<Option<i64>> {
        self.conn()
            .query_row("SELECT session_id FROM session_shares WHERE remote_id = ?1", params![remote_id], |r| r.get(0))
            .optional()
            .map_err(err)
    }

    /// Queues deleting the server's copies of a session: its uploaded laps
    /// and the shared session. Call before deleting it locally, which forgets
    /// their ids.
    pub fn queue_session_removals(&self, session_id: i64) -> DbResult<()> {
        let conn = self.conn();
        conn.execute(
            "INSERT OR IGNORE INTO remote_removals (kind, remote_id)
             SELECT 'lap', u.remote_id FROM lap_uploads u JOIN laps l ON l.id = u.lap_id
             WHERE l.session_id = ?1 AND u.remote_id IS NOT NULL
             UNION ALL
             SELECT 'session', remote_id FROM session_shares WHERE session_id = ?1 AND status = 'shared'",
            params![session_id],
        )
        .map_err(err)?;
        Ok(())
    }

    /// Like [`Db::queue_session_removals`], for one lap.
    pub fn queue_lap_removal(&self, lap_id: i64) -> DbResult<()> {
        self.conn()
            .execute(
                "INSERT OR IGNORE INTO remote_removals (kind, remote_id)
                 SELECT 'lap', remote_id FROM lap_uploads WHERE lap_id = ?1 AND remote_id IS NOT NULL",
                params![lap_id],
            )
            .map_err(err)?;
        Ok(())
    }

    fn next_removal(&self) -> DbResult<Option<(String, String)>> {
        self.conn()
            .query_row("SELECT kind, remote_id FROM remote_removals LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .map_err(err)
    }

    fn removal_done(&self, kind: &str, remote_id: &str) -> DbResult<()> {
        self.conn()
            .execute("DELETE FROM remote_removals WHERE kind = ?1 AND remote_id = ?2", params![kind, remote_id])
            .map_err(err)?;
        Ok(())
    }

    /// Forgets the upload of a lap that was removed by its server id.
    pub fn remove_upload_by_remote(&self, remote_id: &str) -> DbResult<()> {
        self.conn().execute("DELETE FROM lap_uploads WHERE remote_id = ?1", params![remote_id]).map_err(err)?;
        Ok(())
    }

    /// This PC's best clean game laps per track and car, against what
    /// friends last got.
    pub fn record_changes(&self) -> DbResult<RecordChanges> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare(
                // SQLite takes the other columns from the row with the minimum.
                "SELECT l.track, l.car, l.car_class, s.veh_file, MIN(l.lap_time), l.s1, l.s2, l.s3, l.recorded_at
                 FROM laps l JOIN sessions s ON s.id = l.session_id
                 WHERE l.valid = 1 AND l.out_lap = 0 AND l.in_lap = 0 AND s.source = 'lmu'
                   AND l.lap_time BETWEEN 20 AND 1800 AND l.track <> '' AND l.car <> '' AND l.car_class <> ''
                 GROUP BY l.track, l.car",
            )
            .map_err(err)?;
        let best: Vec<FriendRecord> = stmt
            .query_map([], |r| {
                Ok(FriendRecord {
                    track: r.get(0)?,
                    car: r.get(1)?,
                    car_class: r.get(2)?,
                    veh_file: livery_key(r.get(3)?),
                    lap_time: r.get(4)?,
                    s1: r.get(5)?,
                    s2: r.get(6)?,
                    s3: r.get(7)?,
                    recorded_at: r.get(8)?,
                })
            })
            .and_then(|rows| rows.collect())
            .map_err(err)?;
        let mut stmt = conn.prepare("SELECT track, car, lap_time, recorded_at FROM friend_records_sent").map_err(err)?;
        let mut sent: HashMap<(String, String), (f64, i64)> = stmt
            .query_map([], |r| Ok(((r.get(0)?, r.get(1)?), (r.get(2)?, r.get(3)?))))
            .and_then(|rows| rows.collect())
            .map_err(err)?;

        let mut changes = RecordChanges::default();
        for record in best {
            let key = (record.track.clone(), record.car.clone());
            match sent.remove(&key) {
                Some((time, at)) if time == record.lap_time && at == record.recorded_at => continue,
                // The server keeps the faster one unless it's told otherwise.
                Some((time, _)) if time <= record.lap_time => changes.removed.push(key),
                _ => {}
            }
            changes.records.push(record);
        }
        changes.removed.extend(sent.into_keys());
        Ok(changes)
    }

    fn records_sent(&self, changes: &RecordChanges) -> DbResult<()> {
        let mut conn = self.conn();
        let tx = conn.transaction().map_err(err)?;
        for (track, car) in &changes.removed {
            tx.execute("DELETE FROM friend_records_sent WHERE track = ?1 AND car = ?2", params![track, car])
                .map_err(err)?;
        }
        for r in &changes.records {
            tx.execute(
                "INSERT OR REPLACE INTO friend_records_sent (track, car, lap_time, recorded_at) VALUES (?1, ?2, ?3, ?4)",
                params![r.track, r.car, r.lap_time, r.recorded_at],
            )
            .map_err(err)?;
        }
        tx.commit().map_err(err)
    }

    fn any_records_sent(&self) -> DbResult<bool> {
        self.conn().query_row("SELECT EXISTS (SELECT 1 FROM friend_records_sent)", [], |r| r.get(0)).map_err(err)
    }

    fn forget_sent_records(&self) -> DbResult<()> {
        self.conn().execute("DELETE FROM friend_records_sent", []).map_err(err)?;
        Ok(())
    }

    pub fn friend_names(&self) -> DbResult<HashMap<String, String>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT friend_id, name FROM friend_names").map_err(err)?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
        rows.collect::<Result<_, _>>().map_err(err)
    }

    /// Sets what this PC calls a friend; `None` goes back to their own name.
    pub fn set_friend_name(&self, friend_id: &str, name: Option<&str>) -> DbResult<()> {
        let conn = self.conn();
        match name {
            Some(name) => conn
                .execute("INSERT OR REPLACE INTO friend_names (friend_id, name) VALUES (?1, ?2)", params![friend_id, name]),
            None => conn.execute("DELETE FROM friend_names WHERE friend_id = ?1", params![friend_id]),
        }
        .map_err(err)?;
        Ok(())
    }

    /// Forgets everything shared, after the user deleted their online data.
    pub fn clear_sharing(&self) -> DbResult<()> {
        self.conn()
            .execute_batch(
                "DELETE FROM session_shares; DELETE FROM remote_removals; DELETE FROM friend_records_sent;
                 DELETE FROM friend_names;",
            )
            .map_err(err)
    }
}

async fn send_session(key: &SigningKey, s: &OutgoingSession) -> Result<Shared, RequestError> {
    let body = json!({ "friends": s.friends, "link": s.link, "session": s.summary_json(), "laps": s.laps_json() });
    online::request_some(Some(key), Method::PUT, &format!("/v1/sessions/{}", s.remote_id), Some(&body)).await
}

impl OutgoingSession {
    // The structs serialize in camelCase for the companion; the API uses snake_case.
    fn summary_json(&self) -> Value {
        let s = &self.summary;
        json!({
            "track": s.track, "session_type": s.session_type, "car": s.car, "car_class": s.car_class,
            "veh_file": s.veh_file, "started_at": s.started_at, "position": s.position,
            "class_position": s.class_position, "cars": s.cars,
        })
    }

    fn laps_json(&self) -> Vec<Value> {
        self.laps
            .iter()
            .map(|l| {
                json!({
                    "number": l.number, "lap_time": l.lap_time, "s1": l.s1, "s2": l.s2, "s3": l.s3,
                    "valid": l.valid, "out_lap": l.out_lap, "in_lap": l.in_lap,
                })
            })
            .collect()
    }
}

fn records_json(changes: &RecordChanges) -> Value {
    json!({
        "removed": changes.removed.iter().map(|(track, car)| json!({ "track": track, "car": car })).collect::<Vec<_>>(),
        "records": changes.records.iter().map(|r| json!({
            "track": r.track, "car": r.car, "car_class": r.car_class, "veh_file": r.veh_file,
            "lap_time": r.lap_time, "s1": r.s1, "s2": r.s2, "s3": r.s3, "recorded_at": r.recorded_at,
        })).collect::<Vec<_>>(),
    })
}

/// Shares a session now, or changes who sees it; neither audience stops
/// sharing it.
pub async fn share(app: &AppHandle, session_id: i64, friends: bool, link: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    online::require_enabled(&state.config_path)?;
    if !friends && !link {
        state.db.stop_session_share(session_id)?;
        // Deleted in the background, and retried if the server can't be reached.
        state.uploads.notify_one();
    } else {
        let key = online::require_key(&state.data_dir)?;
        share_now(&state.db, &key, session_id, friends, link).await?;
    }
    let _ = app.emit(EVENT, session_id);
    Ok(())
}

async fn share_now(db: &Db, key: &SigningKey, session_id: i64, friends: bool, link: bool) -> Result<(), String> {
    let session = db
        .outgoing_session(session_id, friends, link)?
        .ok_or("Only sessions from the game with laps can be shared")?;
    let shared = send_session(key, &session).await?;
    db.set_session_shared(&session, shared.link_id.as_deref(), shared.expires_at)
}

/// Brings the server in step with this PC. Called by the uploader about once
/// a minute, and when something changed.
pub async fn sync(app: &AppHandle, settings: &Settings, key: &SigningKey) {
    let state = app.state::<AppState>();
    let sync = Sync { db: &state.db, data_dir: &state.data_dir, friends: &state.friend_check, settings, key };
    let before = state.db.session_shares().unwrap_or_default();
    if let Err(e) = sync.run(online::now()).await {
        eprintln!("sharing: {e}");
    }
    if state.db.session_shares().unwrap_or_default() != before {
        let _ = app.emit(EVENT, ());
    }
}

struct Sync<'a> {
    db: &'a Db,
    data_dir: &'a Path,
    friends: &'a FriendCheck,
    settings: &'a Settings,
    key: &'a SigningKey,
}

impl Sync<'_> {
    async fn run(&self, now: i64) -> Result<(), String> {
        self.send_removals().await?;
        self.send_sessions(now).await?;
        self.send_records().await
    }

    async fn send_removals(&self) -> Result<(), String> {
        while let Some((kind, remote_id)) = self.db.next_removal()? {
            let path = if kind == "lap" { format!("/v1/laps/{remote_id}") } else { format!("/v1/sessions/{remote_id}") };
            match online::request::<Value>(Some(self.key), Method::DELETE, &path, None).await {
                // Removed, or gone already.
                Ok(_) | Err(RequestError::Status(StatusCode::NOT_FOUND, _)) => self.db.removal_done(&kind, &remote_id)?,
                // Kept for the next try, so it's never forgotten.
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(())
    }

    async fn has_friends(&self) -> Result<bool, String> {
        if let Some(any) = self.friends.get() {
            return Ok(any);
        }
        let any = !crate::friends::list(self.data_dir).await?.friends.is_empty();
        self.friends.set(any);
        Ok(any)
    }

    async fn send_sessions(&self, now: i64) -> Result<(), String> {
        if !self.settings.friends_sessions {
            self.db.drop_queued_shares()?;
        }
        while let Some(session) = self.db.next_session_share(now)? {
            // Only a link needs no friends.
            if !session.link && !self.has_friends().await? {
                return Ok(());
            }
            match send_session(self.key, &session).await {
                Ok(shared) => self.db.set_session_shared(&session, shared.link_id.as_deref(), shared.expires_at)?,
                // The session itself is refused. Anything else (offline, a wrong
                // clock, a server problem) is tried again.
                Err(RequestError::Status(
                    StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY | StatusCode::PAYLOAD_TOO_LARGE,
                    message,
                )) => self.db.set_share_rejected(session.session_id, &message)?,
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(())
    }

    async fn send_records(&self) -> Result<(), String> {
        if !self.settings.friends_records {
            if self.db.any_records_sent()? {
                online::request::<Value>(Some(self.key), Method::DELETE, "/v1/me/records", None).await?;
                self.db.forget_sent_records()?;
            }
            return Ok(());
        }
        let mut changes = self.db.record_changes()?;
        if (changes.records.is_empty() && changes.removed.is_empty()) || !self.has_friends().await? {
            return Ok(());
        }
        // Removals go first: a slower record only counts once the faster one
        // it replaces is gone.
        while !changes.removed.is_empty() || !changes.records.is_empty() {
            let removed = changes.removed.split_off(changes.removed.len().saturating_sub(MAX_SYNC));
            let records = if changes.removed.is_empty() {
                changes.records.split_off(changes.records.len().saturating_sub(MAX_SYNC))
            } else {
                Vec::new()
            };
            let batch = RecordChanges { removed, records };
            online::request::<Value>(Some(self.key), Method::PUT, "/v1/me/records", Some(&records_json(&batch))).await?;
            self.db.records_sent(&batch)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{LapTrace, NewLap, SessionRecord};
    use crate::results::{FinishStatus, RaceResults, ResultEntry};

    const START: i64 = 1_760_000_000;
    const NAME: &str = "Maximilian Example";

    fn open(name: &str) -> Db {
        let dir = std::env::temp_dir().join(format!("mulsanne-sharing-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Db::open(&dir.join("t.db")).unwrap()
    }

    fn session(id: i64, source: &str) -> SessionRecord {
        SessionRecord {
            id,
            started_at: START + id * 10_000,
            source: source.into(),
            track: "Spa".into(),
            track_length: 7004.0,
            session_type: "Race".into(),
            car: "Ferrari 499P".into(),
            vehicle_name: "Ferrari AF Corse 2026 #50:LM".into(),
            veh_file: "50_26_FERR45066807".into(),
            car_class: "Hypercar".into(),
            driver: NAME.into(),
            game_version: Some(1124),
        }
    }

    fn drive(db: &Db, session: &SessionRecord, number: i32, lap_time: f64) -> i64 {
        db.insert_lap(&NewLap {
            session: session.clone(),
            lap_number: number,
            lap_time,
            sectors: [Some(lap_time * 0.3), Some(lap_time * 0.4), Some(lap_time * 0.3)],
            valid: true,
            out_lap: false,
            in_lap: false,
            fuel_used: Some(3.0),
            ve_used: None,
            recorded_at: session.started_at + number as i64 * 130,
            trace: LapTrace { t: vec![0.0, 1.0], speed: vec![50.0, 75.0], ..Default::default() },
        })
        .unwrap()
    }

    fn results(session: &SessionRecord) -> RaceResults {
        let entry = |position, driver: &str, is_player| ResultEntry {
            position,
            class_position: position,
            driver: driver.into(),
            team: "Example Racing".into(),
            vehicle_name: "#1".into(),
            car: "Ferrari 499P".into(),
            car_class: "Hypercar".into(),
            number: "50".into(),
            veh_file: String::new(),
            is_player,
            laps: 2,
            best_lap: None,
            gap: 0.0,
            pit_stops: 0,
            status: FinishStatus::Finished,
            race_time: None,
        };
        let entries = vec![entry(1, "Somebody Else", false), entry(2, NAME, true), entry(3, "Third Person", false)];
        RaceResults { session: session.clone(), complete: true, entries }
    }

    #[test]
    fn a_session_is_shared_on_its_own_only_when_it_is_over() {
        let db = open("over");
        let (first, demo) = (session(1, "lmu"), session(2, "demo"));
        drive(&db, &first, 1, 130.0);
        drive(&db, &demo, 1, 130.0);
        assert!(db.queue_session_share(1).unwrap());
        assert!(!db.queue_session_share(1).unwrap(), "already queued");
        assert!(!db.queue_session_share(2).unwrap(), "demo data");

        let last_lap = first.started_at + 130;
        assert!(db.next_session_share(last_lap + 600).unwrap().is_none(), "would show that they're driving");
        let next = db.next_session_share(last_lap + IDLE).unwrap().unwrap();
        assert_eq!((next.session_id, next.friends, next.link, next.laps.len()), (1, true, false, 1));
        // A newer session means this one is over.
        drive(&db, &session(3, "lmu"), 1, 130.0);
        assert!(db.next_session_share(last_lap + 1).unwrap().is_some());

        db.set_session_shared(&next, None, last_lap + 90 * 86_400).unwrap();
        let later = last_lap + 2 * IDLE;
        assert!(db.next_session_share(later).unwrap().is_none(), "sent already");
        // Late results are sent too, but not after it expired.
        db.save_results(&results(&first)).unwrap();
        let update = db.next_session_share(later).unwrap().unwrap();
        assert_eq!(update.remote_id, next.remote_id);
        assert_eq!((update.summary.position, update.summary.cars), (Some(2), Some(3)));
        assert!(db.next_session_share(last_lap + 91 * 86_400).unwrap().is_none(), "expired");
    }

    #[test]
    fn a_session_the_user_stopped_sharing_stays_stopped() {
        let db = open("stopped");
        drive(&db, &session(1, "lmu"), 1, 130.0);
        let sent = db.outgoing_session(1, true, true).unwrap().unwrap();
        db.set_session_shared(&sent, Some("abc123"), START + 90 * 86_400).unwrap();
        assert_eq!(db.session_shares().unwrap()[0].url.as_deref(), Some("https://mulsanne.xyz/session#abc123"));

        db.stop_session_share(1).unwrap();
        db.stop_session_share(1).unwrap();
        assert_eq!(db.next_removal().unwrap(), Some(("session".into(), sent.remote_id.clone())));
        db.removal_done("session", &sent.remote_id).unwrap();
        assert_eq!(db.next_removal().unwrap(), None, "removed once");
        assert!(!db.queue_session_share(1).unwrap(), "not shared again on its own");
        assert_eq!(db.session_shares().unwrap()[0].status, "stopped");
        // Sharing it again by hand can't run into the removal.
        assert_ne!(db.outgoing_session(1, true, false).unwrap().unwrap().remote_id, sent.remote_id);
    }

    #[test]
    fn shared_sessions_name_nobody() {
        let db = open("names");
        let s = session(1, "lmu");
        drive(&db, &s, 1, 130.0);
        db.save_results(&results(&s)).unwrap();
        let out = db.outgoing_session(1, true, true).unwrap().unwrap();
        let sent = format!("{}{:?}", out.summary_json(), out.laps_json());
        for private in [NAME, "Somebody Else", "Third Person", "Example Racing"] {
            assert!(!sent.contains(private), "{private} in {sent}");
        }
    }

    #[test]
    fn records_follow_what_is_on_this_pc() {
        let db = open("records");
        let s = session(1, "lmu");
        let slow = drive(&db, &s, 1, 130.0);
        drive(&db, &session(2, "demo"), 1, 100.0);
        let first = db.record_changes().unwrap();
        assert_eq!(first.records.iter().map(|r| r.lap_time).collect::<Vec<_>>(), [130.0], "game laps only");
        assert!(first.removed.is_empty());
        db.records_sent(&first).unwrap();
        assert_eq!(db.record_changes().unwrap(), RecordChanges::default());

        // Faster: replaces the old one by itself.
        let fast = drive(&db, &s, 2, 128.0);
        let faster = db.record_changes().unwrap();
        assert_eq!((faster.records.len(), faster.removed.len()), (1, 0));
        db.records_sent(&faster).unwrap();

        // Deleted: the slower lap is the record again, so the faster one has to go first.
        let key = ("Spa".to_owned(), "Ferrari 499P".to_owned());
        db.delete_lap(fast).unwrap();
        let slower = db.record_changes().unwrap();
        assert_eq!((slower.records[0].lap_time, &slower.removed), (130.0, &vec![key.clone()]));
        db.records_sent(&slower).unwrap();
        assert_eq!(db.record_changes().unwrap(), RecordChanges::default());

        db.delete_lap(slow).unwrap();
        assert_eq!(db.record_changes().unwrap(), RecordChanges { removed: vec![key], records: vec![] });
    }

    #[test]
    fn deleting_a_session_can_take_its_online_copies_along() {
        let db = open("removals");
        let upload = |id: i64, remote: &str| {
            db.enqueue_uploads(&[id], false, START).unwrap();
            db.set_upload_status(id, "ranked", Some(remote), None, START).unwrap();
        };
        let drain = || {
            let mut all = Vec::new();
            while let Some((kind, id)) = db.next_removal().unwrap() {
                db.removal_done(&kind, &id).unwrap();
                all.push(format!("{kind}:{id}"));
            }
            all.sort();
            all
        };
        let s = session(1, "lmu");
        upload(drive(&db, &s, 1, 130.0), "a");
        upload(drive(&db, &s, 2, 129.0), "b");
        drive(&db, &s, 3, 128.0);
        let share = db.outgoing_session(1, true, false).unwrap().unwrap();
        db.set_session_shared(&share, None, START).unwrap();

        db.queue_session_removals(1).unwrap();
        db.delete_session(1).unwrap();
        assert_eq!(drain(), ["lap:a".to_owned(), "lap:b".into(), format!("session:{}", share.remote_id)]);
        assert!(db.session_shares().unwrap().is_empty());

        // One lap, and a lap that was never uploaded.
        let s = session(2, "lmu");
        let (one, two) = (drive(&db, &s, 1, 130.0), drive(&db, &s, 2, 129.0));
        upload(one, "c");
        db.queue_lap_removal(one).unwrap();
        db.queue_lap_removal(two).unwrap();
        assert_eq!(drain(), ["lap:c"]);
    }

    /// Two drivers against a real server. Run one with a disposable database,
    /// then `MULSANNE_API_URL=http://127.0.0.1:8080 cargo test --lib -- --ignored two_friends`.
    #[test]
    #[ignore = "needs MULSANNE_API_URL"]
    fn two_friends_end_to_end() {
        std::env::var("MULSANNE_API_URL").expect("MULSANNE_API_URL");
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(two_friends());
    }

    async fn two_friends() {
        let dir = |who: &str| {
            let dir = std::env::temp_dir().join(format!("mulsanne-e2e-{who}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        };
        let (alice, bob, new_pc) = (dir("alice"), dir("bob"), dir("new-pc"));
        assert!(online::me(&alice).await.unwrap().is_none(), "no identity until it's needed");
        online::register(&alice, Some("Alice".into())).await.unwrap();
        online::register(&bob, None).await.unwrap();
        let key = online::require_key(&alice).unwrap();

        let db = open("e2e");
        let s = session(1, "lmu");
        let fast = drive(&db, &s, 1, 130.0);
        drive(&db, &s, 2, 131.0);
        db.save_results(&results(&s)).unwrap();
        db.queue_session_share(1).unwrap();
        let check = FriendCheck::default();
        let now = online::now();
        let on = Settings { enabled: true, friends_sessions: true, friends_records: true, ..Default::default() };
        let sync = |settings| Sync { db: &db, data_dir: &alice, friends: &check, settings, key: &key };

        // No friends yet: nothing leaves the PC.
        sync(&on).run(now).await.unwrap();
        assert!(crate::friends::online_sessions(&alice).await.unwrap().is_empty());
        assert!(!db.any_records_sent().unwrap());

        let invite = crate::friends::invite(&alice).await.unwrap();
        let friend = crate::friends::accept(&bob, &invite.url).await.unwrap();
        assert_eq!(friend.name.as_deref(), Some("Alice"));
        check.forget();
        sync(&on).run(now).await.unwrap();

        let sessions = crate::friends::sessions(&bob, &friend.id).await.unwrap();
        assert_eq!((sessions.len(), sessions[0].session.best_lap, sessions[0].session.position), (1, Some(130.0), Some(2)));
        let detail = crate::friends::session(&bob, &friend.id, &sessions[0].id).await.unwrap();
        assert_eq!(detail.laps.len(), 2);
        let board = crate::friends::board(&bob, "Spa", "Hypercar").await.unwrap();
        assert_eq!(board[0].record.lap_time, 130.0);

        // Deleting the record's lap makes the slower one count.
        db.delete_lap(fast).unwrap();
        sync(&on).run(now).await.unwrap();
        assert_eq!(crate::friends::records(&bob, &friend.id).await.unwrap()[0].lap_time, 131.0);
        assert_eq!(crate::friends::session(&bob, &friend.id, &sessions[0].id).await.unwrap().laps.len(), 1);

        // Turning records off removes them, and leaves the session alone.
        let no_records = Settings { friends_records: false, ..on };
        sync(&no_records).run(now).await.unwrap();
        assert!(crate::friends::records(&bob, &friend.id).await.unwrap().is_empty());
        assert_eq!(crate::friends::sessions(&bob, &friend.id).await.unwrap().len(), 1);

        share_now(&db, &key, 1, false, true).await.unwrap();
        assert!(crate::friends::sessions(&bob, &friend.id).await.unwrap().is_empty());
        assert!(db.session_shares().unwrap()[0].url.is_some());
        db.stop_session_share(1).unwrap();
        sync(&on).run(now).await.unwrap();
        assert!(crate::friends::online_sessions(&alice).await.unwrap().is_empty());

        // The same driver on another PC.
        let code = online::recovery_code(&alice).unwrap();
        let me = online::restore(&new_pc, &code).await.unwrap();
        assert_eq!(me.display_name.as_deref(), Some("Alice"));
        assert_eq!(crate::friends::list(&new_pc).await.unwrap().friends.len(), 1);
        assert!(online::restore(&bob, &code).await.is_err(), "Bob's own identity stays");

        assert!(crate::friends::set_profile(&bob, true).await.is_err(), "needs a name");
        assert!(crate::friends::set_profile(&alice, true).await.unwrap().profile_id.is_some());
        online::delete_data(&alice).await.unwrap();
        assert!(crate::friends::list(&bob).await.unwrap().friends.is_empty());
        assert!(online::restore(&dir("late"), &code).await.is_err(), "nothing left to restore");
        online::delete_data(&bob).await.unwrap();
    }
}
