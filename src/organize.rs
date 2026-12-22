//! Works out the sub-folder a saved file goes into, below its mode folder
//! ("Champions meeting", "Team trials", ...):
//!
//! - Champions Meeting: `CM23/Round 1/Day 2`, `CM23/Finals` (from the game's own
//!   schedule in master.mdb; falls back to `championsMeetingNumber` + the usual timetable)
//! - Team Trials:       `Class 6/2026-12-22` (class from the response, else `teamTrialsClass`)
//! - Career:            `2026-12-22`
//! - Room match / Practice room: `2026-12-22/15-04-31`

use crate::config;
use crate::log;
use chrono::{DateTime, Local};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const DAY: i64 = 86_400;

/// One Champions Meeting from `champions_schedule` + `champions_round_schedule`.
#[derive(Clone, Debug, PartialEq)]
pub struct CmSchedule {
    pub id: u32,
    pub start: i64,
    pub end: i64,
    /// (round, start, end); round 0 = registration, 1 and 2 = rounds, 3 = finals
    pub rounds: Vec<(u32, i64, i64)>,
}

#[derive(Debug, PartialEq)]
pub enum CmPhase {
    Registration,
    Round { round: u32, day: u32 },
    Finals,
    Unknown,
}

pub fn date_dir(now: &DateTime<Local>) -> String {
    now.format("%Y-%m-%d").to_string()
}

pub fn time_dir(now: &DateTime<Local>) -> String {
    now.format("%H-%M-%S").to_string()
}

/// Sub-folder for a RaceInfo dump, relative to its mode folder.
pub fn race_subdir(race_type: Option<&str>, race_info: &Value, now: &DateTime<Local>) -> PathBuf {
    match race_type {
        Some("Champions") => champions_subdir(race_info, now),
        Some("Single") => PathBuf::from(date_dir(now)),
        Some("RoomMatch") | Some("Practice") => Path::new(&date_dir(now)).join(time_dir(now)),
        _ => PathBuf::new(),
    }
}

/// Sub-folder for a Team Trials result, relative to "Team trials".
pub fn team_trials_subdir(response: &Value, now: &DateTime<Local>) -> PathBuf {
    let class = match detect_team_class(response) {
        Some(c) => {
            if config::team_trials_class() != Some(c) {
                log!("[Organize] Detected Team Trials class {}; remembering it in the config.", c);
                config::persist_u32("teamTrialsClass", c);
            }
            Some(c)
        }
        None => {
            let c = config::team_trials_class();
            log!("[Organize] Team Trials class not in the response; using config value {:?}.", c);
            c
        }
    };
    let class_dir = class.map(|c| format!("Class {}", c)).unwrap_or_else(|| "Unknown class".into());
    Path::new(&class_dir).join(date_dir(now))
}

fn champions_subdir(race_info: &Value, now: &DateTime<Local>) -> PathBuf {
    let race_start = race_info
        .get("raceMaster")
        .and_then(|m| m.get("startDate"))
        .and_then(|v| v.as_i64());
    let ts = now.timestamp();

    let schedules = cm_schedules();
    let (number, phase) = match pick_cm(&schedules, ts, race_start) {
        Some(cm) => {
            if config::champions_meeting_number() != Some(cm.id) {
                log!("[Organize] master.mdb says this is CM{}; remembering it in the config.", cm.id);
                config::persist_u32("championsMeetingNumber", cm.id);
            }
            (Some(cm.id), cm_phase(cm, ts))
        }
        None => {
            // No master.mdb (or CM not in it): config number + the usual timetable
            let number = config::champions_meeting_number();
            let phase = race_start.map(|s| fallback_phase(s, ts)).unwrap_or(CmPhase::Unknown);
            log!(
                "[Organize] CM not found in master.mdb; using config number {:?} and the usual timetable ({:?}).",
                number,
                phase
            );
            (number, phase)
        }
    };

    let mut dir = PathBuf::from(number.map(|n| format!("CM{}", n)).unwrap_or_else(|| "CM unknown".into()));
    match phase {
        CmPhase::Registration => dir.push("Registration"),
        CmPhase::Round { round, day } => {
            dir.push(format!("Round {}", round));
            dir.push(format!("Day {}", day));
        }
        CmPhase::Finals => dir.push("Finals"),
        CmPhase::Unknown => dir.push(date_dir(now)),
    }
    dir
}

/// The CM running at `ts`; otherwise the one whose start matches the race's start date.
pub fn pick_cm(schedules: &[CmSchedule], ts: i64, race_start: Option<i64>) -> Option<&CmSchedule> {
    schedules
        .iter()
        .find(|c| c.start <= ts && ts <= c.end)
        .or_else(|| race_start.and_then(|s| schedules.iter().find(|c| c.start == s)))
}

