use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fs::{self, File},
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const PRAYER_DURATION: i64 = 15 * 60;

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct PrayerState {
    #[serde(default)]
    pub schema_version: u32,

    #[serde(default)]
    pub lock_until_utc: Option<i64>,

    #[serde(default)]
    pub started_at_utc: Option<i64>,

    #[serde(default)]
    pub last_fired_prayer_id: Option<String>,

    #[serde(default)]
    pub prayer_name: Option<String>,

    /// القفل الذي بدأ من زر الاختبار فقط هو الذي يمكن إنهاؤه برمجياً.
    #[serde(default)]
    pub test_mode: bool,
}

impl PrayerState {
    pub fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        if !path.exists() {
            return Ok(Self::default());
        }

        let data = fs::read(path)?;
        let state: Self = serde_json::from_slice(&data)?;
        Ok(state)
    }

    pub fn save(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let data = serde_json::to_vec_pretty(self)?;
        let temp_path = path.with_extension("json.tmp");

        let mut file = File::create(&temp_path)?;
        file.write_all(&data)?;
        file.sync_all()?;

        fs::rename(&temp_path, path)?;
        Ok(())
    }

    pub fn start_prayer(
        &mut self,
        prayer_name: Option<String>,
        test_mode: bool,
    ) -> Result<(), Box<dyn Error>> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_secs() as i64;

        self.started_at_utc = Some(now);
        self.lock_until_utc = Some(
            now.checked_add(PRAYER_DURATION)
                .ok_or("Timestamp overflow")?,
        );
        self.prayer_name = prayer_name;
        self.test_mode = test_mode;

        Ok(())
    }

    pub fn remaining_seconds(&self) -> Result<i64, Box<dyn Error>> {
        let Some(until) = self.lock_until_utc else {
            return Ok(0);
        };

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_secs() as i64;

        Ok(until.saturating_sub(now))
    }

    pub fn is_active(&self) -> Result<bool, Box<dyn Error>> {
        Ok(self.remaining_seconds()? > 0)
    }

    pub fn clear(&mut self) {
        self.lock_until_utc = None;
        self.started_at_utc = None;
        self.prayer_name = None;
        self.test_mode = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_file(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("prayer_test_{}.json", name));
        let _ = fs::remove_file(&p);
        p
    }

    #[test]
    fn test_save_and_load() {
        let path = temp_file("save_load");
        let mut state = PrayerState::default();

        state
            .start_prayer(Some("الفجر".to_string()), false)
            .unwrap();
        state.last_fired_prayer_id = Some("fajr_2026-12-17".to_string());

        state.save(&path).unwrap();
        let loaded = PrayerState::load(&path).unwrap();

        assert_eq!(state.lock_until_utc, loaded.lock_until_utc);
        assert_eq!(state.started_at_utc, loaded.started_at_utc);
        assert_eq!(state.last_fired_prayer_id, loaded.last_fired_prayer_id);
        assert_eq!(state.prayer_name, loaded.prayer_name);
        assert_eq!(state.test_mode, loaded.test_mode);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_remaining_and_expiry() {
        let mut state = PrayerState::default();

        assert_eq!(state.remaining_seconds().unwrap(), 0);
        assert!(!state.is_active().unwrap());

        state
            .start_prayer(Some("الظهر".to_string()), false)
            .unwrap();

        let rem = state.remaining_seconds().unwrap();
        assert!(rem > 0 && rem <= PRAYER_DURATION);
        assert!(state.is_active().unwrap());

        state.clear();
        assert_eq!(state.remaining_seconds().unwrap(), 0);
        assert!(!state.is_active().unwrap());
    }

    #[test]
    fn test_load_missing_file_returns_default() {
        let path = temp_file("missing");
        let state = PrayerState::load(&path).unwrap();

        assert!(state.lock_until_utc.is_none());
        assert!(state.started_at_utc.is_none());
        assert!(state.prayer_name.is_none());
        assert!(!state.test_mode);
    }
}