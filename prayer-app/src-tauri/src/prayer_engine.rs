use serde::{Deserialize, Serialize};
use std::error::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrayerTimes {
    pub fajr: i64,
    pub sunrise: i64,
    pub dhuhr: i64,
    pub asr: i64,
    pub maghrib: i64,
    pub isha: i64,
}

/// اختيار طريقة الحساب من المنطقة الزمنية المخزنة مع المدينة.
///
/// المنطقة الزمنية ثابتة لكل مدينة، لذلك هي مفتاح موثوق للدولة بدون
/// تعديل بنية City / UserLocation. أي منطقة غير معروفة تستخدم
/// رابطة العالم الإسلامي (MWL).
pub fn method_for_timezone(timezone: &str) -> rs_salah::Method {
    use rs_salah::Method;

    match timezone {
        "Asia/Riyadh" => Method::UmmAlQura,
        "Africa/Algiers" => Method::Mwl,
        "Africa/Cairo" => Method::Egypt,
        "Africa/Tunis" => Method::Tunisia,
        "Africa/Casablanca" => Method::Morocco,
        "Africa/Tripoli" => Method::Libya,
        "Africa/Khartoum" => Method::Sudan,
        "Asia/Dubai" => Method::Dubai,
        "Asia/Qatar" => Method::Qatar,
        "Asia/Kuwait" => Method::Kuwait,
        "Asia/Muscat" => Method::Oman,
        "Asia/Amman" => Method::Jordan,
        "Asia/Baghdad" => Method::Iraq,
        "Asia/Damascus" => Method::Syria,
        "Asia/Gaza" | "Asia/Hebron" | "Asia/Jerusalem" => Method::Palestine,
        "Asia/Tehran" => Method::Tehran,
        "Europe/Istanbul" | "Asia/Istanbul" => Method::Turkey,
        "Asia/Karachi" => Method::Karachi,
        "Asia/Singapore" => Method::Singapore,
        "Asia/Kuala_Lumpur" => Method::Malaysia,
        "Asia/Jakarta" | "Asia/Makassar" | "Asia/Jayapura" => Method::Indonesia,
        tz if tz.starts_with("America/") => Method::NorthAmerica,
        _ => Method::Mwl,
    }
}

pub fn calculate_prayer_times(
    lat: f64,
    lng: f64,
    date_utc: i64,
    timezone: &str,
) -> Result<PrayerTimes, Box<dyn Error>> {
    use jiff::tz::TimeZone;
    use rs_salah::{Coordinates, Params, Prayer, PrayerTimes as SalahTimes};

    let coords = Coordinates::new(lat, lng)?;

    // لا تُستخدم منطقة الجهاز أبداً؛ المنطقة هي منطقة المدينة المخزنة.
    let tz = TimeZone::get(timezone)
        .map_err(|e| format!("Invalid city timezone '{}': {}", timezone, e))?;

    let ts = jiff::Timestamp::from_second(date_utc)?;
    let date = tz.to_datetime(ts).date();

    // allow_unverified ضروري: rs-salah 0.4.4 يرفض بعض الطرق
    // (الكويت، تونس، ليبيا، ...) بخطأ UnverifiedMethod بدونه.
    let params = Params::new(method_for_timezone(timezone)).allow_unverified();
    let times = SalahTimes::compute(date, &coords, &tz, &params)?;

    let get_ts = |p: Prayer| -> Result<i64, Box<dyn Error>> {
        let z = times
            .get(p)
            .ok_or_else(|| format!("Prayer {:?} unavailable", p))?;

        Ok(z.timestamp().as_second())
    };

    Ok(PrayerTimes {
        fajr: get_ts(Prayer::Fajr)?,
        sunrise: get_ts(Prayer::Sunrise)?,
        dhuhr: get_ts(Prayer::Dhuhr)?,
        asr: get_ts(Prayer::Asr)?,
        maghrib: get_ts(Prayer::Maghrib)?,
        isha: get_ts(Prayer::Isha)?,
    })
}

