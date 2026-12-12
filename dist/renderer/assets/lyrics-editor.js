(() => {
  'use strict';

  // LRC Stüdyo metinleri: modül kendi dört dillik tablosunu taşır. "Html" ile biten anahtarlar yalnızca bu dosyadaki güvenli <strong> etiketlerini içerir.
  const LRC_TEXTS = {
    tr: {
      badge: 'LRC STÜDYO', noTrack: 'Parça Seçilmedi', unknownArtist: 'Bilinmeyen Sanatçı', unknownTrack: 'Bilinmeyen Parça', unknown: 'Bilinmeyen', nowPlaying: 'Çalan Parça',
      modeTap: 'Canlı Zamanla (Boşluk Tuşu)', modeList: 'Hassas Liste & İnce Ayar', modeRaw: 'Düz Metin / İçe Aktar', close: 'Kapat',
      rewind: '3 Saniye Geriye Sar', forward: '3 Saniye İleriye Sar', playPause: 'Oynat / Duraklat', play: 'Oynat', pause: 'Duraklat', speed: 'Hız:',
      tapHelpHtml: 'Şarkıyı dinlerken şarkıcının o satıra başladığı anda klavyeden <strong>BOŞLUK (SPACE)</strong> tuşuna veya aşağıdaki <strong>ZAMAN DAMGALA</strong> butonuna basın. İmleç otomatik olarak bir sonraki satıra geçecektir.',
      songStart: '-- Şarkı Başı --', activeHint: 'Aktif satır burada görünecektir', nextLine: '-- Sonraki satır --', stamp: 'ZAMAN DAMGALA (BOŞLUK / SPACE)',
      undoTitle: 'Önceki satıra dön ve zaman damgasını geri al', undo: 'Geri Al (Backspace)', skipTitle: 'Zaman damgası vurmadan sonrakine geç', skip: 'Sonrakine Geç (Tab)',
      restartTitle: 'Canlı zamanlamayı başa sar', restart: 'Baştan Başla', progress: 'Satır {i} / {n} ({p})', pct: '%{n}',
      addLine: '+ Yeni Satır Ekle', sortLines: 'Zamana Göre Sırala', shiftAll: 'Toplu Kaydır:',
      rawHelpHtml: 'İnternetten kopyaladığınız düz şarkı sözlerini veya mevcut bir .lrc içeriğini buraya yapıştırıp <strong>"Satırlara Dönüştür ve Başlat"</strong> butonuna basın. Ardından <strong>"Canlı Zamanlama"</strong> moduna geçerek şarkıyı dinlerken kolayca damgalayabilirsiniz.',
      rawPh: 'Şarkı sözlerini buraya yapıştırın...', parse: 'Satırlara Dönüştür ve Başlat', loadCurrent: 'Şarkının Mevcut Sözlerini Çek', ready: 'Hazır',
      exportFile: '.LRC Dosyası Olarak Kaydet', saveLibrary: 'Kütüphaneye Kaydet & Uygula', newLine: 'Yeni Satır',
      sorted: 'Satırlar zamana göre sıralandı.', shifted: 'Tüm satırlar {d}ms kaydırıldı.', prepared: '{n} satır hazırlandı. Canlı zamanlamayı başlatabilirsiniz.',
      allTimed: 'Tüm satırlar zamanlandı! Kütüphaneye kaydedebilirsiniz.', stamped: 'Satır {i} / {n} damgalandı ({t})', undone: 'Satır {i} geri alındı.',
      jumped: 'Satır {i} konumuna atlandı.', restarted: 'Canlı zamanlama başa sarıldı.', noLyrics: '-- Söz Yok --',
      addLyricsHint: 'Lütfen "Düz Metin / İçe Aktar" sekmesinden söz ekleyin', emptyLine: '(Boş satır)', done: '[Bitti]', allDone: 'Tüm satırlar tamamlandı!', songEnd: '-- Şarkı Sonu --',
      noLinesYet: 'Henüz satır yok. "Düz Metin / İçe Aktar" sekmesinden söz ekleyebilirsiniz.', listenTitle: 'Bu satırdan itibaren dinle', listen: 'Dinle', deleteLine: 'Satırı Sil',
      noActiveTrack: 'Aktif çalan parça bulunamadı.', loading: 'Sözler yükleniyor...', loaded: '{n} satır başarıyla yüklendi.',
      noSaved: 'Bu şarkı için kayıtlı söz bulunamadı. Düz metin sekmesinden söz ekleyebilirsiniz.', loadError: 'Sözler alınamadı: {msg}',
      needTrack: 'Kayıt için aktif bir parça gereklidir.', savedLib: 'Sözler kütüphaneye başarıyla kaydedildi ve uygulandı!', saveError: 'Kayıt hatası: {msg}',
      nothingToExport: 'Dışa aktarılacak satır yok.', exported: 'LRC dosyası kaydedildi: {path}', exportError: 'Dosya kaydetme hatası: {msg}',
      cardTitle: 'LRC Şarkı Sözü Stüdyosu', cardDesc: 'Şarkıyı dinlerken boşluk (space) tuşuna basarak milisaniyelik canlı zaman damgası vurun veya hassas tablo üzerinden satırları düzenleyin.', openStudio: 'LRC Stüdyo Editörünü Aç',
    },
    en: {
      badge: 'LRC STUDIO', noTrack: 'No track selected', unknownArtist: 'Unknown artist', unknownTrack: 'Unknown track', unknown: 'Unknown', nowPlaying: 'Now playing',
      modeTap: 'Live timing (Space)', modeList: 'Precise list & fine-tuning', modeRaw: 'Plain text / Import', close: 'Close',
      rewind: 'Rewind 3 seconds', forward: 'Forward 3 seconds', playPause: 'Play / Pause', play: 'Play', pause: 'Pause', speed: 'Speed:',
      tapHelpHtml: 'While listening, press <strong>SPACE</strong> or the <strong>STAMP TIME</strong> button below the moment the singer starts each line. The cursor moves to the next line automatically.',
      songStart: '-- Start of song --', activeHint: 'The active line will appear here', nextLine: '-- Next line --', stamp: 'STAMP TIME (SPACE)',
      undoTitle: 'Go back to the previous line and undo its timestamp', undo: 'Undo (Backspace)', skipTitle: 'Skip to the next line without stamping', skip: 'Skip (Tab)',
      restartTitle: 'Restart live timing from the beginning', restart: 'Start over', progress: 'Line {i} / {n} ({p})', pct: '{n}%',
      addLine: '+ Add line', sortLines: 'Sort by time', shiftAll: 'Shift all:',
      rawHelpHtml: 'Paste plain lyrics copied from the internet or existing .lrc content here and press <strong>"Convert to lines and start"</strong>. Then switch to <strong>"Live timing"</strong> mode to stamp the lines easily while listening.',
      rawPh: 'Paste the lyrics here...', parse: 'Convert to lines and start', loadCurrent: "Load the song's current lyrics", ready: 'Ready',
      exportFile: 'Save as .LRC file', saveLibrary: 'Save to library & apply', newLine: 'New line',
      sorted: 'Lines sorted by time.', shifted: 'All lines shifted by {d} ms.', prepared: '{n} lines ready. You can start live timing.',
      allTimed: 'All lines are timed! You can save them to the library.', stamped: 'Line {i} / {n} stamped ({t})', undone: 'Line {i} undone.',
      jumped: 'Jumped to line {i}.', restarted: 'Live timing restarted.', noLyrics: '-- No lyrics --',
      addLyricsHint: 'Add lyrics from the "Plain text / Import" tab', emptyLine: '(Empty line)', done: '[Done]', allDone: 'All lines completed!', songEnd: '-- End of song --',
      noLinesYet: 'No lines yet. You can add lyrics from the "Plain text / Import" tab.', listenTitle: 'Listen from this line', listen: 'Listen', deleteLine: 'Delete line',
      noActiveTrack: 'No track is currently playing.', loading: 'Loading lyrics...', loaded: '{n} lines loaded.',
      noSaved: 'No saved lyrics for this song. You can add lyrics from the plain text tab.', loadError: "Couldn't load lyrics: {msg}",
      needTrack: 'A playing track is needed to save.', savedLib: 'Lyrics saved to the library and applied!', saveError: 'Save error: {msg}',
      nothingToExport: 'No lines to export.', exported: 'LRC file saved: {path}', exportError: 'File save error: {msg}',
      cardTitle: 'LRC Lyrics Studio', cardDesc: 'Press Space while listening to stamp lines live with millisecond precision, or edit lines in the precise table.', openStudio: 'Open LRC Studio editor',
    },
    hu: {
      badge: 'LRC STÚDIÓ', noTrack: 'Nincs kiválasztott dal', unknownArtist: 'Ismeretlen előadó', unknownTrack: 'Ismeretlen dal', unknown: 'Ismeretlen', nowPlaying: 'Most szól',
      modeTap: 'Élő időzítés (Szóköz)', modeList: 'Pontos lista és finomhangolás', modeRaw: 'Egyszerű szöveg / Importálás', close: 'Bezárás',
      rewind: 'Visszatekerés 3 mp-cel', forward: 'Előretekerés 3 mp-cel', playPause: 'Lejátszás / Szünet', play: 'Lejátszás', pause: 'Szünet', speed: 'Sebesség:',
      tapHelpHtml: 'Hallgatás közben nyomd meg a <strong>SZÓKÖZT</strong> vagy a lenti <strong>IDŐBÉLYEG</strong> gombot abban a pillanatban, amikor az énekes elkezdi a sort. A kurzor automatikusan a következő sorra lép.',
      songStart: '-- Dal eleje --', activeHint: 'Itt jelenik meg az aktív sor', nextLine: '-- Következő sor --', stamp: 'IDŐBÉLYEG (SZÓKÖZ)',
      undoTitle: 'Vissza az előző sorra és az időbélyeg visszavonása', undo: 'Visszavonás (Backspace)', skipTitle: 'Ugrás a következő sorra időbélyeg nélkül', skip: 'Kihagyás (Tab)',
      restartTitle: 'Élő időzítés újraindítása az elejéről', restart: 'Újrakezdés', progress: '{i}. sor / {n} ({p})', pct: '{n}%',
      addLine: '+ Új sor', sortLines: 'Rendezés idő szerint', shiftAll: 'Összes eltolása:',
      rawHelpHtml: 'Illeszd be ide az internetről másolt dalszöveget vagy egy meglévő .lrc tartalmát, majd nyomd meg a <strong>„Sorokká alakítás és indítás”</strong> gombot. Ezután válts <strong>„Élő időzítés”</strong> módra, és hallgatás közben könnyen időbélyegezheted a sorokat.',
      rawPh: 'Illeszd be ide a dalszöveget...', parse: 'Sorokká alakítás és indítás', loadCurrent: 'A dal jelenlegi szövegének betöltése', ready: 'Kész',
      exportFile: 'Mentés .LRC fájlként', saveLibrary: 'Mentés a könyvtárba és alkalmazás', newLine: 'Új sor',
      sorted: 'Sorok idő szerint rendezve.', shifted: 'Minden sor eltolva {d} ms-mal.', prepared: '{n} sor kész. Indíthatod az élő időzítést.',
      allTimed: 'Minden sor időzítve! Mentheted a könyvtárba.', stamped: '{i}. sor / {n} időbélyegezve ({t})', undone: '{i}. sor visszavonva.',
      jumped: 'Ugrás a(z) {i}. sorra.', restarted: 'Élő időzítés újraindítva.', noLyrics: '-- Nincs szöveg --',
      addLyricsHint: 'Adj hozzá szöveget az „Egyszerű szöveg / Importálás” lapon', emptyLine: '(Üres sor)', done: '[Kész]', allDone: 'Minden sor kész!', songEnd: '-- Dal vége --',
      noLinesYet: 'Még nincs sor. Szöveget az „Egyszerű szöveg / Importálás” lapon adhatsz hozzá.', listenTitle: 'Lejátszás ettől a sortól', listen: 'Meghallgatás', deleteLine: 'Sor törlése',
      noActiveTrack: 'Jelenleg nem szól dal.', loading: 'Dalszöveg betöltése...', loaded: '{n} sor betöltve.',
      noSaved: 'Ehhez a dalhoz nincs mentett szöveg. Az egyszerű szöveg lapon adhatsz hozzá.', loadError: 'Nem sikerült betölteni a szöveget: {msg}',
      needTrack: 'A mentéshez szóló dal szükséges.', savedLib: 'Szöveg mentve a könyvtárba és alkalmazva!', saveError: 'Mentési hiba: {msg}',
      nothingToExport: 'Nincs exportálható sor.', exported: 'LRC-fájl mentve: {path}', exportError: 'Fájlmentési hiba: {msg}',
      cardTitle: 'LRC dalszövegstúdió', cardDesc: 'Hallgatás közben a szóközzel ezredmásodperc pontossággal időbélyegezheted a sorokat, vagy szerkesztheted őket a pontos táblázatban.', openStudio: 'LRC stúdió megnyitása',
    },
    ru: {
      badge: 'LRC-СТУДИЯ', noTrack: 'Трек не выбран', unknownArtist: 'Неизвестный исполнитель', unknownTrack: 'Неизвестный трек', unknown: 'Неизвестно', nowPlaying: 'Сейчас играет',
      modeTap: 'Живая синхронизация (Пробел)', modeList: 'Точный список и подстройка', modeRaw: 'Обычный текст / Импорт', close: 'Закрыть',
      rewind: 'Назад на 3 секунды', forward: 'Вперёд на 3 секунды', playPause: 'Воспроизвести / Пауза', play: 'Играть', pause: 'Пауза', speed: 'Скорость:',
      tapHelpHtml: 'Во время прослушивания нажимайте <strong>ПРОБЕЛ</strong> или кнопку <strong>ОТМЕТИТЬ ВРЕМЯ</strong> ниже в момент, когда исполнитель начинает строку. Курсор автоматически перейдёт к следующей строке.',
      songStart: '-- Начало песни --', activeHint: 'Здесь появится активная строка', nextLine: '-- Следующая строка --', stamp: 'ОТМЕТИТЬ ВРЕМЯ (ПРОБЕЛ)',
      undoTitle: 'Вернуться к предыдущей строке и отменить отметку', undo: 'Отменить (Backspace)', skipTitle: 'Перейти к следующей строке без отметки', skip: 'Пропустить (Tab)',
      restartTitle: 'Начать живую синхронизацию заново', restart: 'Начать заново', progress: 'Строка {i} / {n} ({p})', pct: '{n}%',
      addLine: '+ Добавить строку', sortLines: 'Сортировать по времени', shiftAll: 'Сдвинуть все:',
      rawHelpHtml: 'Вставьте сюда обычный текст песни из интернета или содержимое существующего .lrc и нажмите <strong>«Разбить на строки и начать»</strong>. Затем перейдите в режим <strong>«Живая синхронизация»</strong>, чтобы легко отмечать строки во время прослушивания.',
      rawPh: 'Вставьте текст песни сюда...', parse: 'Разбить на строки и начать', loadCurrent: 'Загрузить текущий текст песни', ready: 'Готово',
      exportFile: 'Сохранить как файл .LRC', saveLibrary: 'Сохранить в библиотеку и применить', newLine: 'Новая строка',
      sorted: 'Строки отсортированы по времени.', shifted: 'Все строки сдвинуты на {d} мс.', prepared: 'Подготовлено строк: {n}. Можно начинать живую синхронизацию.',
      allTimed: 'Все строки синхронизированы! Можно сохранить в библиотеку.', stamped: 'Строка {i} / {n} отмечена ({t})', undone: 'Строка {i} отменена.',
      jumped: 'Переход к строке {i}.', restarted: 'Живая синхронизация начата заново.', noLyrics: '-- Нет текста --',
      addLyricsHint: 'Добавьте текст на вкладке «Обычный текст / Импорт»', emptyLine: '(Пустая строка)', done: '[Готово]', allDone: 'Все строки готовы!', songEnd: '-- Конец песни --',
      noLinesYet: 'Строк пока нет. Текст можно добавить на вкладке «Обычный текст / Импорт».', listenTitle: 'Слушать с этой строки', listen: 'Слушать', deleteLine: 'Удалить строку',
      noActiveTrack: 'Сейчас ничего не играет.', loading: 'Загрузка текста...', loaded: 'Загружено строк: {n}.',
      noSaved: 'Для этой песни нет сохранённого текста. Его можно добавить на вкладке обычного текста.', loadError: 'Не удалось загрузить текст: {msg}',
      needTrack: 'Для сохранения нужен воспроизводимый трек.', savedLib: 'Текст сохранён в библиотеку и применён!', saveError: 'Ошибка сохранения: {msg}',
      nothingToExport: 'Нет строк для экспорта.', exported: 'Файл LRC сохранён: {path}', exportError: 'Ошибка сохранения файла: {msg}',
      cardTitle: 'LRC-студия текстов', cardDesc: 'Во время прослушивания нажимайте пробел, чтобы отмечать строки с точностью до миллисекунды, или редактируйте их в точной таблице.', openStudio: 'Открыть редактор LRC-студии',
    },
  };
  const lrcLang = () => {
    const l = typeof window.__neptuneGetLang === 'function' ? window.__neptuneGetLang() : 'tr';
    return LRC_TEXTS[l] ? l : 'tr';
  };
  const L = (key, vars) => {
    const raw = LRC_TEXTS[lrcLang()][key] ?? LRC_TEXTS.tr[key] ?? key;
    return vars ? raw.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m)) : raw;
  };
  const escAttr = (v) => String(v ?? '').replace(/[<>&"]/g, (c) => ({ '<': '&lt;', '>': '&gt;', '&': '&amp;', '"': '&quot;' }[c]));
  // data-lrc: yazı, data-lrc-html: güvenli <strong> içeren yazı, data-lrc-title / data-lrc-ph: ipucu ve yer tutucu.
  const applyLrcTexts = (root) => {
    if (!root) return;
    root.querySelectorAll('[data-lrc]').forEach((el) => { el.textContent = L(el.dataset.lrc); });
    root.querySelectorAll('[data-lrc-html]').forEach((el) => { el.innerHTML = L(el.dataset.lrcHtml); });
    root.querySelectorAll('[data-lrc-title]').forEach((el) => { el.title = L(el.dataset.lrcTitle); });
    root.querySelectorAll('[data-lrc-ph]').forEach((el) => { el.placeholder = L(el.dataset.lrcPh); });
  };

  // Format millisecond to mm:ss.cs
  function formatTime(ms) {
    const totalMs = Math.max(0, Math.round(ms || 0));
    const m = Math.floor(totalMs / 60000);
    const s = Math.floor((totalMs % 60000) / 1000);
    const cs = Math.floor((totalMs % 1000) / 10);
    return `[${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}.${String(cs).padStart(2, '0')}]`;
  }

  function formatDisplaySeconds(sec) {
    const s = Math.max(0, Math.floor(sec || 0));
    const m = Math.floor(s / 60);
    const rem = s % 60;
    return `${String(m).padStart(2, '0')}:${String(rem).padStart(2, '0')}`;
  }

  // State
  let editorModal = null;
  let currentTrack = null;
  let lines = [];
  let currentTapIndex = 0;
  let currentMode = 'tap';
  let isSpaceStamping = false;

  const audio = document.getElementById('audio-el');

  function initEditorModal() {
    if (!editorModal) {
      editorModal = document.getElementById('lyrics-sync-editor-modal');
    }
    if (editorModal) return;

    editorModal = document.createElement('div');
    editorModal.id = 'lyrics-sync-editor-modal';
    editorModal.className = 'lrc-editor-modal';
    editorModal.hidden = true;

    editorModal.innerHTML = `
      <div class="lrc-editor-window">
        <div class="lrc-editor-header">
          <div class="lrc-editor-title-group">
            <div class="lrc-editor-badge" data-lrc="badge"></div>
            <div class="lrc-editor-track-info">
              <h3 class="lrc-editor-track-title" id="lrc-editor-track-title" data-lrc="noTrack"></h3>
              <span class="lrc-editor-track-artist" id="lrc-editor-track-artist" data-lrc="unknownArtist"></span>
            </div>
          </div>
          <div class="lrc-editor-mode-nav">
            <button type="button" class="lrc-mode-btn active" data-mode="tap" data-lrc="modeTap"></button>
            <button type="button" class="lrc-mode-btn" data-mode="list" data-lrc="modeList"></button>
            <button type="button" class="lrc-mode-btn" data-mode="raw" data-lrc="modeRaw"></button>
          </div>
          <button type="button" class="lrc-editor-close-btn" id="lrc-editor-close-btn" data-lrc-title="close">
            <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>
          </button>
        </div>

        <div class="lrc-editor-player-bar">
          <div class="lrc-player-playback-controls">
            <button type="button" class="lrc-player-btn" id="lrc-player-rewind" data-lrc-title="rewind">-3s</button>
            <button type="button" class="lrc-player-btn lrc-player-play-btn" id="lrc-player-toggle-play" data-lrc-title="playPause"></button>
            <button type="button" class="lrc-player-btn" id="lrc-player-forward" data-lrc-title="forward">+3s</button>
          </div>
          <div class="lrc-player-time-display">
            <span id="lrc-player-current-time">00:00.00</span> / <span id="lrc-player-duration">00:00</span>
          </div>
          <div class="lrc-player-rate-group">
            <span class="lrc-player-rate-label" data-lrc="speed"></span>
            <button type="button" class="lrc-rate-btn" data-rate="0.75">0.75×</button>
            <button type="button" class="lrc-rate-btn" data-rate="0.85">0.85×</button>
            <button type="button" class="lrc-rate-btn active" data-rate="1.00">1.00×</button>
          </div>
        </div>

        <div class="lrc-editor-body">
          <!-- 1. Tap-to-Sync Mode -->
          <div id="lrc-section-tap" class="lrc-section active">
            <div class="lrc-tap-instructions" data-lrc-html="tapHelpHtml"></div>
            <div class="lrc-tap-preview-stage">
              <div class="lrc-tap-prev-line" id="lrc-tap-prev-line" data-lrc="songStart"></div>
              <div class="lrc-tap-active-line" id="lrc-tap-active-line">
                <span class="lrc-tap-line-tag" id="lrc-tap-active-tag">[00:00.00]</span>
                <span class="lrc-tap-line-text" id="lrc-tap-active-text" data-lrc="activeHint"></span>
              </div>
              <div class="lrc-tap-next-line" id="lrc-tap-next-line" data-lrc="nextLine"></div>
            </div>
            <div class="lrc-tap-actions">
              <button type="button" class="lrc-stamp-btn" id="lrc-stamp-btn">
                <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/></svg>
                <span data-lrc="stamp"></span>
              </button>
              <div class="lrc-tap-sub-actions">
                <button type="button" class="lrc-sub-btn" id="lrc-tap-undo-btn" data-lrc-title="undoTitle" data-lrc="undo"></button>
                <button type="button" class="lrc-sub-btn" id="lrc-tap-skip-btn" data-lrc-title="skipTitle" data-lrc="skip"></button>
                <button type="button" class="lrc-sub-btn" id="lrc-tap-restart-btn" data-lrc-title="restartTitle" data-lrc="restart"></button>
              </div>
            </div>
            <div class="lrc-tap-progress-bar-wrap">
              <div class="lrc-tap-progress-info">
                <span id="lrc-tap-progress-text"></span>
              </div>
              <div class="lrc-tap-progress-bar"><div class="lrc-tap-progress-fill" id="lrc-tap-progress-fill"></div></div>
            </div>
          </div>

          <!-- 2. Fine-Tune List Mode -->
          <div id="lrc-section-list" class="lrc-section">
            <div class="lrc-list-toolbar">
              <div class="lrc-list-toolbar-left">
                <button type="button" class="lrc-tool-btn" id="lrc-add-line-btn" data-lrc="addLine"></button>
                <button type="button" class="lrc-tool-btn" id="lrc-sort-lines-btn" data-lrc="sortLines"></button>
              </div>
              <div class="lrc-list-toolbar-right">
                <span class="lrc-shift-label" data-lrc="shiftAll"></span>
                <button type="button" class="lrc-shift-btn" data-shift="-500">-500ms</button>
                <button type="button" class="lrc-shift-btn" data-shift="-100">-100ms</button>
                <button type="button" class="lrc-shift-btn" data-shift="100">+100ms</button>
                <button type="button" class="lrc-shift-btn" data-shift="500">+500ms</button>
              </div>
            </div>
            <div class="lrc-lines-scroll" id="lrc-lines-scroll"></div>
          </div>

          <!-- 3. Raw Text / Import Mode -->
          <div id="lrc-section-raw" class="lrc-section">
            <div class="lrc-raw-desc" data-lrc-html="rawHelpHtml"></div>
            <textarea id="lrc-raw-textarea" class="lrc-raw-textarea" data-lrc-ph="rawPh"></textarea>
            <div class="lrc-raw-actions">
              <button type="button" class="lrc-tool-btn lrc-btn-accent" id="lrc-parse-raw-btn" data-lrc="parse"></button>
              <button type="button" class="lrc-tool-btn" id="lrc-load-current-btn" data-lrc="loadCurrent"></button>
            </div>
          </div>
        </div>

        <div class="lrc-editor-footer">
          <div class="lrc-footer-status" id="lrc-footer-status"></div>
          <div class="lrc-footer-actions">
            <button type="button" class="folder-btn" id="lrc-export-file-btn" data-lrc="exportFile"></button>
            <button type="button" class="folder-btn lrc-btn-save" id="lrc-save-library-btn" data-lrc="saveLibrary"></button>
            <button type="button" class="folder-btn" id="lrc-cancel-btn" data-lrc="close"></button>
          </div>
        </div>
      </div>
    `;

    applyLrcTexts(editorModal);
    editorModal.querySelector('#lrc-footer-status').textContent = L('ready');
    editorModal.querySelector('#lrc-player-toggle-play').textContent = L('play');
    document.body.appendChild(editorModal);
    bindEditorEvents();
  }

  function bindEditorEvents() {
    if (!editorModal) return;

    // Close handlers
    const closeBtn = editorModal.querySelector('#lrc-editor-close-btn');
    const cancelBtn = editorModal.querySelector('#lrc-cancel-btn');
    const closeModal = () => {
      if (editorModal) editorModal.hidden = true;
      if (audio && audio.playbackRate !== 1.0) audio.playbackRate = 1.0;
    };
    closeBtn?.addEventListener('click', (e) => {
      e.stopPropagation();
      closeModal();
    });
    cancelBtn?.addEventListener('click', (e) => {
      e.stopPropagation();
      closeModal();
    });

    // Backdrop overlay disina tiklayinca kapat
    editorModal.addEventListener('click', (e) => {
      if (e.target === editorModal) {
        closeModal();
      }
    });

    // Modal penceresi icindeki tiklamalarin disariya sizmasini engelle
    const windowCard = editorModal.querySelector('.lrc-editor-window');
    windowCard?.addEventListener('click', (e) => {
      e.stopPropagation();
    });

    // Mode tab navigation
    editorModal.querySelectorAll('.lrc-mode-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        const mode = btn.getAttribute('data-mode');
        switchMode(mode);
      });
    });

    // Player bar controls
    const togglePlayBtn = editorModal.querySelector('#lrc-player-toggle-play');
    togglePlayBtn?.addEventListener('click', () => {
      if (!audio) return;
      if (audio.paused) {
        audio.play().catch(() => {});
        togglePlayBtn.textContent = L('pause');
      } else {
        audio.pause();
        togglePlayBtn.textContent = L('play');
      }
    });

    editorModal.querySelector('#lrc-player-rewind')?.addEventListener('click', () => {
      if (audio) audio.currentTime = Math.max(0, audio.currentTime - 3);
    });

    editorModal.querySelector('#lrc-player-forward')?.addEventListener('click', () => {
      if (audio) audio.currentTime = Math.min(audio.duration || 0, audio.currentTime + 3);
    });

    // Playback rate buttons
    editorModal.querySelectorAll('.lrc-rate-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        editorModal.querySelectorAll('.lrc-rate-btn').forEach((b) => b.classList.remove('active'));
        btn.classList.add('active');
        const rate = Number(btn.getAttribute('data-rate')) || 1.0;
        if (audio) audio.playbackRate = rate;
      });
    });

    // Time update listener
    if (audio) {
      audio.addEventListener('timeupdate', () => {
        if (editorModal.hidden) return;
        const curTimeEl = editorModal.querySelector('#lrc-player-current-time');
        const durTimeEl = editorModal.querySelector('#lrc-player-duration');
        if (curTimeEl) curTimeEl.textContent = formatTime(audio.currentTime * 1000).replace(/[\[\]]/g, '');
        if (durTimeEl && audio.duration) durTimeEl.textContent = formatDisplaySeconds(audio.duration);
        if (togglePlayBtn) togglePlayBtn.textContent = audio.paused ? L('play') : L('pause');
      });
    }

    // Live Tap Stamp Action
    editorModal.querySelector('#lrc-stamp-btn')?.addEventListener('click', stampCurrentLine);
    editorModal.querySelector('#lrc-tap-undo-btn')?.addEventListener('click', undoPreviousStamp);
    editorModal.querySelector('#lrc-tap-skip-btn')?.addEventListener('click', skipToNextLine);
    editorModal.querySelector('#lrc-tap-restart-btn')?.addEventListener('click', restartTapMode);

    // Global Keydown Handler for Space, Backspace, Tab, Esc
    window.addEventListener('keydown', (e) => {
      if (!editorModal || editorModal.hidden) return;

      if (e.code === 'Escape') {
        e.preventDefault();
        closeModal();
        return;
      }

      // Do not intercept if user is typing in an input or textarea
      const tag = (e.target && e.target.tagName) || '';
      if (tag === 'INPUT' || tag === 'TEXTAREA') return;

      if (e.code === 'Space' && currentMode === 'tap') {
        e.preventDefault();
        stampCurrentLine();
      } else if (e.code === 'Backspace' && currentMode === 'tap') {
        e.preventDefault();
        undoPreviousStamp();
      } else if (e.code === 'Tab' && currentMode === 'tap') {
        e.preventDefault();
        skipToNextLine();
      }
    });

    // Fine-Tune List Toolbar
    editorModal.querySelector('#lrc-add-line-btn')?.addEventListener('click', () => {
      const currentMs = audio ? Math.max(0, Math.round(audio.currentTime * 1000)) : 0;
      lines.push({ startMs: currentMs, text: L('newLine') });
      sortLinesByTime();
      renderListMode();
      renderTapStage();
    });

    editorModal.querySelector('#lrc-sort-lines-btn')?.addEventListener('click', () => {
      sortLinesByTime();
      renderListMode();
      renderTapStage();
      setStatusMessage(L('sorted'));
    });

    // Shift all buttons
    editorModal.querySelectorAll('.lrc-shift-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        const delta = Number(btn.getAttribute('data-shift')) || 0;
        lines.forEach((l) => {
          l.startMs = Math.max(0, Math.round(l.startMs + delta));
        });
        renderListMode();
        renderTapStage();
        setStatusMessage(L('shifted', { d: `${delta > 0 ? '+' : ''}${delta}` }));
      });
    });

    // Raw Mode Actions
    editorModal.querySelector('#lrc-parse-raw-btn')?.addEventListener('click', () => {
      const textarea = editorModal.querySelector('#lrc-raw-textarea');
      const text = textarea ? textarea.value : '';
      parseRawLyrics(text);
      switchMode('tap');
      setStatusMessage(L('prepared', { n: lines.length }));
    });

    editorModal.querySelector('#lrc-load-current-btn')?.addEventListener('click', loadCurrentTrackLyrics);

    // Save and Export Actions
    editorModal.querySelector('#lrc-save-library-btn')?.addEventListener('click', saveToLibrary);
    editorModal.querySelector('#lrc-export-file-btn')?.addEventListener('click', exportToLrcFile);
  }

  function switchMode(mode) {
    currentMode = mode;
    editorModal.querySelectorAll('.lrc-mode-btn').forEach((btn) => {
      btn.classList.toggle('active', btn.getAttribute('data-mode') === mode);
    });
    editorModal.querySelectorAll('.lrc-section').forEach((sec) => {
      sec.classList.toggle('active', sec.id === `lrc-section-${mode}`);
    });

    if (mode === 'tap') {
      renderTapStage();
    } else if (mode === 'list') {
      renderListMode();
    } else if (mode === 'raw') {
      populateRawTextarea();
    }
  }

  // Durum satırı hâlâ "Hazır" ise dil değişince o da çevrilir; diğer iletiler olduğu gibi kalır.
  let statusIsReady = true;
  function setStatusMessage(msg) {
    const el = editorModal?.querySelector('#lrc-footer-status');
    if (el) el.textContent = msg;
    statusIsReady = false;
  }

  function sortLinesByTime() {
    lines.sort((a, b) => (Number(a.startMs) || 0) - (Number(b.startMs) || 0));
  }

  // Tap-to-Sync logic
  function stampCurrentLine() {
    if (!lines.length || currentTapIndex >= lines.length) {
      setStatusMessage(L('allTimed'));
      return;
    }

    const currentMs = audio ? Math.max(0, Math.round(audio.currentTime * 1000)) : 0;
    lines[currentTapIndex].startMs = currentMs;

    // Visual pulse effect
    const activeEl = editorModal.querySelector('#lrc-tap-active-line');
    if (activeEl) {
      activeEl.style.transform = 'scale(1.04)';
      activeEl.style.borderColor = '#4ade80';
      setTimeout(() => {
        if (activeEl) {
          activeEl.style.transform = '';
          activeEl.style.borderColor = '';
        }
      }, 140);
    }

    currentTapIndex++;
    renderTapStage();
    setStatusMessage(L('stamped', { i: currentTapIndex, n: lines.length, t: formatTime(currentMs) }));
  }

  function undoPreviousStamp() {
    if (currentTapIndex > 0) {
      currentTapIndex--;
      renderTapStage();
      setStatusMessage(L('undone', { i: currentTapIndex + 1 }));
    }
  }

  function skipToNextLine() {
    if (currentTapIndex < lines.length - 1) {
      currentTapIndex++;
      renderTapStage();
      setStatusMessage(L('jumped', { i: currentTapIndex + 1 }));
    }
  }

  function restartTapMode() {
    currentTapIndex = 0;
    if (audio) audio.currentTime = 0;
    renderTapStage();
    setStatusMessage(L('restarted'));
  }

  function renderTapStage() {
    if (!editorModal) return;

    const prevEl = editorModal.querySelector('#lrc-tap-prev-line');
    const tagEl = editorModal.querySelector('#lrc-tap-active-tag');
    const textEl = editorModal.querySelector('#lrc-tap-active-text');
    const nextEl = editorModal.querySelector('#lrc-tap-next-line');
    const progText = editorModal.querySelector('#lrc-tap-progress-text');
    const progFill = editorModal.querySelector('#lrc-tap-progress-fill');

    if (!lines.length) {
      if (prevEl) prevEl.textContent = L('noLyrics');
      if (tagEl) tagEl.textContent = '[00:00.00]';
      if (textEl) textEl.textContent = L('addLyricsHint');
      if (nextEl) nextEl.textContent = '';
      if (progText) progText.textContent = L('progress', { i: 0, n: 0, p: L('pct', { n: 0 }) });
      if (progFill) progFill.style.width = '0%';
      return;
    }

    const prev = lines[currentTapIndex - 1];
    const current = lines[currentTapIndex];
    const next = lines[currentTapIndex + 1];

    if (prevEl) prevEl.textContent = prev ? `${formatTime(prev.startMs)} ${prev.text}` : L('songStart');
    if (current) {
      if (tagEl) tagEl.textContent = formatTime(current.startMs);
      if (textEl) textEl.textContent = current.text || L('emptyLine');
    } else {
      if (tagEl) tagEl.textContent = L('done');
      if (textEl) textEl.textContent = L('allDone');
    }
    if (nextEl) nextEl.textContent = next ? `${formatTime(next.startMs)} ${next.text}` : L('songEnd');

    const pct = Math.round((currentTapIndex / lines.length) * 100);
    if (progText) progText.textContent = L('progress', { i: Math.min(currentTapIndex + 1, lines.length), n: lines.length, p: L('pct', { n: pct }) });
    if (progFill) progFill.style.width = `${pct}%`;
  }

  // Fine-Tune List logic
  function renderListMode() {
    const container = editorModal?.querySelector('#lrc-lines-scroll');
    if (!container) return;

    if (!lines.length) {
      container.innerHTML = `<div style="padding: 24px; text-align: center; color: #8b949e;">${escAttr(L('noLinesYet'))}</div>`;
      return;
    }

    container.innerHTML = lines.map((line, idx) => `
      <div class="lrc-row-item" data-idx="${idx}">
        <span class="lrc-row-idx">${idx + 1}</span>
        <span class="lrc-row-time">${formatTime(line.startMs).replace(/[\[\]]/g, '')}</span>
        <div class="lrc-row-steppers">
          <button type="button" class="lrc-step-btn" data-step="-500">-0.5s</button>
          <button type="button" class="lrc-step-btn" data-step="-100">-0.1s</button>
          <button type="button" class="lrc-step-btn" data-step="100">+0.1s</button>
          <button type="button" class="lrc-step-btn" data-step="500">+0.5s</button>
        </div>
        <button type="button" class="lrc-row-listen-btn" title="${escAttr(L('listenTitle'))}">${escAttr(L('listen'))}</button>
        <input type="text" class="lrc-row-text-input" value="${escAttr(line.text || '')}" />
        <button type="button" class="lrc-row-del-btn" title="${escAttr(L('deleteLine'))}"><svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg></button>
      </div>
    `).join('');

    // Bind row events
    container.querySelectorAll('.lrc-row-item').forEach((row) => {
      const idx = Number(row.getAttribute('data-idx'));

      // Steppers
      row.querySelectorAll('.lrc-step-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          const step = Number(btn.getAttribute('data-step')) || 0;
          lines[idx].startMs = Math.max(0, Math.round((Number(lines[idx].startMs) || 0) + step));
          const timeSpan = row.querySelector('.lrc-row-time');
          if (timeSpan) timeSpan.textContent = formatTime(lines[idx].startMs).replace(/[\[\]]/g, '');
          renderTapStage();
        });
      });

      // Listen button
      row.querySelector('.lrc-row-listen-btn')?.addEventListener('click', () => {
        if (audio) {
          audio.currentTime = Math.max(0, (Number(lines[idx].startMs) || 0) / 1000);
          audio.play().catch(() => {});
        }
      });

      // Text input edit
      row.querySelector('.lrc-row-text-input')?.addEventListener('input', (e) => {
        lines[idx].text = e.target.value;
        renderTapStage();
      });

      // Delete button
      row.querySelector('.lrc-row-del-btn')?.addEventListener('click', () => {
        lines.splice(idx, 1);
        renderListMode();
        renderTapStage();
      });
    });
  }

  // Raw text parsing logic
  function parseRawLyrics(rawText) {
    if (!rawText || !rawText.trim()) return;

    const parsed = [];
    const LRC_TAG_RE = /\[(\d{2}):(\d{2})(?:[.:](\d{2,3}))?\](.*)/;

    const rawLines = rawText.split(/\r?\n/);
    let hasTags = false;

    for (const line of rawLines) {
      const trimmed = line.trim();
      if (!trimmed) continue;
      const match = trimmed.match(LRC_TAG_RE);
      if (match) {
        hasTags = true;
        const [, mm, ss, frac, text] = match;
        let ms = parseInt(mm, 10) * 60000 + parseInt(ss, 10) * 1000;
        if (frac) ms += parseInt(frac.padEnd(3, '0').slice(0, 3), 10);
        parsed.push({ startMs: ms, text: text.trim() });
      } else {
        // Plain text line
        parsed.push({ startMs: 0, text: trimmed });
      }
    }

    if (parsed.length) {
      lines = parsed;
      currentTapIndex = 0;
      if (hasTags) sortLinesByTime();
    }
  }

  function populateRawTextarea() {
    const textarea = editorModal?.querySelector('#lrc-raw-textarea');
    if (!textarea) return;
    if (lines.length) {
      textarea.value = lines.map((l) => `${formatTime(l.startMs)}${l.text || ''}`).join('\n');
    }
  }

  async function loadCurrentTrackLyrics() {
    if (!currentTrack?.id) {
      setStatusMessage(L('noActiveTrack'));
      return;
    }

    try {
      setStatusMessage(L('loading'));
      let fetched = null;
      if (window.__neptuneGetCurrentLyrics) {
        fetched = window.__neptuneGetCurrentLyrics();
      }
      if (!fetched || !fetched.length) {
        fetched = await window.neptune.getEditableLyrics(currentTrack.id);
      }

      if (fetched && Array.isArray(fetched) && fetched.length) {
        lines = fetched.map((l) => ({ startMs: Number(l.startMs) || 0, text: String(l.text || '').trim() }));
        sortLinesByTime();
        currentTapIndex = 0;
        renderTapStage();
        renderListMode();
        populateRawTextarea();
        setStatusMessage(L('loaded', { n: lines.length }));
      } else {
        lines = [];
        currentTapIndex = 0;
        renderTapStage();
        renderListMode();
        populateRawTextarea();
        setStatusMessage(L('noSaved'));
      }
    } catch (e) {
      setStatusMessage(L('loadError', { msg: e?.message || e }));
    }
  }

  async function saveToLibrary() {
    if (!currentTrack?.id) {
      setStatusMessage(L('needTrack'));
      return;
    }

    try {
      sortLinesByTime();
      await window.neptune.saveEditableLyrics(currentTrack.id, lines);

      // Instant update to playing UI and lyrics screen
      if (window.__neptuneSetCurrentLyrics) {
        window.__neptuneSetCurrentLyrics(lines);
      }

      setStatusMessage(L('savedLib'));
    } catch (e) {
      setStatusMessage(L('saveError', { msg: e?.message || e }));
    }
  }

  async function exportToLrcFile() {
    if (!lines.length) {
      setStatusMessage(L('nothingToExport'));
      return;
    }

    try {
      sortLinesByTime();
      const metadata = {
        title: currentTrack?.title || L('unknown'),
        artist: currentTrack?.artist || L('unknown')
      };

      const savedPath = await window.neptune.exportLrcFile(null, lines, metadata);
      if (savedPath) {
        setStatusMessage(L('exported', { path: savedPath }));
      }
    } catch (e) {
      setStatusMessage(L('exportError', { msg: e?.message || e }));
    }
  }

  // Public opening function with re-entrancy guard
  let isOpening = false;
  async function openLyricsEditor(track, initialLines) {
    if (isOpening) return;
    if (editorModal && !editorModal.hidden) return;
    isOpening = true;

    try {
      initEditorModal();
      if (!editorModal) return;

      currentTrack = track || (window.__neptuneGetCurrentTrack?.() || window.__neptuneCurrentTrack) || {
        id: 'custom',
        title: L('nowPlaying'),
        artist: 'Neptune'
      };

      const titleEl = editorModal.querySelector('#lrc-editor-track-title');
      const artistEl = editorModal.querySelector('#lrc-editor-track-artist');
      if (titleEl) titleEl.textContent = currentTrack.title || L('unknownTrack');
      if (artistEl) artistEl.textContent = currentTrack.artist || L('unknownArtist');

      // Önceki oturumdan kalan "kaydedildi" gibi iletiler yeni açılışta görünmesin.
      setStatusMessage(L('ready'));
      statusIsReady = true;

      if (initialLines && Array.isArray(initialLines) && initialLines.length) {
        lines = initialLines.map((l) => ({ startMs: Number(l.startMs) || 0, text: String(l.text || '').trim() }));
        sortLinesByTime();
        currentTapIndex = 0;
      } else {
        await loadCurrentTrackLyrics();
      }

      renderTapStage();
      switchMode('tap');
      editorModal.hidden = false;
    } catch (err) {
      console.error('LRC editor acilamadi:', err);
    } finally {
      isOpening = false;
    }
  }

  window.__neptuneOpenLyricsEditor = openLyricsEditor;

  // Tekil olay delegasyonu (Event Delegation) - Asla dinleyici birikmesi veya kilitlenme yapmaz
  document.addEventListener('click', (e) => {
    const trigger = e.target.closest('#lyrics-sync-editor-btn, #lyrics-tools-editor-btn, #open-lrc-studio-btn');
    if (trigger) {
      e.preventDefault();
      openLyricsEditor();
    }
  });

  // Beta Center legacy kart destegi (tek seferlik olusturma)
  function ensureBetaCard() {
    const grid = document.querySelector('#view-beta-center .beta-grid');
    if (grid && !document.getElementById('lyrics-editor-card')) {
      const card = document.createElement('div');
      card.id = 'lyrics-editor-card';
      card.className = 'beta-card';
      card.innerHTML = `
        <h3 data-lrc="cardTitle"></h3>
        <p data-lrc="cardDesc"></p>
        <div class="beta-actions">
          <button type="button" class="folder-btn" id="open-lrc-studio-btn" data-lrc="openStudio"></button>
        </div>
      `;
      applyLrcTexts(card);
      grid.appendChild(card);
    }
  }

  window.addEventListener('neptune:language-changed', () => {
    applyLrcTexts(document.getElementById('lyrics-editor-card'));
    if (!editorModal) return;
    const status = editorModal.querySelector('#lrc-footer-status');
    const keepStatus = status?.textContent;
    applyLrcTexts(editorModal);
    if (currentTrack) {
      const titleEl = editorModal.querySelector('#lrc-editor-track-title');
      const artistEl = editorModal.querySelector('#lrc-editor-track-artist');
      if (titleEl) titleEl.textContent = currentTrack.title || L('unknownTrack');
      if (artistEl) artistEl.textContent = currentTrack.artist || L('unknownArtist');
    }
    if (status) status.textContent = statusIsReady || !keepStatus ? L('ready') : keepStatus;
    const playBtn = editorModal.querySelector('#lrc-player-toggle-play');
    if (playBtn) playBtn.textContent = audio && !audio.paused ? L('pause') : L('play');
    renderTapStage();
    if (currentMode === 'list') renderListMode();
  });

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', ensureBetaCard);
  } else {
    ensureBetaCard();
  }
})();
