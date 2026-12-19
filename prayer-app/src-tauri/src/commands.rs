use crate::location::{self, UserLocation};
use crate::prayer_state::PrayerState;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};

pub struct AppState {
    pub prayer: Mutex<PrayerState>,
    pub state_path: PathBuf,
    pub location: Mutex<Option<UserLocation>>,
    pub location_path: PathBuf,
}

fn app_data_file(app: &AppHandle, file: &str) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;

    std::fs::create_dir_all(&dir)
        .map_err(|e| e.to_string())?;

    Ok(dir.join(file))
}

pub fn state_path(app: &AppHandle) -> Result<PathBuf, String> {
    app_data_file(app, "prayer_state.json")
}

pub fn location_path(app: &AppHandle) -> Result<PathBuf, String> {
    app_data_file(app, "location.json")
}

#[tauri::command]
pub fn get_remaining(state: State<AppState>) -> Result<i64, String> {
    let guard = state
        .prayer
        .lock()
        .map_err(|e| e.to_string())?;

    guard
        .remaining_seconds()
        .map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
pub struct ActivePrayer {
    pub name: String,
    pub remaining: i64,
    pub test_mode: bool,
}

#[tauri::command]
pub fn get_active_prayer(
    state: State<AppState>,
) -> Result<Option<ActivePrayer>, String> {
    let guard = state
        .prayer
        .lock()
        .map_err(|e| e.to_string())?;

    let remaining = guard
        .remaining_seconds()
        .map_err(|e| e.to_string())?;

    if remaining <= 0 {
        return Ok(None);
    }

    Ok(Some(ActivePrayer {
        name: guard
            .prayer_name
            .clone()
            .unwrap_or_else(|| "صلاة".to_string()),
        remaining,
        test_mode: guard.test_mode,
    }))
}

#[tauri::command]
pub fn start_prayer(
    app: AppHandle,
    state: State<AppState>,
) -> Result<i64, String> {
    {
        let guard = state
            .prayer
            .lock()
            .map_err(|e| e.to_string())?;

        // لا يسمح زر الاختبار بإطالة أو إعادة ضبط قفل حقيقي قائم.
        if guard.is_active().unwrap_or(false) && !guard.test_mode {
            return guard
                .remaining_seconds()
                .map_err(|e| e.to_string());
        }
    }

    crate::activate_prayer_lock(
        &app,
        Some("صلاة اختبارية".to_string()),
        true,
    )
}

#[tauri::command]
pub fn clear_prayer(
    app: AppHandle,
    state: State<AppState>,
) -> Result<(), String> {
    {
        let guard = state
            .prayer
            .lock()
            .map_err(|e| e.to_string())?;

        // حماية إجبارية: القفل الحقيقي لا يمكن إنهاؤه من الواجهة أو الأمر.
        if guard.is_active().unwrap_or(false) && !guard.test_mode {
            return Err("prayer_lock_is_protected".into());
        }
    }

    {
        let mut guard = state
            .prayer
            .lock()
            .map_err(|e| e.to_string())?;

        guard.clear();

        let path = state_path(&app)?;
        guard
            .save(&path)
            .map_err(|e| e.to_string())?;
    }

    let _ = crate::release_lock_windows(&app);

    Ok(())
}

pub fn load_initial_state(app: &AppHandle) -> PrayerState {
    let path = match state_path(app) {
        Ok(p) => p,
        Err(_) => return PrayerState::default(),
    };

    PrayerState::load(&path).unwrap_or_default()
}

#[tauri::command]
pub fn get_next_prayer_info(
    lat: f64,
    lng: f64,
    timezone: String,
) -> Result<Option<(String, i64)>, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .map_err(|e| e.to_string())?;

    let times = crate::prayer_engine::calculate_prayer_times(
        lat,
        lng,
        now,
        &timezone,
    )
    .map_err(|e| e.to_string())?;

    Ok(crate::prayer_engine::get_next_prayer(
        &times,
        now,
    ))
}