/// الصلوات الخمس (بدون الشروق) بترتيبها.
pub fn five_prayers(times: &PrayerTimes) -> [(&'static str, i64); 5] {
    [
        ("fajr", times.fajr),
        ("dhuhr", times.dhuhr),
        ("asr", times.asr),
        ("maghrib", times.maghrib),
        ("isha", times.isha),
    ]
}

pub fn get_next_prayer(times: &PrayerTimes, now_utc: i64) -> Option<(String, i64)> {
    five_prayers(times)
        .into_iter()
        .find(|(_, t)| *t > now_utc)
        .map(|(name, t)| (name.to_string(), t))
}

/// أحدث صلاة دخل وقتها (when <= now) عبر عدة أيام، بشرط ألا يتجاوز
/// تأخرها `grace_secs`. لا يوجد حد 60 ثانية: الجهاز النائم أو الفحص
/// المتأخر لا يُضيّع الصلاة طالما بقيت ضمن نافذة السماح.
pub fn latest_due_prayer(
    days: &[PrayerTimes],
    now_utc: i64,
    grace_secs: i64,
) -> Option<(&'static str, i64)> {
    let mut best: Option<(&'static str, i64)> = None;

    for t in days {
        for (name, when) in five_prayers(t) {
            if when <= now_utc && best.map_or(true, |(_, b)| when > b) {
                best = Some((name, when));
            }
        }
    }

    best.filter(|(_, when)| now_utc - *when <= grace_secs)
}

/// "{prayer}_{days_since_epoch}" — يُحسب من وقت الصلاة نفسه وليس من now،
/// فيبقى المعرّف ثابتاً حتى لو تأخر الفحص أو عبر منتصف الليل.
pub fn prayer_id(prayer: &str, when_utc: i64) -> String {
    format!("{}_{}", prayer, when_utc.div_euclid(86400))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> PrayerTimes {
        PrayerTimes {
            fajr: 100,
            sunrise: 200,
            dhuhr: 300,
            asr: 400,
            maghrib: 500,
            isha: 600,
        }
    }

    #[test]
    fn test_calculate_riyadh_with_fixed_timezone() {
        let date_utc = 1797465600;
        let times = calculate_prayer_times(24.7136, 46.6753, date_utc, "Asia/Riyadh").unwrap();

        assert!(times.fajr < times.sunrise);
        assert!(times.sunrise < times.dhuhr);
        assert!(times.dhuhr < times.asr);
        assert!(times.asr < times.maghrib);
        assert!(times.maghrib < times.isha);
        assert!(times.isha - times.fajr < 86400);
    }

    #[test]
    fn test_calculate_algiers() {
        let times = calculate_prayer_times(36.7538, 3.0588, 1797465600, "Africa/Algiers").unwrap();
        assert!(times.fajr < times.dhuhr && times.dhuhr < times.isha);
    }

    #[test]
    fn test_methods() {
        use rs_salah::Method;
        assert_eq!(method_for_timezone("Asia/Riyadh"), Method::UmmAlQura);
        assert_eq!(method_for_timezone("Africa/Algiers"), Method::Mwl);
        assert_eq!(method_for_timezone("Unknown/Zone"), Method::Mwl);
    }

    #[test]
    fn test_get_next_prayer() {
        let t = sample();
        assert_eq!(get_next_prayer(&t, 50), Some(("fajr".into(), 100)));
        assert_eq!(get_next_prayer(&t, 350), Some(("asr".into(), 400)));
        assert_eq!(get_next_prayer(&t, 700), None);
    }

    #[test]
    fn test_latest_due_no_60s_limit() {
        let d = [sample()];
        // متأخر 50 ثانية عن العشاء ولا يزال ضمن السماح.
        assert_eq!(latest_due_prayer(&d, 650, 1000), Some(("isha", 600)));
        assert_eq!(latest_due_prayer(&d, 350, 1000), Some(("dhuhr", 300)));
        // قبل أول صلاة
        assert_eq!(latest_due_prayer(&d, 50, 1000), None);
        // خارج نافذة السماح
        assert_eq!(latest_due_prayer(&d, 5000, 1000), None);
    }

    #[test]
    fn test_prayer_id_stable() {
        assert_eq!(prayer_id("fajr", 86400 * 3 + 5), "fajr_3");
    }
}
