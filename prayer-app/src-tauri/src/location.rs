use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::time::Duration;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue};
use zbus::{Connection, Proxy};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct City {
    pub name: String,
    pub lat: f64,
    pub lng: f64,
    pub timezone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserLocation {
    pub lat: f64,
    pub lng: f64,
    pub city: String,
    pub timezone: String,
    pub source: String,
    pub confidence: String,
    pub gps_granted: bool,
}

macro_rules! city {
    ($name:expr, $lat:expr, $lng:expr, $timezone:expr) => {
        City {
            name: $name.into(),
            lat: $lat,
            lng: $lng,
            timezone: $timezone.into(),
        }
    };
}

pub fn get_cities() -> Vec<City> {
    vec![
        // الجزائر
        city!("الجزائر العاصمة", 36.7538, 3.0588, "Africa/Algiers"),
        city!("وهران", 35.6987, -0.6349, "Africa/Algiers"),
        city!("قسنطينة", 36.3650, 6.6147, "Africa/Algiers"),
        city!("عنابة", 36.9009, 7.7668, "Africa/Algiers"),
        city!("سطيف", 36.1911, 5.4137, "Africa/Algiers"),
        city!("باتنة", 35.5551, 6.1741, "Africa/Algiers"),
        city!("البليدة", 36.4701, 2.8277, "Africa/Algiers"),
        city!("تلمسان", 34.8828, -1.3167, "Africa/Algiers"),
        city!("بجاية", 36.7509, 5.0567, "Africa/Algiers"),
        city!("تيزي وزو", 36.7169, 4.0497, "Africa/Algiers"),
        city!("ورقلة", 31.9539, 5.3345, "Africa/Algiers"),
        city!("بسكرة", 34.8481, 5.7280, "Africa/Algiers"),
        city!("جيجل", 36.8206, 5.7667, "Africa/Algiers"),
        city!("غرداية", 32.4890, 3.6739, "Africa/Algiers"),
        city!("الأغواط", 33.8000, 2.8650, "Africa/Algiers"),
        city!("سكيكدة", 36.8882, 6.9070, "Africa/Algiers"),
        city!("مستغانم", 35.9312, 0.0892, "Africa/Algiers"),
        city!("الشلف", 36.1647, 1.3317, "Africa/Algiers"),
        city!("تيبازة", 36.5892, 2.4470, "Africa/Algiers"),
        city!("عين تموشنت", 35.2985, -1.1402, "Africa/Algiers"),
        city!("برج بوعريريج", 36.0732, 4.7638, "Africa/Algiers"),
        city!("ميلة", 36.4503, 6.2644, "Africa/Algiers"),
        city!("أم البواقي", 35.8733, 7.1133, "Africa/Algiers"),
        city!("خنشلة", 35.4358, 7.1433, "Africa/Algiers"),
        city!("تبسة", 35.1040, 8.1220, "Africa/Algiers"),
        city!("الوادي", 33.3683, 6.8674, "Africa/Algiers"),
        city!("أدرار", 27.8742, -0.2939, "Africa/Algiers"),
        city!("بشار", 31.6167, -2.2167, "Africa/Algiers"),
        city!("تمنراست", 22.7850, 5.5228, "Africa/Algiers"),
        city!("جانت", 24.5542, 9.4840, "Africa/Algiers"),
        city!("تندوف", 27.6711, -8.1474, "Africa/Algiers"),

        // المغرب العربي
        city!("الرباط", 34.0209, -6.8416, "Africa/Casablanca"),
        city!("الدار البيضاء", 33.5731, -7.5898, "Africa/Casablanca"),
        city!("مراكش", 31.6295, -7.9811, "Africa/Casablanca"),
        city!("فاس", 34.0181, -5.0078, "Africa/Casablanca"),
        city!("طنجة", 35.7595, -5.8340, "Africa/Casablanca"),
        city!("تونس", 36.8065, 10.1815, "Africa/Tunis"),
        city!("سوسة", 35.8256, 10.6370, "Africa/Tunis"),
        city!("طرابلس", 32.8872, 13.1913, "Africa/Tripoli"),
        city!("بنغازي", 32.1167, 20.0667, "Africa/Tripoli"),
        city!("نواكشوط", 18.0735, -15.9582, "Africa/Nouakchott"),
        city!("الجزائر", 36.7538, 3.0588, "Africa/Algiers"),

        // مصر والسودان
        city!("القاهرة", 30.0444, 31.2357, "Africa/Cairo"),
        city!("الإسكندرية", 31.2001, 29.9187, "Africa/Cairo"),
        city!("الجيزة", 30.0131, 31.2089, "Africa/Cairo"),
        city!("الخرطوم", 15.5007, 32.5599, "Africa/Khartoum"),
        city!("بورتسودان", 19.6158, 37.2164, "Africa/Khartoum"),

        // الخليج
        city!("الرياض", 24.7136, 46.6753, "Asia/Riyadh"),
        city!("جدة", 21.4858, 39.1925, "Asia/Riyadh"),
        city!("مكة المكرمة", 21.3891, 39.8579, "Asia/Riyadh"),
        city!("المدينة المنورة", 24.5247, 39.5692, "Asia/Riyadh"),
        city!("الدمام", 26.4207, 50.0888, "Asia/Riyadh"),
        city!("أبها", 18.2465, 42.5077, "Asia/Riyadh"),
        city!("تبوك", 28.3838, 36.5550, "Asia/Riyadh"),
        city!("حائل", 27.5114, 41.7208, "Asia/Riyadh"),
        city!("الكويت", 29.3759, 47.9774, "Asia/Kuwait"),
        city!("الدوحة", 25.2854, 51.5310, "Asia/Qatar"),
        city!("دبي", 25.2048, 55.2708, "Asia/Dubai"),
        city!("أبوظبي", 24.4539, 54.3773, "Asia/Dubai"),
        city!("الشارقة", 25.3463, 55.4209, "Asia/Dubai"),
        city!("مسقط", 23.5880, 58.3829, "Asia/Muscat"),
        city!("صلالة", 17.0194, 54.1108, "Asia/Muscat"),
        city!("المنامة", 26.2285, 50.5860, "Asia/Bahrain"),

        // العراق
        city!("بغداد", 33.3152, 44.3661, "Asia/Baghdad"),
        city!("البصرة", 30.5085, 47.7835, "Asia/Baghdad"),
        city!("الموصل", 36.3350, 43.1189, "Asia/Baghdad"),
        city!("أربيل", 36.1911, 44.0092, "Asia/Baghdad"),

        // بلاد الشام وفلسطين
        city!("عمّان", 31.9539, 35.9106, "Asia/Amman"),
        city!("إربد", 32.5568, 35.8469, "Asia/Amman"),
        city!("الزرقاء", 32.0728, 36.0880, "Asia/Amman"),
        city!("دمشق", 33.5138, 36.2765, "Asia/Damascus"),
        city!("حلب", 36.2025, 37.1343, "Asia/Damascus"),
        city!("حماة", 35.1318, 36.7578, "Asia/Damascus"),
        city!("بيروت", 33.8938, 35.5018, "Asia/Beirut"),
        city!("القدس", 31.7683, 35.2137, "Asia/Jerusalem"),
        city!("غزة", 31.5017, 34.4668, "Asia/Jerusalem"),
        city!("رام الله", 31.9038, 35.2034, "Asia/Jerusalem"),

        // اليمن
        city!("صنعاء", 15.3694, 44.1910, "Asia/Aden"),
        city!("عدن", 12.7855, 45.0187, "Asia/Aden"),
        city!("تعز", 13.5795, 44.0209, "Asia/Aden"),

        // القرن الأفريقي
        city!("جيبوتي", 11.5721, 43.1456, "Africa/Djibouti"),
        city!("مقديشو", 2.0469, 45.3182, "Africa/Mogadishu"),

        // تركيا وآسيا
        city!("إسطنبول", 41.0082, 28.9784, "Europe/Istanbul"),
        city!("أنقرة", 39.9334, 32.8597, "Europe/Istanbul"),
        city!("كوالالمبور", 3.1390, 101.6869, "Asia/Kuala_Lumpur"),
        city!("جاكرتا", -6.2088, 106.8456, "Asia/Jakarta"),
        city!("إسلام آباد", 33.6844, 73.0479, "Asia/Karachi"),
        city!("كراتشي", 24.8607, 67.0011, "Asia/Karachi"),
        city!("لاهور", 31.5204, 74.3587, "Asia/Karachi"),
        city!("دكا", 23.8103, 90.4125, "Asia/Dhaka"),
        city!("سنغافورة", 1.3521, 103.8198, "Asia/Singapore"),
        city!("هونغ كونغ", 22.3193, 114.1694, "Asia/Hong_Kong"),
        city!("بكين", 39.9042, 116.4074, "Asia/Shanghai"),
        city!("شنغهاي", 31.2304, 121.4737, "Asia/Shanghai"),
        city!("طوكيو", 35.6762, 139.6503, "Asia/Tokyo"),
        city!("سيول", 37.5665, 126.9780, "Asia/Seoul"),

        // أوروبا
        city!("لندن", 51.5074, -0.1278, "Europe/London"),
        city!("مانشستر", 53.4808, -2.2426, "Europe/London"),
        city!("باريس", 48.8566, 2.3522, "Europe/Paris"),
        city!("مدريد", 40.4168, -3.7038, "Europe/Madrid"),
        city!("برشلونة", 41.3874, 2.1686, "Europe/Madrid"),
        city!("روما", 41.9028, 12.4964, "Europe/Rome"),
        city!("ميلانو", 45.4642, 9.1900, "Europe/Rome"),
        city!("برلين", 52.5200, 13.4050, "Europe/Berlin"),
        city!("أمستردام", 52.3676, 4.9041, "Europe/Amsterdam"),
        city!("موسكو", 55.7558, 37.6173, "Europe/Moscow"),

        // الأمريكتان
        city!("ساو باولو", -23.5505, -46.6333, "America/Sao_Paulo"),
        city!("بوينس آيرس", -34.6037, -58.3816, "America/Argentina/Buenos_Aires"),
        city!("مكسيكو سيتي", 19.4326, -99.1332, "America/Mexico_City"),
        city!("نيويورك", 40.7128, -74.0060, "America/New_York"),
        city!("شيكاغو", 41.8781, -87.6298, "America/Chicago"),
        city!("لوس أنجلوس", 34.0522, -118.2437, "America/Los_Angeles"),
        city!("تورونتو", 43.6532, -79.3832, "America/Toronto"),
        city!("فانكوفر", 49.2827, -123.1207, "America/Vancouver"),

        // أوقيانوسيا
        city!("سيدني", -33.8688, 151.2093, "Australia/Sydney"),
        city!("ملبورن", -37.8136, 144.9631, "Australia/Melbourne"),
        city!("أوكلاند", -36.8509, 174.7645, "Pacific/Auckland"),
    ]
}

pub fn get_city_by_name(name: &str) -> Option<City> {
    get_cities()
        .into_iter()
        .find(|c| c.name == name)
}

pub fn save_user_location(path: &Path, loc: &UserLocation) -> Result<(), Box<dyn Error>> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let data = serde_json::to_vec_pretty(loc)?;
    fs::write(path, data)?;

    Ok(())
}

