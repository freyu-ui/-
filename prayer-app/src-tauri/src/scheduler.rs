use crate::audio;
use crate::commands::AppState;
use crate::prayer_engine::{calculate_prayer_times, latest_due_prayer, prayer_id, PrayerTimes};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

/// فاصل الفحص. المقارنة تتم بالوقت الفعلي، لذا النوم/التأخر لا يُفوّت الصلاة.
const TICK: Duration = Duration::from_secs(5);

/// نافذة السماح: لو اكتُشفت الصلاة متأخرة (بعد نوم الجهاز مثلاً) تُفعَّل
/// طالما لم يمض عليها أكثر من 15 دقيقة (مدة القفل). بعدها تُعتبر فائتة
/// حتى لا يُقفل المستخدم عند فتح التطبيق عصراً بسبب فجر الصباح.
const CATCH_UP_GRACE_SECS: i64 = 15 * 60;

/// الأذان الصوتي لا يُشغَّل إن تأخرنا أكثر من 5 دقائق (يبقى القفل فقط).
const ADHAN_MAX_LATE_SECS: i64 = 5 * 60;

const DAY_SECS: i64 = 86_400;

fn now_utc() -> i64 {
    let real = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    // للاختبار فقط (نسخ debug): PRAYER_TIME_OFFSET_SECS=<ثوانٍ> يُقدّم ساعة المجدول.
    let offset = if cfg!(debug_assertions) {
        std::env::var("PRAYER_TIME_OFFSET_SECS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0)
    } else {
        0
    };

    real + offset
}

fn arabic_name(key: &str) -> &'static str {
    match key {
        "fajr" => "الفجر",
        "dhuhr" => "الظهر",
        "asr" => "العصر",
        "maghrib" => "المغرب",
        "isha" => "العشاء",
        _ => "صلاة",
    }
}

pub fn spawn_scheduler(app: AppHandle, adhan_path: PathBuf) {
    thread::spawn(move || loop {
        if let Err(e) = tick(&app, &adhan_path) {
            eprintln!("scheduler: {}", e);
        }

        thread::sleep(TICK);
    });
}

fn tick(app: &AppHandle, adhan_path: &Path) -> Result<(), String> {
    let state = app.state::<AppState>();

    let loc = state.location.lock().map_err(|e| e.to_string())?.clone();
    let Some(loc) = loc else {
        return Ok(());
    };

    let now = now_utc();

    // قفل حقيقي نشط: لا نبدأ صلاة جديدة.
    {
        let guard = state.prayer.lock().map_err(|e| e.to_string())?;
        if guard.is_active().unwrap_or(false) && !guard.test_mode {
            return Ok(());
        }
    }

    // أمس + اليوم: تغطي صلاة دخلت قبل منتصف الليل واكتُشفت بعده.
    let mut days: Vec<PrayerTimes> = Vec::with_capacity(2);
    let mut last_err: Option<String> = None;

    for ts in [now - DAY_SECS, now] {
        match calculate_prayer_times(loc.lat, loc.lng, ts, &loc.timezone) {
            Ok(t) => days.push(t),
            Err(e) => last_err = Some(e.to_string()),
        }
    }

    if days.is_empty() {
        return Err(format!(
            "calculate failed: {}",
            last_err.unwrap_or_default()
        ));
    }

    // now >= when بدون حد 60 ثانية.
    let Some((key, when)) = latest_due_prayer(&days, now, CATCH_UP_GRACE_SECS) else {
        return Ok(());
    };

    let fired_id = prayer_id(key, when);
    let name = arabic_name(key).to_string();

    {
        let mut guard = state.prayer.lock().map_err(|e| e.to_string())?;

        // إعادة فحص تحت نفس القفل لتفادي السباق.
        // قفل الاختبار يُستبدل بالصلاة الحقيقية؛ القفل الحقيقي لا يُمس.
        if guard.is_active().unwrap_or(false) && !guard.test_mode {
            return Ok(());
        }

        if guard.last_fired_prayer_id.as_deref() == Some(fired_id.as_str()) {
            return Ok(());
        }

        guard
            .start_prayer(Some(name.clone()), false)
            .map_err(|e| format!("start_prayer failed: {}", e))?;

        guard.last_fired_prayer_id = Some(fired_id);

        // حفظ ذري واحد: الحالة + last_fired معاً.
        if let Err(e) = guard.save(&state.state_path) {
            eprintln!("scheduler: save failed: {}", e);
        }
    }

    // القفل أولاً (الحالة محفوظة، فلن تبدأ activate_prayer_lock من جديد).
    if let Err(e) = crate::activate_prayer_lock(app, Some(name), false) {
        eprintln!("scheduler: lock activation failed: {}", e);
    }

    // الأذان في خيط مستقل حتى لا يؤخر القفل.
    if now - when <= ADHAN_MAX_LATE_SECS {
        let audio_path = adhan_path.to_path_buf();

        thread::spawn(move || {
            if let Err(e) = audio::play_adhan(&audio_path) {
                eprintln!("scheduler: audio failed: {}", e);
            }
        });
    }

    Ok(())
}