pub fn cm_phase(cm: &CmSchedule, ts: i64) -> CmPhase {
    let Some(&(round, start, _)) = cm.rounds.iter().find(|&&(_, s, e)| s <= ts && ts <= e) else {
        return CmPhase::Unknown;
    };
    match round {
        0 => CmPhase::Registration,
        1 | 2 => CmPhase::Round { round, day: ((ts - start) / DAY + 1).clamp(1, 2) as u32 },
        _ => CmPhase::Finals,
    }
}

/// Usual timetable relative to the CM start: 4 days registration, 2 days per round, then finals.
pub fn fallback_phase(cm_start: i64, ts: i64) -> CmPhase {
    let elapsed = ts - cm_start;
    match elapsed {
        e if e < 0 => CmPhase::Unknown,
        e if e < 4 * DAY => CmPhase::Registration,
        e if e < 6 * DAY => CmPhase::Round { round: 1, day: ((e - 4 * DAY) / DAY + 1) as u32 },
        e if e < 8 * DAY => CmPhase::Round { round: 2, day: ((e - 6 * DAY) / DAY + 1) as u32 },
        e if e < 10 * DAY => CmPhase::Finals,
        _ => CmPhase::Unknown,
    }
}

/// The player's own class: `team_stadium_user.team_class`, else a single class shared by the
/// whole response. Opponent lists with mixed classes are ignored.
pub fn detect_team_class(value: &Value) -> Option<u32> {
    fn class_of(obj: &serde_json::Map<String, Value>) -> Option<u32> {
        ["team_class", "teamClass"]
            .iter()
            .find_map(|k| obj.get(*k).and_then(|v| v.as_u64()))
            .filter(|&c| c > 0)
            .map(|c| c as u32)
    }
    fn find_user(value: &Value) -> Option<u32> {
        match value {
            Value::Object(map) => map
                .iter()
                .find_map(|(k, v)| match v {
                    Value::Object(o) if k.to_ascii_lowercase().contains("team_stadium_user")
                        || k.to_ascii_lowercase().contains("teamstadiumuser") => class_of(o),
                    _ => None,
                })
                .or_else(|| map.values().find_map(find_user)),
            Value::Array(items) => items.iter().find_map(find_user),
            _ => None,
        }
    }
    fn collect(value: &Value, out: &mut Vec<u32>) {
        match value {
            Value::Object(map) => {
                out.extend(class_of(map));
                map.values().for_each(|v| collect(v, out));
            }
            Value::Array(items) => items.iter().for_each(|v| collect(v, out)),
            _ => {}
        }
    }
    find_user(value).or_else(|| {
        let mut all = Vec::new();
        collect(value, &mut all);
        all.dedup();
        match all.as_slice() {
            [c] => Some(*c),
            [first, rest @ ..] if rest.iter().all(|c| c == first) => Some(*first),
            _ => None,
        }
    })
}

// ---------------------------------------------------------------- master.mdb

static SCHEDULE_CACHE: Mutex<Option<Vec<CmSchedule>>> = Mutex::new(None);

/// Schedules from master.mdb, cached; re-read when the cache has no CM for "now"
/// (e.g. the game downloaded a new CM's data after launch).
fn cm_schedules() -> Vec<CmSchedule> {
    let now = Local::now().timestamp();
    let mut cache = SCHEDULE_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let fresh = cache
        .as_ref()
        .map(|s| s.iter().any(|c| c.start <= now && now <= c.end))
        .unwrap_or(false);
    if !fresh {
        match find_master_mdb().map(|p| (load_cm_schedules(&p), p)) {
            Some((Ok(s), p)) => {
                log!("[Organize] Loaded {} CM schedules from {}", s.len(), p.display());
                *cache = Some(s);
            }
            Some((Err(e), p)) => {
                log!("[Organize] Could not read {}: {}", p.display(), e);
            }
            None => {
                log!("[Organize] master.mdb not found; set masterMdbPath in the config.");
            }
        }
    }
    cache.clone().unwrap_or_default()
}

pub fn load_cm_schedules(path: &Path) -> Result<Vec<CmSchedule>, String> {
    use rusqlite::{Connection, OpenFlags};
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .map_err(|e| e.to_string())?;
    let mut cms: Vec<CmSchedule> = conn
        .prepare("SELECT id, start_date, end_date FROM champions_schedule ORDER BY id")
        .and_then(|mut st| {
            st.query_map([], |r| {
                Ok(CmSchedule { id: r.get(0)?, start: r.get(1)?, end: r.get(2)?, rounds: Vec::new() })
            })?
            .collect::<Result<Vec<_>, _>>()
        })
        .map_err(|e| e.to_string())?;
    let mut st = conn
        .prepare("SELECT champions_id, round, start_date, end_date FROM champions_round_schedule ORDER BY champions_id, round, round_detail")
        .map_err(|e| e.to_string())?;
    let rows = st
        .query_map([], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, u32>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (cm_id, round, start, end) = row.map_err(|e| e.to_string())?;
        if let Some(cm) = cms.iter_mut().find(|c| c.id == cm_id) {
            cm.rounds.push((round, start, end));
        }
    }
    Ok(cms)
}