pub fn load_user_location(path: &Path) -> Option<UserLocation> {
    if !path.exists() {
        return None;
    }

    let data = fs::read(path).ok()?;
    serde_json::from_slice(&data).ok()
}

pub fn nearest_city(lat: f64, lng: f64) -> Option<City> {
    get_cities()
        .into_iter()
        .min_by(|a, b| {
            let da = (a.lat - lat).powi(2) + (a.lng - lng).powi(2);
            let db = (b.lat - lat).powi(2) + (b.lng - lng).powi(2);

            da.partial_cmp(&db)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

enum GpsError {
    Denied,
    Unavailable(String),
    Other(String),
}

/// تحديد الموقع عبر مستشعرات النظام الفيزيائية فقط في Linux.
/// لا يتم استخدام عنوان IP أو منطقة الجهاز الزمنية نهائياً.
async fn gps_via_portal() -> Result<(f64, f64), GpsError> {
    let conn = Connection::session()
        .await
        .map_err(|e| GpsError::Unavailable(e.to_string()))?;

    let proxy = Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Location",
    )
    .await
    .map_err(|e| GpsError::Unavailable(e.to_string()))?;

    let unique = conn
        .unique_name()
        .map(|n| n.to_string())
        .unwrap_or_default();

    let sender = unique
        .trim_start_matches(':')
        .replace('.', "_");

    let pid = std::process::id();
    let handle_token = format!("prayerapp_handle_{}", pid);
    let session_token = format!("prayerapp_session_{}", pid);

    let request_path = format!(
        "/org/freedesktop/portal/desktop/request/{}/{}",
        sender,
        handle_token
    );

    let session_path = format!(
        "/org/freedesktop/portal/desktop/session/{}/{}",
        sender,
        session_token
    );

    let req_proxy = Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        request_path.as_str(),
        "org.freedesktop.portal.Request",
    )
    .await
    .map_err(|e| GpsError::Other(e.to_string()))?;

    let mut resp_stream = Box::pin(
        req_proxy
            .receive_signal("Response")
            .await
            .map_err(|e| GpsError::Other(e.to_string()))?,
    );

    let mut options: HashMap<String, zbus::zvariant::Value<'_>> = HashMap::new();
    options.insert(
        "handle_token".to_string(),
        zbus::zvariant::Value::from(handle_token.as_str()),
    );
    options.insert(
        "session_handle_token".to_string(),
        zbus::zvariant::Value::from(session_token.as_str()),
    );

    let _: OwnedObjectPath = proxy
        .call("CreateSession", &(options,))
        .await
        .map_err(|e| GpsError::Other(e.to_string()))?;

    let msg = tokio::time::timeout(
        Duration::from_secs(120),
        resp_stream.next(),
    )
    .await
    .map_err(|_| GpsError::Other("timeout waiting for CreateSession response".into()))?
    .ok_or_else(|| GpsError::Other("response stream ended".into()))?;

    let (code, _results): (u32, HashMap<String, OwnedValue>) = msg
        .body()
        .deserialize()
        .map_err(|e| GpsError::Other(e.to_string()))?;

    if code != 0 {
        return Err(GpsError::Other(format!(
            "CreateSession response code {}",
            code
        )));
    }

    let session_op = ObjectPath::try_from(session_path.as_str())
        .map_err(|e| GpsError::Other(e.to_string()))?;

    let start_req: OwnedObjectPath = proxy
        .call("Start", &(session_op, ""))
        .await
        .map_err(|e| GpsError::Other(e.to_string()))?;

    let start_proxy = Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        start_req.as_str(),
        "org.freedesktop.portal.Request",
    )
    .await
    .map_err(|e| GpsError::Other(e.to_string()))?;

    let mut start_stream = Box::pin(
        start_proxy
            .receive_signal("Response")
            .await
            .map_err(|e| GpsError::Other(e.to_string()))?,
    );

    let start_msg = tokio::time::timeout(
        Duration::from_secs(120),
        start_stream.next(),
    )
    .await
    .map_err(|_| GpsError::Other("timeout waiting for Start response".into()))?
    .ok_or_else(|| GpsError::Other("start response stream ended".into()))?;

    let (start_code, _): (u32, HashMap<String, OwnedValue>) = start_msg
        .body()
        .deserialize()
        .map_err(|e| GpsError::Other(e.to_string()))?;

    if start_code == 1 {
        return Err(GpsError::Denied);
    }

    if start_code != 0 {
        return Err(GpsError::Other(format!(
            "Start response code {}",
            start_code
        )));
    }

    let session_proxy = Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        session_path.as_str(),
        "org.freedesktop.portal.Location",
    )
    .await
    .map_err(|e| GpsError::Other(e.to_string()))?;

    let mut loc_stream = Box::pin(
        session_proxy
            .receive_signal("LocationUpdated")
            .await
            .map_err(|e| GpsError::Other(e.to_string()))?,
    );

    let loc_msg = tokio::time::timeout(
        Duration::from_secs(90),
        loc_stream.next(),
    )
    .await
    .map_err(|_| GpsError::Other("timeout waiting for LocationUpdated".into()))?
    .ok_or_else(|| GpsError::Other("location stream ended".into()))?;

    let (_handle, location_str): (OwnedObjectPath, String) = loc_msg
        .body()
        .deserialize()
        .map_err(|e| GpsError::Other(e.to_string()))?;

    let parts: Vec<&str> = location_str
        .split_whitespace()
        .collect();

    if parts.len() < 2 {
        return Err(GpsError::Other("invalid location string".into()));
    }

    let lat: f64 = parts[0]
        .parse()
        .map_err(|_| GpsError::Other("bad latitude".into()))?;

    let lng: f64 = parts[1]
        .parse()
        .map_err(|_| GpsError::Other("bad longitude".into()))?;

    if !lat.is_finite() || !lng.is_finite() {
        return Err(GpsError::Other("non-finite coordinates".into()));
    }

    Ok((lat, lng))
}

pub async fn detect_location_smart() -> Result<UserLocation, String> {
    match gps_via_portal().await {
        Ok((lat, lng)) => {
            let city = nearest_city(lat, lng).ok_or_else(|| {
                "no_city_database".to_string()
            })?;

            Ok(UserLocation {
                lat,
                lng,
                city: city.name,
                timezone: city.timezone,
                source: "gps".into(),
                confidence: "high".into(),
                gps_granted: true,
            })
        }
        Err(GpsError::Denied) => Err("permission_denied".into()),
        Err(e) => Err(match e {
            GpsError::Unavailable(msg) => format!("gps_unavailable: {}", msg),
            GpsError::Other(msg) => format!("gps_error: {}", msg),
            GpsError::Denied => "permission_denied".into(),
        }),
    }
}