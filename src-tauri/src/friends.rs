//! Friends, their shared sessions and records, and the public profile:
//! requests to the Mulsanne API. What this PC shares itself is in
//! [`crate::sharing`].
//!
//! Friends are known by the id of the friendship. Nicknames stay in the local
//! database and are never sent.

use std::path::Path;

use reqwest::{Method, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::online::{request, request_some, require_key, Me};

const INVITE_URL: &str = "https://mulsanne.xyz/friend";
/// 16 random bytes in unpadded base64.
const INVITE_LEN: usize = 22;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Friend {
    pub id: String,
    /// `None` when they have no display name.
    pub name: Option<String>,
    /// What this PC calls them.
    #[serde(default)]
    pub nickname: Option<String>,
    pub sessions: i64,
    pub records: i64,
    /// Live share they opened to friends.
    pub live: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Friends {
    pub friends: Vec<Friend>,
    pub open_invites: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    pub url: String,
    /// Unix seconds.
    pub expires_at: i64,
}

/// A session as others see it: no driver names, neither the player's in-game
/// name nor anyone else's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct SharedSummary {
    pub track: String,
    pub session_type: String,
    pub car: String,
    pub car_class: String,
    pub veh_file: String,
    /// Unix seconds.
    pub started_at: i64,
    pub position: Option<i32>,
    pub class_position: Option<i32>,
    /// Cars in the results.
    pub cars: Option<i32>,
    pub lap_count: i64,
    pub best_lap: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct SharedLap {
    pub number: i32,
    pub lap_time: f64,
    pub s1: Option<f64>,
    pub s2: Option<f64>,
    pub s3: Option<f64>,
    pub valid: bool,
    pub out_lap: bool,
    pub in_lap: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct FriendSession {
    pub id: String,
    pub session: SharedSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct SessionDetail {
    pub session: SharedSummary,
    pub laps: Vec<SharedLap>,
}

/// A best lap a driver shows their friends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct FriendRecord {
    pub track: String,
    pub car: String,
    pub car_class: String,
    pub veh_file: String,
    pub lap_time: f64,
    pub s1: Option<f64>,
    pub s2: Option<f64>,
    pub s3: Option<f64>,
    /// Unix seconds; others only get the day.
    pub recorded_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct FriendBoardEntry {
    pub friend: String,
    pub name: Option<String>,
    #[serde(flatten)]
    pub record: FriendRecord,
}

/// One of this driver's own laps on the server.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct OnlineLap {
    pub id: String,
    pub track: String,
    pub car: String,
    pub car_class: String,
    pub session_type: String,
    pub lap_time: f64,
    pub anonymous: bool,
    pub status: String,
    pub has_trace: bool,
    pub recorded_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnlineLaps {
    pub laps: Vec<OnlineLap>,
    pub total: i64,
}

/// One of this driver's own shared sessions on the server.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct OnlineSession {
    pub id: String,
    pub friends: bool,
    pub link_id: Option<String>,
    pub expires_at: i64,
    pub session: SharedSummary,
}

/// Ids come from the server; checked before they go into a path or URL.
pub(crate) fn id(id: &str) -> Result<&str, String> {
    if !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        Ok(id)
    } else {
        Err("Invalid id".into())
    }
}

/// The token of a pasted invite: the whole link, or only the part after `#`.
fn invite_token(pasted: &str) -> Result<&str, String> {
    let pasted = pasted.trim();
    let token = pasted.rsplit('#').next().unwrap_or("").trim_end_matches('/');
    let valid = token.len() == INVITE_LEN && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    valid.then_some(token).ok_or_else(|| "That isn't a friend invite. Paste the whole link you were sent.".into())
}

/// Pages on mulsanne.xyz the app opens in the browser. The id goes in the
/// fragment, which browsers don't send to the website.
pub fn page_url(kind: &str, page: &str) -> Result<String, String> {
    match kind {
        "live" | "session" | "driver" => Ok(format!("https://mulsanne.xyz/{kind}#{}", id(page)?)),
        _ => Err("Unknown page".into()),
    }
}

pub async fn invite(data_dir: &Path) -> Result<Invite, String> {
    #[derive(Deserialize)]
    struct Created {
        token: String,
        expires_at: i64,
    }
    let created: Created = request_some(Some(&require_key(data_dir)?), Method::POST, "/v1/invites", None).await?;
    Ok(Invite { url: format!("{INVITE_URL}#{}", created.token), expires_at: created.expires_at })
}

pub async fn cancel_invites(data_dir: &Path) -> Result<(), String> {
    request::<Value>(Some(&require_key(data_dir)?), Method::DELETE, "/v1/invites", None).await?;
    Ok(())
}

pub async fn accept(data_dir: &Path, pasted: &str) -> Result<Friend, String> {
    let body = json!({ "token": invite_token(pasted)? });
    Ok(request_some(Some(&require_key(data_dir)?), Method::POST, "/v1/friends", Some(&body)).await?)
}

pub async fn list(data_dir: &Path) -> Result<Friends, String> {
    Ok(request_some(Some(&require_key(data_dir)?), Method::GET, "/v1/friends", None).await?)
}

pub async fn remove(data_dir: &Path, friend: &str) -> Result<(), String> {
    let path = format!("/v1/friends/{}", id(friend)?);
    request::<Value>(Some(&require_key(data_dir)?), Method::DELETE, &path, None).await?;
    Ok(())
}

pub async fn sessions(data_dir: &Path, friend: &str) -> Result<Vec<FriendSession>, String> {
    let path = format!("/v1/friends/{}/sessions", id(friend)?);
    Ok(request_some(Some(&require_key(data_dir)?), Method::GET, &path, None).await?)
}

pub async fn session(data_dir: &Path, friend: &str, session: &str) -> Result<SessionDetail, String> {
    let path = format!("/v1/friends/{}/sessions/{}", id(friend)?, id(session)?);
    Ok(request_some(Some(&require_key(data_dir)?), Method::GET, &path, None).await?)
}

pub async fn records(data_dir: &Path, friend: &str) -> Result<Vec<FriendRecord>, String> {
    let path = format!("/v1/friends/{}/records", id(friend)?);
    Ok(request_some(Some(&require_key(data_dir)?), Method::GET, &path, None).await?)
}

/// Friends' best shared laps on one track and class, fastest first.
pub async fn board(data_dir: &Path, track: &str, car_class: &str) -> Result<Vec<FriendBoardEntry>, String> {
    let url = Url::parse_with_params("http://x/v1/friend-records", [("track", track), ("car_class", car_class)])
        .map_err(|e| e.to_string())?;
    let path = format!("{}?{}", url.path(), url.query().unwrap_or(""));
    Ok(request_some(Some(&require_key(data_dir)?), Method::GET, &path, None).await?)
}

pub async fn set_profile(data_dir: &Path, enabled: bool) -> Result<Me, String> {
    let method = if enabled { Method::PUT } else { Method::DELETE };
    Ok(request_some(Some(&require_key(data_dir)?), method, "/v1/me/profile", None).await?)
}

pub async fn online_laps(data_dir: &Path, offset: i64) -> Result<OnlineLaps, String> {
    let path = format!("/v1/me/laps?limit=50&offset={}", offset.max(0));
    Ok(request_some(Some(&require_key(data_dir)?), Method::GET, &path, None).await?)
}

pub async fn online_sessions(data_dir: &Path) -> Result<Vec<OnlineSession>, String> {
    Ok(request_some(Some(&require_key(data_dir)?), Method::GET, "/v1/me/sessions", None).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_pasted_invites() {
        let token = "q2-_wERtyuIOPasdFGhj12";
        for pasted in [token.to_owned(), format!("  https://mulsanne.xyz/friend#{token}\n"), format!("{INVITE_URL}#{token}/")] {
            assert_eq!(invite_token(&pasted).unwrap(), token);
        }
        for wrong in ["", "https://mulsanne.xyz/friend", "https://mulsanne.xyz/live#3f2a9c4e1b7d4f0a8e6c2d1b9a7f5e3c", "../../v1/me"] {
            assert!(invite_token(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn only_opens_known_pages_with_plain_ids() {
        assert_eq!(page_url("driver", "3f2a9c4e").unwrap(), "https://mulsanne.xyz/driver#3f2a9c4e");
        assert!(page_url("admin", "3f2a9c4e").is_err());
        assert!(page_url("live", "x/../../evil").is_err());
        assert!(page_url("live", "").is_err());
    }
}
