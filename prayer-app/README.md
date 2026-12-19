# prayer-app — التشغيل والاختبار

## التشغيل (مهم)
```bash
cd ~/projects/prayer-app
npm install
npm run tauri dev
```
**لا تشغّل `src-tauri/target/debug/prayer-app` مباشرة.** نسخة dev تحمّل الواجهة من خادم
`tauri dev` على `127.0.0.1`. إذا انتهى `tauri dev` وبقي الملف التنفيذي شغالاً (أو شغّلته
يدوياً) تظهر الرسالة: `Could not connect to 127.0.0.1: Connection refused`.
- أغلق أي نسخة عالقة: `pkill -f target/debug/prayer-app`
- للنسخة المستقلة: `npm run tauri build` ثم شغّل الحزمة الناتجة.

## البناء والاختبار (جهاز ضعيف)
```bash
cd ~/projects/prayer-app/src-tauri
cargo check --lib -j 1
cargo test --lib -j 1 prayer_engine
cargo test --lib -j 1 prayer_state
```

## اختبار المجدول بدون انتظار
في نسخ debug فقط، قدّم ساعة المجدول بالثواني (مثلاً لتصبح قبل الظهر بـ 20 ثانية):
```bash
PRAYER_TIME_OFFSET_SECS=<ثوانٍ> npm run tauri dev
```
أو جرّب زر «بدء الصلاة (اختبار)» لاختبار القفل نفسه. بعد انطلاق صلاة حقيقية
راجع `prayer_state.json` في `app_data_dir`: يجب أن ترى `last_fired_prayer_id` مثل `dhuhr_20800`.

## Wayland
- يضبط التطبيق تلقائياً `GDK_BACKEND=x11` (XWayland) عند اكتشاف Wayland. لتعطيله:
  `PRAYER_NATIVE_WAYLAND=1 npm run tauri dev`.
- شاشة بيضاء/رسوميات: `PRAYER_SAFE_RENDER=1 npm run tauri dev`
  (يضبط `WEBKIT_DISABLE_COMPOSITING_MODE=1`).
- أخطاء النوافذ (fullscreen/always-on-top/position) تُسجَّل في الطرفية بالشكل
  `lock: ... failed (ignored)` ولا توقف التطبيق.

## الأذان
المسار: `<app_data_dir>/adhan.mp3` (مثلاً `~/.local/share/<identifier>/adhan.mp3`).
عند تغيير `identifier` إلى `com.prayerapp.desktop` انقل `adhan.mp3` و`location.json`
و`prayer_state.json` إلى المجلد الجديد.