fn find_master_mdb() -> Option<PathBuf> {
    if let Some(p) = config::master_mdb_path().filter(|p| p.is_file()) {
        return Some(p);
    }
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let mut cands = vec![];
    if let Ok(entries) = std::fs::read_dir(&exe_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.ends_with("_Data") {
                cands.push(e.path().join("Persistent").join("master").join("master.mdb"));
            }
        }
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        let low = Path::new(&home).join("AppData").join("LocalLow").join("Cygames");
        if let Ok(entries) = std::fs::read_dir(low) {
            for e in entries.flatten() {
                cands.push(e.path().join("master").join("master.mdb"));
            }
        }
    }
    cands.into_iter().find(|p| p.is_file())
}

#[cfg(test)]
pub fn local_from_ts(ts: i64) -> DateTime<Local> {
    use chrono::TimeZone;
    Local.timestamp_opt(ts, 0).single().unwrap_or_else(Local::now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // CM23 as stored in master.mdb
    fn cm23() -> CmSchedule {
        CmSchedule {
            id: 23,
            start: 1797285600,
            end: 1798149599,
            rounds: vec![
                (0, 1797285600, 1797631199),
                (1, 1797631200, 1797803999),
                (2, 1797804000, 1797976799),
                (3, 1797976800, 1798019999),
                (3, 1798020000, 1798063199),
                (3, 1798063200, 1798149599),
            ],
        }
    }

    #[test]
    fn champions_rounds_and_days_follow_the_schedule() {
        let cm = cm23();
        // save times of the real CM23 replays (UTC-3): 19 Dec 00:26, 20 Dec 17:21, 21 Dec 18:07, 22 Dec 15:04
        assert_eq!(cm_phase(&cm, 1797650760), CmPhase::Round { round: 1, day: 1 });
        assert_eq!(cm_phase(&cm, 1797798060), CmPhase::Round { round: 1, day: 2 });
        assert_eq!(cm_phase(&cm, 1797887220), CmPhase::Round { round: 2, day: 1 });
        assert_eq!(cm_phase(&cm, 1797962640), CmPhase::Round { round: 2, day: 2 });
        assert_eq!(cm_phase(&cm, 1798030000), CmPhase::Finals);
        assert_eq!(cm_phase(&cm, 1797300000), CmPhase::Registration);
        assert_eq!(cm_phase(&cm, 1798149600), CmPhase::Unknown);
    }

    #[test]
    fn fallback_timetable_matches_cm23() {
        let cm = cm23();
        for ts in [1797650760, 1797798060, 1797887220, 1797962640, 1798030000, 1797300000] {
            assert_eq!(fallback_phase(cm.start, ts), cm_phase(&cm, ts), "ts={}", ts);
        }
    }

    #[test]
    fn picks_running_cm_then_race_start() {
        let older = CmSchedule { id: 22, start: 1794952800, end: 1795816799, rounds: vec![] };
        let list = vec![older, cm23()];
        assert_eq!(pick_cm(&list, 1797650760, None).map(|c| c.id), Some(23));
        // replay watched after the event: fall back to raceMaster.startDate
        assert_eq!(pick_cm(&list, 1799000000, Some(1794952800)).map(|c| c.id), Some(22));
        assert_eq!(pick_cm(&list, 1799000000, None), None);
    }

    #[test]
    fn detects_own_team_class() {
        let r = json!({"data": {"team_stadium_user": {"team_class": 6, "best_team_class": 6},
                                 "opponent_info_array": [{"team_class": 5}]}});
        assert_eq!(detect_team_class(&r), Some(6));
        assert_eq!(detect_team_class(&json!({"a": {"team_class": 4}, "b": [{"teamClass": 4}]})), Some(4));
        assert_eq!(detect_team_class(&json!({"a": {"team_class": 4}, "b": [{"team_class": 5}]})), None);
        assert_eq!(detect_team_class(&json!({"race_result": []})), None);
    }

    #[test]
    fn day_and_time_folders() {
        let now = local_from_ts(1797962640);
        let sub = race_subdir(Some("RoomMatch"), &json!({}), &now);
        assert_eq!(sub, Path::new(&now.format("%Y-%m-%d").to_string()).join(now.format("%H-%M-%S").to_string()));
        assert_eq!(race_subdir(Some("Single"), &json!({}), &now), PathBuf::from(now.format("%Y-%m-%d").to_string()));
        assert_eq!(race_subdir(Some("Other"), &json!({}), &now), PathBuf::new());
    }

    #[test]
    fn reads_real_master_mdb_when_present() {
        let p = Path::new(&std::env::var("HOME").unwrap_or_default())
            .join(".local/share/Steam/steamapps/common/UmamusumePrettyDerby/UmamusumePrettyDerby_Data/Persistent/master/master.mdb");
        if !p.is_file() {
            return;
        }
        let list = load_cm_schedules(&p).expect("read master.mdb");
        let cm = list.iter().find(|c| c.id == 23).expect("CM23 present");
        assert_eq!(cm, &cm23());
    }
}