#[derive(serde::Serialize)]
pub struct PrayerTimesResponse {
    pub fajr: i64,
    pub sunrise: i64,
    pub dhuhr: i64,
    pub asr: i64,
    pub maghrib: i64,
    pub isha: i64,
}

#[tauri::command]
pub fn get_prayer_times(
    lat: f64,
    lng: f64,
    timezone: String,
) -> Result<PrayerTimesResponse, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .map_err(|e| e.to_string())?;

    let times = crate::prayer_engine::calculate_prayer_times(
        lat,
        lng,
        now,
        &timezone,
    )
    .map_err(|e| e.to_string())?;

    Ok(PrayerTimesResponse {
        fajr: times.fajr,
        sunrise: times.sunrise,
        dhuhr: times.dhuhr,
        asr: times.asr,
        maghrib: times.maghrib,
        isha: times.isha,
    })
}

#[derive(serde::Serialize)]
pub struct CityInfo {
    pub name: String,
    pub lat: f64,
    pub lng: f64,
    pub timezone: String,
}

#[tauri::command]
pub fn get_cities_list() -> Vec<CityInfo> {
    location::get_cities()
        .into_iter()
        .map(|c| CityInfo {
            name: c.name,
            lat: c.lat,
            lng: c.lng,
            timezone: c.timezone,
        })
        .collect()
}

#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn detect_location(
    state: State<'_, AppState>,
) -> Result<UserLocation, String> {
    let loc = location::detect_location_smart().await?;

    let path = state.location_path.clone();
    let _ = location::save_user_location(&path, &loc);

    if let Ok(mut guard) = state.location.lock() {
        *guard = Some(loc.clone());
    }

    Ok(loc)
}

/// في Windows وmacOS تستخدم الواجهة واجهة الموقع الخاصة بالنظام/المتصفح،
/// ثم تستدعي set_detected_location لحفظ النتيجة.
#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub async fn detect_location(
    _state: State<'_, AppState>,
) -> Result<UserLocation, String> {
    Err("use_web_geolocation".into())
}

/// حفظ الإحداثيات التي حصلت عليها الواجهة من مستشعر النظام الفيزيائي
/// في Windows وmacOS.
#[tauri::command]
pub fn set_detected_location(
    state: State<AppState>,
    lat: f64,
    lng: f64,
) -> Result<UserLocation, String> {
    if !lat.is_finite() || !lng.is_finite() {
        return Err("invalid_coordinates".into());
    }

    let city = location::nearest_city(lat, lng)
        .ok_or_else(|| "no_city_database".to_string())?;

    let loc = UserLocation {
        lat,
        lng,
        city: city.name,
        timezone: city.timezone,
        source: "gps".into(),
        confidence: "high".into(),
        gps_granted: true,
    };

    let path = state.location_path.clone();
    location::save_user_location(&path, &loc)
        .map_err(|e| e.to_string())?;

    if let Ok(mut guard) = state.location.lock() {
        *guard = Some(loc.clone());
    }

    Ok(loc)
}

#[tauri::command]
pub fn get_current_location(
    state: State<AppState>,
) -> Option<UserLocation> {
    state
        .location
        .lock()
        .ok()
        .and_then(|g| g.clone())
}

#[tauri::command]
pub fn set_manual_city(
    state: State<AppState>,
    name: String,
) -> Result<UserLocation, String> {
    let city = location::get_city_by_name(&name)
        .ok_or_else(|| format!("city not found: {}", name))?;

    let loc = UserLocation {
        lat: city.lat,
        lng: city.lng,
        city: city.name,
        timezone: city.timezone,
        source: "manual".into(),
        confidence: "high".into(),
        gps_granted: false,
    };

    let path = state.location_path.clone();
    location::save_user_location(&path, &loc)
        .map_err(|e| e.to_string())?;

    if let Ok(mut guard) = state.location.lock() {
        *guard = Some(loc.clone());
    }

    Ok(loc)
}