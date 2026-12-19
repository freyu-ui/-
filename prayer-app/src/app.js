const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWindow } = window.__TAURI__.window;

const startOverlay = document.getElementById('location-start-overlay');
const startupCitySelect = document.getElementById('startup-city-select');
const startupManualBtn = document.getElementById('startup-manual-btn');
const startupGpsBtn = document.getElementById('startup-gps-btn');
const startupStatus = document.getElementById('startup-status');
const startupQuitBtn = document.getElementById('startup-quit-btn');

const mainView = document.getElementById('main-view');
const cityLabel = document.getElementById('city-label');
const citySelect = document.getElementById('city-select');
const relocateBtn = document.getElementById('relocate-btn');
const locationWarning = document.getElementById('location-warning');

const currentTimeEl = document.getElementById('current-time');
const nextPrayerEl = document.getElementById('next-prayer');
const timesListEl = document.getElementById('prayer-times-list');
const startBtn = document.getElementById('start-btn');

const prayerScreen = document.getElementById('prayer-screen');
const prayerTestLabel = document.getElementById('prayer-test-label');
const prayerNameEl = document.getElementById('prayer-name');
const prayerCountdownEl = document.getElementById('prayer-countdown');

const PRAYER_NAMES = {
  fajr: 'الفجر',
  sunrise: 'الشروق',
  dhuhr: 'الظهر',
  asr: 'العصر',
  maghrib: 'المغرب',
  isha: 'العشاء',
};

const PRAYER_ORDER = [
  'fajr',
  'sunrise',
  'dhuhr',
  'asr',
  'maghrib',
  'isha',
];

const SOURCE_LABELS = {
  gps: 'مستشعرات النظام',
  manual: 'اختيار يدوي',
};

let currentLocation = null;
let currentPrayerName = 'صلاة';
let currentTestMode = false;
let clockTimer = null;
let timesTimer = null;
let stateTimer = null;

function pad2(n) {
  return String(n).padStart(2, '0');
}

function formatTime(seconds) {
  const s = Math.max(0, Math.floor(seconds));
  const m = Math.floor(s / 60);
  const sec = s % 60;
  return `${pad2(m)}:${pad2(sec)}`;
}

