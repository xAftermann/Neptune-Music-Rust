// Ayarlar > Sistem: dinleme istatistiklerini yıl özeti olarak göster, CSV veya JSON olarak dışa aktar.
(function () {
  const TEXT = {
    tr: {
      title: 'Dinleme İstatistikleri Dışa Aktarma', intro: 'Dinleme sürelerini ve yıl özetini CSV veya JSON dosyası olarak kaydeder.',
      year: 'Yıl', allTime: 'Tüm zamanlar', kind: 'İçerik', days: 'Gün gün süre', tracks: 'Şarkı başına süre', csv: 'CSV olarak kaydet', json: 'JSON olarak kaydet',
      summary: 'Yıl özeti', hours: 'saat', activeDays: 'etkin gün', streak: 'en uzun art arda gün', busiest: 'en yoğun gün', topTracks: 'En çok dinlenen şarkılar', topArtists: 'En çok dinlenen sanatçılar',
      noTracks: 'Bu yıl için şarkı bazlı kayıt yok (şarkı dökümü bu özellikten sonra tutulmaya başlandı).', saved: 'Kaydedildi: ', empty: 'Bu yıl için dinleme kaydı yok.'
    },
    en: {
      title: 'Listening Statistics Export', intro: 'Saves listening time and the yearly summary as a CSV or JSON file.',
      year: 'Year', allTime: 'All time', kind: 'Content', days: 'Time per day', tracks: 'Time per track', csv: 'Save as CSV', json: 'Save as JSON',
      summary: 'Year summary', hours: 'hours', activeDays: 'active days', streak: 'longest streak (days)', busiest: 'busiest day', topTracks: 'Most played tracks', topArtists: 'Most played artists',
      noTracks: 'No per-track data for this year (track breakdown is only recorded since this feature was added).', saved: 'Saved: ', empty: 'No listening recorded for this year.'
    },
    hu: {
      title: 'Hallgatási statisztikák exportálása', intro: 'A hallgatási időt és az éves összefoglalót CSV- vagy JSON-fájlba menti.', year: 'Év', allTime: 'Teljes idő', kind: 'Tartalom', days: 'Idő naponként', tracks: 'Idő számonként', csv: 'Mentés CSV-ként', json: 'Mentés JSON-ként', summary: 'Éves összefoglaló', hours: 'óra', activeDays: 'aktív nap', streak: 'leghosszabb sorozat (nap)', busiest: 'legaktívabb nap', topTracks: 'Legtöbbet hallgatott számok', topArtists: 'Legtöbbet hallgatott előadók', noTracks: 'Erre az évre nincs számonkénti adat (a számonkénti bontás csak e funkció megjelenése óta készül).', saved: 'Mentve: ', empty: 'Erre az évre nincs rögzített hallgatás.'
    },
    ru: {
      title: 'Экспорт статистики прослушивания', intro: 'Сохраняет время прослушивания и итоги года в файл CSV или JSON.', year: 'Год', allTime: 'За всё время', kind: 'Содержимое', days: 'Время по дням', tracks: 'Время по трекам', csv: 'Сохранить как CSV', json: 'Сохранить как JSON', summary: 'Итоги года', hours: 'ч', activeDays: 'активных дней', streak: 'самая длинная серия (дней)', busiest: 'самый активный день', topTracks: 'Самые прослушиваемые треки', topArtists: 'Самые прослушиваемые исполнители', noTracks: 'Нет данных по трекам за этот год (разбивка по трекам ведётся только с появления этой функции).', saved: 'Сохранено: ', empty: 'За этот год прослушиваний нет.'
    }
  };
  let t = TEXT.tr;

  // Arayüzün o anki dili esas alınır; köprü yoksa kayıtlı ayar kullanılır.
  async function pickTexts() {
    let lang = typeof window.__neptuneGetLang === 'function' ? window.__neptuneGetLang() : '';
    if (!lang) {
      try { lang = (await window.neptune.getSettings())?.language || ''; } catch { /* varsayılan dil */ }
    }
    lang = String(lang || 'tr');
    return TEXT[lang] || (lang === 'tr' ? TEXT.tr : TEXT.en);
  }

  // Dil değişince panel yerinde yeniden kurulur; yazılmış ama kaydedilmemiş alanlar korunur.
  function mountPanel(host, panel) {
    const old = document.getElementById(panel.id);
    if (!old) { host.parentElement.appendChild(panel); return; }
    old.querySelectorAll('input[id]').forEach((input) => {
      const twin = panel.querySelector('#' + input.id);
      if (twin && input.type !== 'checkbox' && input.value) twin.value = input.value;
    });
    old.replaceWith(panel);
  }
  const esc = (value) => String(value ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  async function init(rebuild = false) {
    const host = document.querySelector('#view-settings .settings-section');
    if (!host || (document.getElementById('stats-export-settings') && !rebuild) || !window.neptune || typeof window.neptune.getStatsYearSummary !== 'function') return;
    t = await pickTexts();
    const panel = document.createElement('div');
    panel.id = 'stats-export-settings';
    panel.className = 'settings-panel settings-section';
    panel.setAttribute('data-category', 'system');
    panel.setAttribute('data-keywords', 'istatistik dinleme yil ozeti disa aktar export csv json wrapped sure');
    panel.innerHTML = `<h3>${esc(t.title)}</h3>
      <p style="margin:0 0 12px;opacity:.75;font-size:12px;">${esc(t.intro)}</p>
      <div class="appearance-row"><label>${esc(t.year)}</label><select id="se-year"></select></div>
      <div class="appearance-row"><label>${esc(t.kind)}</label><select id="se-kind"><option value="days">${esc(t.days)}</option><option value="tracks">${esc(t.tracks)}</option></select></div>
      <div class="appearance-row"><button id="se-csv" class="folder-btn" type="button">${esc(t.csv)}</button><button id="se-json" class="folder-btn" type="button">${esc(t.json)}</button></div>
      <div id="se-summary" style="font-size:13px;line-height:1.6;"></div>
      <div id="se-message" role="status" style="min-height:18px;font-size:12px;opacity:.85;"></div>`;
    mountPanel(host, panel);
    const $ = (id) => panel.querySelector('#' + id);
    const say = (text, bad) => { const el = $('se-message'); el.textContent = text || ''; el.style.color = bad ? '#ff7b7b' : ''; };
    const fmt = (seconds) => `${(Number(seconds || 0) / 3600).toFixed(1)} ${t.hours}`;
    const selectedYear = () => ($('se-year').value === '' ? null : Number($('se-year').value));

    const renderSummary = (s) => {
      if (!s || !s.totalSeconds) { $('se-summary').textContent = t.empty; return; }
      const list = (items, label) => items.length ? `<div><strong>${esc(label)}</strong><ol style="margin:4px 0 8px 18px;padding:0;">${items.map((i) => `<li>${esc(i.title ?? i.artist)}${i.title && i.artist ? ' - ' + esc(i.artist) : ''} (${esc(fmt(i.seconds))})</li>`).join('')}</ol></div>` : '';
      $('se-summary').innerHTML = `<div><strong>${esc(t.summary)} ${esc(s.year)}:</strong> ${esc(fmt(s.totalSeconds))}, ${esc(s.activeDays)} ${esc(t.activeDays)}, ${esc(s.longestStreakDays)} ${esc(t.streak)}${s.busiestDay ? `, ${esc(t.busiest)}: ${esc(s.busiestDay.date)} (${esc(fmt(s.busiestDay.seconds))})` : ''}</div>`
        + (s.trackDataAvailable ? list(s.topTracks.slice(0, 5), t.topTracks) + list(s.topArtists.slice(0, 5), t.topArtists) : `<div style="opacity:.7;">${esc(t.noTracks)}</div>`);
    };
    const load = async () => {
      const year = selectedYear();
      if (year === null) { $('se-summary').textContent = ''; return; }
      try { renderSummary(await window.neptune.getStatsYearSummary(year)); } catch (e) { say(String(e?.message || e), true); }
    };

    const first = await window.neptune.getStatsYearSummary();
    const years = (first?.availableYears?.length ? first.availableYears : [first?.year]).filter(Boolean).slice().reverse();
    $('se-year').innerHTML = years.map((y) => `<option value="${esc(y)}">${esc(y)}</option>`).join('') + `<option value="">${esc(t.allTime)}</option>`;
    $('se-year').value = String(first?.year ?? years[0] ?? '');
    if (![...$('se-year').options].some((o) => o.value === $('se-year').value)) $('se-year').selectedIndex = 0;
    renderSummary(first);
    $('se-year').onchange = load;
    const save = async (format) => {
      say('');
      try {
        const path = await window.neptune.exportStats({ format, kind: $('se-kind').value, year: selectedYear() ?? undefined });
        if (path) say(t.saved + path);
      } catch (e) { say(String(e?.message || e).replace(/^Error: /, ''), true); }
    };
    $('se-csv').onclick = () => save('csv');
    $('se-json').onclick = () => save('json');
  }

  let rebuilding = Promise.resolve();
  window.addEventListener('neptune:language-changed', () => {
    if (!document.getElementById('stats-export-settings')) return;
    rebuilding = rebuilding.then(() => init(true)).catch(() => {});
  });

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', () => init());
  else init();
})();
