'use strict';

/**
 * Neptune Music - Windows medya denetimi
 *
 * WebView2, sayfanın Media Session bilgisini Windows'un medya denetimine (SMTC) iletir: ses açılır
 * penceresindeki ve kilit ekranındaki şarkı kartı, klavye ve kulaklık medya tuşları. Bilgi verilmezse
 * Windows yalnızca pencere başlığını ("Neptune Music") gösterir. Bu betik çalan şarkının adını,
 * sanatçısını ve kapağını oynatıcı çubuğundan okuyup iletir; Windows'tan gelen komutları oynatıcının
 * kendi düğmelerine bağlar, böylece kuyruk, karışık çalma ve geçiş efektleri aynı şekilde çalışır.
 */
(function () {
  const win = window;
  const doc = win.document;
  const session = win.navigator?.mediaSession;
  if (!session || typeof win.MediaMetadata !== 'function' || win.__neptuneMediaSession) return;

  const EMPTY_TITLES = new Set(['', '—', '-', 'Çalan şarkı yok', 'No track playing']);
  let lastKey = '';
  let pending = false;

  const byId = (id) => doc.getElementById(id);
  const audio = () => byId('audio-el');
  const text = (id) => (byId(id)?.textContent || '').replace(/\s+/g, ' ').trim();

  /** Kapak yalnızca gerçek bir görselse iletilir; yer tutucu SVG ve boş adres gönderilmez. */
  function coverUrl() {
    const img = byId('player-cover');
    const src = img?.currentSrc || img?.src || '';
    if (!src || src.startsWith('data:image/svg') || src === win.location.href) return '';
    return src;
  }

  function readTrack() {
    const title = text('player-title');
    if (EMPTY_TITLES.has(title)) return null;
    const artist = text('player-artist');
    return { title, artist: EMPTY_TITLES.has(artist) ? '' : artist, cover: coverUrl() };
  }

  function updateMetadata() {
    pending = false;
    const track = readTrack();
    const key = track ? `${track.title}\n${track.artist}\n${track.cover}` : '';
    if (key === lastKey) return;
    lastKey = key;
    if (!track) {
      session.metadata = null;
      return;
    }
    const artwork = track.cover ? [{ src: track.cover, sizes: '512x512' }] : [];
    session.metadata = new win.MediaMetadata({ title: track.title, artist: track.artist, album: 'Neptune Music', artwork });
    updatePosition();
  }

  function scheduleMetadata() {
    if (pending) return;
    pending = true;
    win.queueMicrotask(updateMetadata);
  }

  function updatePlaybackState() {
    const el = audio();
    if (!el || !el.src) {
      session.playbackState = 'none';
      return;
    }
    session.playbackState = el.paused ? 'paused' : 'playing';
  }

  /** Windows 11 kartındaki zaman çizelgesi; süre bilinmiyorsa (canlı yayın) temizlenir. */
  function updatePosition() {
    if (typeof session.setPositionState !== 'function') return;
    const el = audio();
    try {
      if (!el || !Number.isFinite(el.duration) || el.duration <= 0) {
        session.setPositionState();
        return;
      }
      session.setPositionState({
        duration: el.duration,
        playbackRate: el.playbackRate > 0 ? el.playbackRate : 1,
        position: Math.min(Math.max(el.currentTime || 0, 0), el.duration)
      });
    } catch (error) {
      console.warn('[media-session] konum bildirilemedi:', error?.message || error);
    }
  }

  function press(id) {
    const button = byId(id);
    if (button && !button.disabled) button.click();
  }

  function setAction(action, handler) {
    try {
      session.setActionHandler(action, handler);
    } catch {
      // Bu WebView2 sürümü eylemi desteklemiyor.
    }
  }

  setAction('play', () => { if (audio()?.paused) press('play-btn'); });
  setAction('pause', () => { if (audio() && !audio().paused) press('play-btn'); });
  setAction('stop', () => { if (audio() && !audio().paused) press('play-btn'); });
  setAction('nexttrack', () => press('next-btn'));
  setAction('previoustrack', () => press('prev-btn'));
  setAction('seekto', (details) => {
    const el = audio();
    if (!el || !Number.isFinite(details?.seekTime)) return;
    if (details.fastSeek && typeof el.fastSeek === 'function') el.fastSeek(details.seekTime);
    else el.currentTime = details.seekTime;
    updatePosition();
  });

  function attach() {
    const el = audio();
    if (el) {
      for (const type of ['play', 'playing', 'pause', 'emptied', 'ended']) el.addEventListener(type, updatePlaybackState);
      for (const type of ['loadedmetadata', 'durationchange', 'ratechange', 'seeked']) el.addEventListener(type, updatePosition);
      el.addEventListener('loadedmetadata', scheduleMetadata);
    }
    const observer = new MutationObserver(scheduleMetadata);
    for (const id of ['player-title', 'player-artist']) {
      const node = byId(id);
      if (node) observer.observe(node, { childList: true, characterData: true, subtree: true });
    }
    const cover = byId('player-cover');
    if (cover) {
      observer.observe(cover, { attributes: true, attributeFilter: ['src'] });
      cover.addEventListener('load', scheduleMetadata);
    }
    updateMetadata();
    updatePlaybackState();
  }

  win.__neptuneMediaSession = Object.freeze({
    refresh: () => { lastKey = ''; updateMetadata(); updatePlaybackState(); },
    state: () => ({ metadata: session.metadata ? { title: session.metadata.title, artist: session.metadata.artist, artwork: session.metadata.artwork.length } : null, playbackState: session.playbackState })
  });

  if (doc.readyState === 'loading') doc.addEventListener('DOMContentLoaded', attach, { once: true });
  else attach();
})();