function formatInZone(
  tsSeconds,
  timeZone,
  withSeconds = false
) {
  try {
    const d = new Date(tsSeconds * 1000);

    const opts = {
      timeZone,
      hour: '2-digit',
      minute: '2-digit',
      hourCycle: 'h23',
    };

    if (withSeconds) {
      opts.second = '2-digit';
    }

    return new Intl.DateTimeFormat(
      'en-GB',
      opts
    ).format(d);
  } catch (e) {
    const d = new Date(tsSeconds * 1000);
    let out = `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;

    if (withSeconds) {
      out += `:${pad2(d.getSeconds())}`;
    }

    return out;
  }
}

function setStartupStatus(message, isError = true) {
  if (!startupStatus) return;

  startupStatus.textContent = message || '';
  startupStatus.style.color = isError
    ? '#f87171'
    : '#4ade80';
}

function setStartupButtonsEnabled(enabled) {
  if (startupManualBtn) {
    startupManualBtn.disabled = !enabled;
  }

  if (startupGpsBtn) {
    startupGpsBtn.disabled = !enabled;
  }
}

async function setFullscreen(enabled) {
  try {
    const win = getCurrentWindow();

    await win.setFullscreen(enabled);
    await win.setAlwaysOnTop(enabled);
  } catch (e) {
    console.error('fullscreen error:', e);
  }
}

function showPrayerScreen(name, testMode = false) {
  currentPrayerName = name || 'صلاة';
  currentTestMode = Boolean(testMode);

  if (prayerNameEl) {
    prayerNameEl.textContent = currentPrayerName;
  }

  if (prayerTestLabel) {
    prayerTestLabel.classList.toggle(
      'hidden',
      !currentTestMode
    );
  }

  if (prayerScreen) {
    prayerScreen.classList.remove('hidden');
  }

  setFullscreen(true);
}

function hidePrayerScreen() {
  if (prayerScreen) {
    prayerScreen.classList.add('hidden');
  }

  setFullscreen(false);
}

function updateClock() {
  if (!currentLocation || !currentTimeEl) return;

  currentTimeEl.textContent = formatInZone(
    Math.floor(Date.now() / 1000),
    currentLocation.timezone || 'UTC',
    true
  );
}

async function refreshTimes() {
  if (!currentLocation) return;

  try {
    const times = await invoke('get_prayer_times', {
      lat: currentLocation.lat,
      lng: currentLocation.lng,
      timezone: currentLocation.timezone,
    });

    const nowSec = Math.floor(Date.now() / 1000);
    const timeZone = currentLocation.timezone || 'UTC';

    const entries = PRAYER_ORDER.map((key) => [
      key,
      times[key],
    ]);

    let nextKey = null;
    let nextTs = null;

    for (const [key, ts] of entries) {
      if (
        key !== 'sunrise' &&
        Number.isFinite(ts) &&
        ts > nowSec
      ) {
        nextKey = key;
        nextTs = ts;
        break;
      }
    }

    if (timesListEl) {
      timesListEl.replaceChildren();

      for (const [key, ts] of entries) {
        const item = document.createElement('li');
        item.className = key === nextKey ? 'next' : '';

        const nameSpan = document.createElement('span');
        nameSpan.textContent = PRAYER_NAMES[key] || key;

        const timeSpan = document.createElement('span');
        timeSpan.textContent = formatInZone(ts, timeZone);

        item.append(nameSpan, timeSpan);
        timesListEl.appendChild(item);
      }
    }

    if (nextPrayerEl) {
      if (nextKey) {
        const diff = Math.max(0, nextTs - nowSec);

        nextPrayerEl.textContent =
          `الصلاة القادمة: ${PRAYER_NAMES[nextKey]} بعد ${formatTime(diff)}`;
      } else {
        nextPrayerEl.textContent =
          'لا توجد صلاة قادمة اليوم';
      }
    }
  } catch (e) {
    console.error('refreshTimes error:', e);
  }
}

async function refreshState() {
  try {
    const active = await invoke('get_active_prayer');

    if (active && active.remaining > 0) {
      currentPrayerName = active.name || 'صلاة';
      currentTestMode = Boolean(active.test_mode);

      showPrayerScreen(
        currentPrayerName,
        currentTestMode
      );

      if (prayerCountdownEl) {
        prayerCountdownEl.textContent = formatTime(
          active.remaining
        );
      }
    } else if (
      prayerScreen &&
      !prayerScreen.classList.contains('hidden')
    ) {
      hidePrayerScreen();
    }
  } catch (e) {
    console.error('refreshState error:', e);
  }
}

function startTimers() {
  if (!clockTimer) {
    clockTimer = setInterval(updateClock, 1000);
  }

  if (!timesTimer) {
    timesTimer = setInterval(refreshTimes, 60000);
  }

  if (!stateTimer) {
    stateTimer = setInterval(refreshState, 1000);
  }
}

function stopTimers() {
  if (clockTimer) clearInterval(clockTimer);
  if (timesTimer) clearInterval(timesTimer);
  if (stateTimer) clearInterval(stateTimer);

  clockTimer = null;
  timesTimer = null;
  stateTimer = null;
}

function appendCityOptions(selectElement, cities) {
  if (!selectElement) return;

  selectElement.replaceChildren();

  for (const city of cities) {
    const option = document.createElement('option');
    option.value = city.name;
    option.textContent = city.name;
    option.dataset.lat = String(city.lat);
    option.dataset.lng = String(city.lng);
    option.dataset.timezone = city.timezone;

    selectElement.appendChild(option);
  }
}

async function populateCities() {
  try {
    const cities = await invoke('get_cities_list');

    appendCityOptions(startupCitySelect, cities);
    appendCityOptions(citySelect, cities);

    if (
      currentLocation &&
      citySelect
    ) {
      const exists = Array.from(citySelect.options).some(
        (option) => option.value === currentLocation.city
      );

      if (exists) {
        citySelect.value = currentLocation.city;
      }
    }
  } catch (e) {
    console.error('populateCities error:', e);
    setStartupStatus(
      'تعذر تحميل قائمة المدن المحلية.'
    );
  }
}

function applyLocation(loc) {
  currentLocation = loc;

  if (cityLabel) {
    const sourceLabel =
      SOURCE_LABELS[loc.source] || loc.source || 'محلي';

    cityLabel.textContent = `${loc.city} — ${sourceLabel}`;
  }

  if (locationWarning) {
    if (loc.source === 'gps') {
      locationWarning.classList.add('hidden');
      locationWarning.textContent = '';
    } else {
      locationWarning.classList.remove('hidden');
      locationWarning.textContent =
        'تم اختيار المدينة يدوياً، وسيتم حساب المواقيت من إحداثياتها ومنطقتها الزمنية الثابتة.';
    }
  }

  if (citySelect && currentLocation) {
    const match = Array.from(citySelect.options).find(
      (option) => option.value === currentLocation.city
    );

    if (match) {
      citySelect.value = match.value;
    }
  }

  updateClock();
  refreshTimes();
}

function showMainInterface() {
  if (startOverlay) {
    startOverlay.classList.add('hidden');
  }

  if (mainView) {
    mainView.classList.remove('hidden');
  }

  startTimers();
  refreshState();
}

function showStartupInterface(message = '') {
  if (mainView) {
    mainView.classList.add('hidden');
  }

  if (startOverlay) {
    startOverlay.classList.remove('hidden');
  }

  stopTimers();
  setStartupButtonsEnabled(true);
  setStartupStatus(message);
}

function requestBrowserGeolocation() {
  return new Promise((resolve, reject) => {
    if (
      !('geolocation' in navigator) ||
      !navigator.geolocation
    ) {
      reject(new Error('web_geolocation_unsupported'));
      return;
    }

    navigator.geolocation.getCurrentPosition(
      async (position) => {
        try {
          const loc = await invoke(
            'set_detected_location',
            {
              lat: position.coords.latitude,
              lng: position.coords.longitude,
            }
          );

          resolve(loc);
        } catch (e) {
          reject(e);
        }
      },
      (error) => {
        reject(error);
      },
      {
        enableHighAccuracy: true,
        timeout: 15000,
        maximumAge: 600000,
      }
    );
  });
}

async function detectPhysicalLocation() {
  setStartupButtonsEnabled(false);
  setStartupStatus(
    'جارٍ طلب الموقع من مستشعرات النظام... قد تظهر نافذة إذن من نظام التشغيل.',
    false
  );

  try {
    // Linux: عبر org.freedesktop.portal.Location.
    // Windows/macOS: هذه الدالة تعيد use_web_geolocation ثم نستخدم
    // واجهة الموقع الخاصة بالنظام من المتصفح/Tauri.
    return await invoke('detect_location');
  } catch (e) {
    const message = String(e);

    if (message.includes('permission_denied')) {
      throw new Error('تم رفض إذن الموقع من النظام.');
    }

    setStartupStatus(
      'تعذر استخدام مستشعر النظام مباشرة، جارٍ تجربة واجهة الموقع...',
      false
    );

    return await requestBrowserGeolocation();
  }
}

async function useGpsLocation() {
  setStartupButtonsEnabled(false);
  setStartupStatus('');

  try {
    const loc = await detectPhysicalLocation();

    await populateCities();
    applyLocation(loc);
    showMainInterface();
    setStartupButtonsEnabled(true);
  } catch (e) {
    console.error(e);

    setStartupButtonsEnabled(true);
    setStartupStatus(
      'تعذر تحديد الموقع آلياً. يمكنك الآن اختيار مدينتك يدوياً من القائمة والدخول فوراً.'
    );
  }
}

async function useManualStartupCity() {
  const selectedCity = startupCitySelect?.value;

  if (!selectedCity) {
    setStartupStatus('اختر مدينة من القائمة أولاً.');
    return;
  }

  setStartupButtonsEnabled(false);
  setStartupStatus('جارٍ حفظ المدينة...', false);

  try {
    const loc = await invoke('set_manual_city', {
      name: selectedCity,
    });

    applyLocation(loc);
    showMainInterface();
    setStartupButtonsEnabled(true);
  } catch (e) {
    console.error(e);
    setStartupButtonsEnabled(true);
    setStartupStatus(`تعذر حفظ المدينة: ${e}`);
  }
}

startupManualBtn?.addEventListener('click', () => {
  useManualStartupCity();
});

startupGpsBtn?.addEventListener('click', () => {
  useGpsLocation();
});

startupQuitBtn?.addEventListener('click', async () => {
  try {
    await getCurrentWindow().close();
  } catch (e) {
    console.error(e);
  }
});

relocateBtn?.addEventListener('click', async () => {
  if (!currentLocation) {
    showStartupInterface(
      'اختر مدينة يدوياً أو حدد موقعك بمستشعرات النظام.'
    );
    return;
  }

  if (locationWarning) {
    locationWarning.classList.remove('hidden');
    locationWarning.textContent =
      'جارٍ طلب الموقع من مستشعرات النظام...';
  }

  try {
    const loc = await detectPhysicalLocation();
    applyLocation(loc);
  } catch (e) {
    console.error(e);

    if (locationWarning) {
      locationWarning.classList.remove('hidden');
      locationWarning.textContent =
        'تعذر تحديد الموقع آلياً؛ سيبقى آخر موقع صالح محفوظاً، ويمكنك اختيار مدينة يدوياً.';
    }
  }
});

citySelect?.addEventListener('change', async (event) => {
  try {
    const loc = await invoke('set_manual_city', {
      name: event.target.value,
    });

    applyLocation(loc);
  } catch (e) {
    console.error('set_manual_city error:', e);
  }
});

startBtn?.addEventListener('click', async () => {
  try {
    const remaining = await invoke('start_prayer');

    showPrayerScreen(
      'صلاة اختبارية',
      true
    );

    if (prayerCountdownEl) {
      prayerCountdownEl.textContent = formatTime(
        remaining
      );
    }
  } catch (e) {
    console.error(e);
  }
});

window.addEventListener('DOMContentLoaded', async () => {
  await populateCities();

  await listen('prayer_started', (event) => {
    const payload =
      typeof event.payload === 'string'
        ? {
            name: event.payload,
            test_mode: false,
          }
        : event.payload;

    const name =
      payload?.name ||
      payload?.prayer_name ||
      'صلاة';

    const testMode = Boolean(
      payload?.test_mode
    );

    currentPrayerName = name;
    currentTestMode = testMode;

    showPrayerScreen(name, testMode);

    if (prayerCountdownEl) {
      prayerCountdownEl.textContent = '15:00';
    }
  });

  try {
    const savedLocation = await invoke(
      'get_current_location'
    );

    if (
      savedLocation &&
      Number.isFinite(savedLocation.lat) &&
      Number.isFinite(savedLocation.lng) &&
      savedLocation.timezone
    ) {
      await populateCities();
      applyLocation(savedLocation);
      showMainInterface();
    } else {
      showStartupInterface(
        'اختر مدينتك يدوياً أو استخدم مستشعرات النظام.'
      );
    }
  } catch (e) {
    console.error(e);
    showStartupInterface(
      'اختر مدينتك يدوياً للدخول فوراً.'
    );
  }
});