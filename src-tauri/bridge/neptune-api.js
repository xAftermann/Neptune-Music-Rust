function operationName(channel = '') {
  const name = String(channel).toLowerCase();
  if (/spotify/.test(name)) return 'Spotify çalma listesi';
  if (/playlists:importfromyoutube|playlists:searchyoutube/.test(name)) return 'YouTube çalma listesi';
  if (/recommendations|sounds:discover|search:all|radio:/.test(name)) return 'Şarkı arama';
  if (/track:streamrecommendation/.test(name)) return 'Önerilen şarkıyı oynatma';
  if (/track:add|track:ensurevideo|download/.test(name)) return 'Şarkı indirme';
  if (/backup:import/.test(name)) return 'Yedekten geri yükleme';
  if (/backup:export/.test(name)) return 'Yedekleme';
  if (/updater:/.test(name)) return 'Güncelleme işlemi';
  if (/ytdlp:/.test(name)) return 'yt-dlp güncellemesi';
  if (/track:preparecompatible|track:make8d/.test(name)) return 'Ses işleme';
  if (/rhythm:/.test(name)) return 'Ritim analizi';
  if (/ai:|lyrics:|translate/.test(name)) return 'AI veya şarkı sözü işlemi';
  if (/discord/.test(name)) return 'Discord bağlantısı';
  if (/api:|yerel api/.test(name)) return 'Yerel API';
  if (/sharecenter/.test(name)) return 'Paylaşım Merkezi';
  if (/playlist/.test(name)) return 'Çalma listesi işlemi';
  if (/library|track:/.test(name)) return 'Şarkı işlemi';
  if (/mediasandbox/.test(name)) return 'Mini Medya Sandbox';
  if (/settings|theme|background/.test(name)) return 'Ayar işlemi';
  return 'İşlem';
}

function cleanMessage(error) {
  let message = String(error?.message || error || '').trim();
  message = message.replace(/^Error invoking remote method ['"][^'"]+['"]:\s*/i, '');
  for (let i = 0; i < 3; i++) message = message.replace(/^(?:Error|TypeError|RangeError|NotSupportedError):\s*/i, '');
  return message;
}

function toUserMessage(channel, error) {
  const message = cleanMessage(error);
  const context = operationName(channel);
  const spotify = /spotify/i.test(`${channel} ${message}`);
  const youtube = /youtube|youtu\.be|yt-dlp|track:add|track:streamrecommendation/i.test(`${channel} ${message}`);

  if (/couldn.t find any data in embed page|couldn.t find scripts to get the data|data doesn.t seem to be of the right shape/i.test(message)) {
    if (/playlists:importfromspotify/i.test(channel)) {
      return 'Spotify listesi okunamadı. Linki Spotify’dan yeniden kopyalayıp tarayıcıda açıldığını kontrol et. Liste gizli, özel veya kaldırılmış olabilir; herkese açıksa Spotify sayfası değişmiş olabilir. Biraz sonra yeniden dene.';
    }
    return 'Spotify bağlantısı okunamadı. Linki Spotify’dan yeniden kopyalayıp tarayıcıda açıldığını kontrol et. İçerik özel veya kaldırılmış olabilir; herkese açıksa biraz sonra yeniden dene.';
  }
  if (/spotify çalma listesi\/albüm linki değil|couldn.t parse .* as valid url/i.test(message)) {
    return 'Bu bağlantı geçerli bir Spotify çalma listesi veya albüm linki gibi görünmüyor. Spotify’da Paylaş → Bağlantıyı kopyala seçeneğiyle yeniden alıp dene.';
  }
  if (/\bEADDRINUSE\b/i.test(message)) {
    return 'Yerel API portu başka bir uygulama tarafından kullanımda. Ayarlar → Yerel API bölümünde farklı bir port seçip yeniden dene.';
  }
  if (/\b(?:ENOSPC|no space left on device|disk full)\b/i.test(message)) {
    return `${context} tamamlanamadı: diskte boş alan kalmadı. Müzik veya yedek klasöründe yer açıp yeniden dene.`;
  }
  if (/\b(?:EACCES|EPERM|permission denied|access is denied)\b/i.test(message)) {
    return `${context} için dosya erişim izni yok. Hedef klasörün yazılabilir olduğundan emin ol; gerekirse başka bir klasör seçip yeniden dene.`;
  }
  if (/\b(?:ffmpeg|yt-dlp)(?:\.exe)?\b.{0,45}(?:not found|missing|bulunamadı)|(?:not found|missing|bulunamadı).{0,45}\b(?:ffmpeg|yt-dlp)\b/i.test(message)) {
    return 'Medya işleme bileşeni eksik görünüyor. Neptune Music kurulumunu yeniden çalıştırıp tekrar dene.';
  }
  if (/\b(?:429|too many requests|rate limit|rate-limit)\b/i.test(message)) {
    return `${context} için servis kısa sürede çok fazla isteği sınırladı. Birkaç dakika bekleyip yeniden dene.`;
  }
  if (/\b(?:500|502|503|504|service unavailable|bad gateway|gateway timeout)\b/i.test(message)) {
    return `${context} için servis geçici olarak yanıt vermiyor. Biraz sonra yeniden dene.`;
  }
  if (/\b(?:401|403|forbidden|unauthorized)\b/i.test(message)) {
    if (spotify) return 'Spotify içeriğine erişim reddedildi. Linkin herkese açık olduğundan ve tarayıcıda açıldığından emin ol; özel veya bölge kısıtlı içerikler aktarılamayabilir.';
    if (youtube) return 'YouTube kaynağına erişim reddedildi. Video silinmiş, özel, yaş veya bölge kısıtlı olabilir; başka bir bağlantı dene.';
    return `${context} için erişim reddedildi. Gerekli izni ve bağlantıyı kontrol edip yeniden dene.`;
  }
  if (/\b(?:404|not found|video unavailable)\b/i.test(message)) {
    if (spotify) return 'Spotify bağlantısındaki liste veya albüm bulunamadı. Linki yeniden kopyala; içerik kaldırılmış veya erişime kapatılmış olabilir.';
    if (youtube) return 'YouTube videosu bulunamadı. Kaldırılmış veya gizlenmiş olabilir; başka bir sonuç seç.';
  }
  if (/\b(?:CERT_|SELF_SIGNED_CERT|certificate|TLS|SSL)\b/i.test(message)) {
    return `${context} için güvenli bağlantı kurulamadı. Bilgisayarın tarih ve saatini, VPN/proxy veya güvenlik yazılımını kontrol edip yeniden dene.`;
  }
  if (/\b(?:ENOTFOUND|EAI_AGAIN|ETIMEDOUT|ECONNRESET|ECONNREFUSED|network|fetch failed|internet bağlantısı)\b/i.test(message)) {
    return `${context} sırasında bağlantı kurulamadı. İnternet bağlantını kontrol et; Spotify veya YouTube geçici olarak yanıt vermiyorsa biraz sonra yeniden dene.`;
  }
  if (/\b(?:MEDIA_ERR_SRC_NOT_SUPPORTED|no supported sources|unsupported (?:audio|format)|desteklenmeyen (?:ses|biçim|format))\b/i.test(message)) {
    return 'Bu ses biçimi oynatıcı tarafından desteklenmiyor. Şarkıyı yeniden indir veya Ses Format Çevirici ile MP3/M4A biçimine dönüştürüp dene.';
  }
  if (/\b(?:ENOENT|no such file or directory)\b/i.test(message)) {
    return `${context} için gereken dosya bulunamadı. Dosya taşındıysa müzik klasörünü yeniden bağla; kurulum dosyası eksikse Neptune Music’i yeniden yükle.`;
  }
  if (/\b(?:invalid json|unexpected token|json parse|geçersiz yedek)\b/i.test(message) && /backup|yedek/i.test(channel)) {
    return 'Yedek dosyası okunamadı. Neptune Music ile oluşturulmuş sağlam bir yedek dosyası seçip yeniden dene.';
  }
  if (/model|whisper|transformers|tensor|onnx|deserialize|out of bounds/i.test(message) && /ai:|lyrics:|model|rhythm:/i.test(channel)) {
    return 'AI modeli hazırlanamadı veya indirme dosyası tamamlanamadı. İnternet bağlantını ve boş disk alanını kontrol et; modelin ilk indirmesi tamamlanmadıysa yeniden dene.';
  }
  if (/discord/i.test(`${channel} ${message}`)) {
    return 'Discord bağlantısı kurulamadı. Discord’un açık olduğundan ve oyun etkinliği izninin etkin olduğundan emin olup yeniden dene.';
  }

  // Mevcut, anlaşılır uygulama doğrulamalarını değiştirmeyelim.
  if (message.length <= 240 && /[çğıöşü]|\b(?:sadece|bu|şarkı|çalma|liste|lütfen|dosya|ses|video|yedek|bağlantı|işlem|müzik)\b/i.test(message) && !/TypeError|Exception|stack|https?:\/\/|[A-Z]:\\/i.test(message)) {
    return message;
  }
  return `${context} tamamlanamadı. Bir kez daha dene; sorun sürerse Hata Bildirimi bölümündeki teknik ayrıntıyı paylaş.`;
}


// Tauri komutları eşzamanlı çalıştığı için art arda gönderilen yazımlar sırasız işlenebiliyordu:
// arka plan oklarına hızlı tıklayınca ekrandaki seçimle kaydedilen ayar farklı kalıyordu. Bu
// kanallardaki çağrılar bir öncekinin bitmesini bekler; böylece son gönderilen değer kalıcı olur.
const ORDERED_CHANNELS = new Set(['settings:set', 'plugins:setSettings', 'playbackSpeed:setTrack']);
const orderedTails = new Map();
function invokeInOrder(channel, args) {
  if (!ORDERED_CHANNELS.has(channel)) return rawIpcRenderer.invoke(channel, ...args);
  const run = () => rawIpcRenderer.invoke(channel, ...args);
  const previous = orderedTails.get(channel) || Promise.resolve();
  const current = previous.then(run, run);
  const tail = current.catch(() => {});
  orderedTails.set(channel, tail);
  tail.then(() => { if (orderedTails.get(channel) === tail) orderedTails.delete(channel); });
  return current;
}

const ipcRenderer = {
  async invoke(channel, ...args) {
    try {
      return await invokeInOrder(channel, args);
    } catch (error) {
      const friendly = new Error(toUserMessage(channel, error));
      friendly.technicalMessage = String(error?.message || error);
      throw friendly;
    }
  },
  on: (...args) => rawIpcRenderer.on(...args),
  removeListener: (...args) => rawIpcRenderer.removeListener(...args),
  send: (...args) => rawIpcRenderer.send(...args)
};

function presentDownloadTask(task) {
  return task?.error ? { ...task, error: toUserMessage('track:add', task.error) } : task;
}

function toFileUrl(filePath) {
  if (/^https?:\/\//i.test(filePath) || String(filePath).startsWith(MEDIA_PREFIX)) return filePath;
  return MEDIA_PREFIX + encodeURIComponent(filePath);
}

function getRecommendationsWithTimeout(excludeVideoIds) {
  let timer;
  return Promise.race([
    ipcRenderer.invoke('recommendations:get', excludeVideoIds),
    new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error('Öneriler zamanında yüklenemedi. İnternet bağlantını kontrol edip Yenile’ye bas.')), 50_000);
    })
  ]).finally(() => clearTimeout(timer));
}

const neptuneApi = {
  getLibrary: () => ipcRenderer.invoke('library:getAll'),
  getTrackQualityInfo: (id) => ipcRenderer.invoke('track:qualityInfo', id),
  getOfflineArchiveStatus: () => ipcRenderer.invoke('offline:getStatus'),
  setOfflinePlaylistPinned: (id, pinned) => ipcRenderer.invoke('offline:setPinned', id, pinned),
  setOfflineArchiveOptions: (options) => ipcRenderer.invoke('offline:setOptions', options),
  repairOfflineArchive: () => ipcRenderer.invoke('offline:repair'),
  setRecommendationFeedback: (action, title, artist) => ipcRenderer.invoke('recommendations:feedback', { action, title, artist }),
  scanLibrary: () => ipcRenderer.invoke('library:maintenanceScan'),
  updateTrackMetadata: (id, patch) => ipcRenderer.invoke('library:updateMetadata', { id, patch }),
  mergeDuplicateTracks: (keepId, removeIds) => ipcRenderer.invoke('library:mergeDuplicates', { keepId, removeIds }),
  relinkLibraryFolder: () => ipcRenderer.invoke('library:relinkFolder'),
  getDiagnostics: () => ipcRenderer.invoke('diagnostics:get'),
  exportDiagnostics: () => ipcRenderer.invoke('diagnostics:export'),
  preloadAiModels: (models, modelName) => ipcRenderer.invoke('ai:preload', { models, modelName }),
  deleteAiModel: (key) => ipcRenderer.invoke('ai:deleteModel', key),
  listGpus: () => ipcRenderer.invoke('gpu:list'),
  getGpuChoice: () => ipcRenderer.invoke('gpu:getChoice'),
  setGpuChoice: ({ deviceId, name }) => ipcRenderer.invoke('gpu:setChoice', { deviceId, name }),
  exportTheme: () => ipcRenderer.invoke('theme:export'),
  importTheme: () => ipcRenderer.invoke('theme:import'),
  onAiModelProgress: (callback) => { const listener = (_event, data) => callback(data); ipcRenderer.on('ai:modelProgress', listener); return () => ipcRenderer.removeListener('ai:modelProgress', listener); },
  addExistingTrackToLibrary: (track) => ipcRenderer.invoke('library:addExisting', track),
  addTrack: (url) => ipcRenderer.invoke('track:add', url),
  streamRecommendation: (item) => ipcRenderer.invoke('track:streamRecommendation', item),
  onStreamDownloaded: (callback) => {
    const listener = (_event, data) => callback(data);
    ipcRenderer.on('track:streamDownloaded', listener);
    return () => ipcRenderer.removeListener('track:streamDownloaded', listener);
  },
  ensureTrackVideo: (id) => ipcRenderer.invoke('track:ensureVideo', id),
  addTrackBySearch: (title, artist) => ipcRenderer.invoke('track:addBySearch', { title, artist }),
  make8D: (id) => ipcRenderer.invoke('track:make8D', id),
  removeTrack: (id) => ipcRenderer.invoke('track:remove', id),
  openMusicFolder: () => ipcRenderer.invoke('shell:openMusicFolder'),
  openDiscordInvite: () => ipcRenderer.invoke('shell:openDiscordInvite'),
  cleanTitle: (title) => ipcRenderer.invoke('track:cleanTitle', title),
  getSettings: () => ipcRenderer.invoke('settings:get'),
  setSettings: (patch) => ipcRenderer.invoke('settings:set', patch),
  saveSettings: (patch) => ipcRenderer.invoke('settings:set', patch),
  getTrackPlaybackRate: (trackId) => ipcRenderer.invoke('playbackSpeed:getTrack', trackId),
  setTrackPlaybackRate: (trackId, rate) => ipcRenderer.invoke('playbackSpeed:setTrack', { trackId, rate }),
  recommendTrackPlaybackRate: (track) => ipcRenderer.invoke('playbackSpeed:recommend', track),
  getRecommendations: (excludeVideoIds = []) => getRecommendationsWithTimeout(excludeVideoIds),
  discoverSounds: (query) => ipcRenderer.invoke('sounds:discover', query),
  searchAll: (query) => ipcRenderer.invoke('search:all', query),
  getSongRadio: (title, artist) => ipcRenderer.invoke('radio:get', { title, artist }),
  discordNowPlaying: (info) => ipcRenderer.send('discord:now-playing', info),
  discordProgress: (currentTime) => ipcRenderer.send('discord:progress', currentTime),
  discordCleared: () => ipcRenderer.send('discord:cleared'),
  getPlaylists: () => ipcRenderer.invoke('playlists:getAll'),
  getSmartPlaylists: () => ipcRenderer.invoke('smartPlaylists:get'),
  saveSmartPlaylistRule: (rule) => ipcRenderer.invoke('smartPlaylists:saveRule', rule),
  removeSmartPlaylistRule: (id) => ipcRenderer.invoke('smartPlaylists:removeRule', id),
  createPlaylist: (name) => ipcRenderer.invoke('playlists:create', name),
  renamePlaylist: (id, name) => ipcRenderer.invoke('playlists:rename', { id, name }),
  removePlaylist: (id) => ipcRenderer.invoke('playlists:remove', id),
  addTrackToPlaylist: (id, track) => ipcRenderer.invoke('playlists:addTrack', { id, track }),
  removeTrackFromPlaylist: (id, trackId) => ipcRenderer.invoke('playlists:removeTrack', { id, trackId }),
  reorderPlaylistTracks: (id, trackIds) => ipcRenderer.invoke('playlists:reorder', { id, trackIds }),
  setPlaylistCover: (id) => ipcRenderer.invoke('playlists:setCover', id),
  importPlaylistFromSpotify: (url) => ipcRenderer.invoke('playlists:importFromSpotify', url),
  searchYoutubePlaylists: (query) => ipcRenderer.invoke('playlists:searchYoutube', query),
  importPlaylistFromYoutube: (playlistId) => ipcRenderer.invoke('playlists:importFromYoutube', playlistId),
  previewPlaylistSync: (id) => ipcRenderer.invoke('playlists:syncPreview', id),
  linkPlaylistSource: (id, url) => ipcRenderer.invoke('playlists:linkSource', id, url),
  applyPlaylistSync: (id, removeIds) => ipcRenderer.invoke('playlists:syncApply', id, removeIds),
  shareCenterGenerateCode: (playlistId, options) => ipcRenderer.invoke('shareCenter:generateCode', playlistId, options),
  shareCenterGenerateTrackCode: (trackInput, options) => ipcRenderer.invoke('shareCenter:generateTrackCode', trackInput, options),
  shareCenterParseCode: (code) => ipcRenderer.invoke('shareCenter:parseCode', code),
  shareCenterImportCode: (code, options) => ipcRenderer.invoke('shareCenter:importCode', code, options),
  shareCenterFormatSocial: (code) => ipcRenderer.invoke('shareCenter:formatSocial', code),
  shareCenterExportFile: (code) => ipcRenderer.invoke('shareCenter:exportFile', code),
  shareCenterImportFileDialog: () => ipcRenderer.invoke('shareCenter:importFileDialog'),
  discordAuthGetProfile: () => ipcRenderer.invoke('discordAuth:getProfile'),
  discordAuthLoginOAuth: () => ipcRenderer.invoke('discordAuth:loginOAuth'),
  discordAuthGetOAuthInfo: () => ipcRenderer.invoke('discordAuth:getOAuthInfo'),
  discordAuthOpenInvite: () => ipcRenderer.invoke('discordAuth:openInvite'),
  discordAuthLoginRpc: () => ipcRenderer.invoke('discordAuth:loginRpc'),
  discordAuthLogout: () => ipcRenderer.invoke('discordAuth:logout'),
  discordAuthUpdateCustomBio: (bio) => ipcRenderer.invoke('discordAuth:updateCustomBio', bio),
  discordAuthUpdateCustomStatus: (statusText) => ipcRenderer.invoke('discordAuth:updateCustomStatus', statusText),
  discordAuthUpdateCustomPronouns: (pronounsText) => ipcRenderer.invoke('discordAuth:updateCustomPronouns', pronounsText),
  onDiscordAuthChanged: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('discordAuth:changed', listener);
    return () => ipcRenderer.removeListener('discordAuth:changed', listener);
  },
  setCustomBackground: () => ipcRenderer.invoke('background:setCustom'),
  resetBackground: () => ipcRenderer.invoke('background:reset'),
  getBackgroundVideoUrl: (idOrName) => ipcRenderer.invoke('backgrounds:getVideoUrl', idOrName),
  getAllBackgroundVideoUrls: () => ipcRenderer.invoke('backgrounds:getAllVideoUrls'),
  getBackgroundVideoStatus: () => ipcRenderer.invoke('backgrounds:getStatus'),
  syncBackgroundVideos: () => ipcRenderer.invoke('backgrounds:syncNow'),
  onBackgroundVideoReady: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('backgrounds:videoReady', listener);
    return () => ipcRenderer.removeListener('backgrounds:videoReady', listener);
  },
  resetAppearance: () => ipcRenderer.invoke('settings:resetAppearance'),
  exportBackup: () => ipcRenderer.invoke('backup:export'),
  importBackup: () => ipcRenderer.invoke('backup:import'),
  checkForUpdates: (opts) => ipcRenderer.invoke('updater:check', opts),
  downloadUpdate: () => ipcRenderer.invoke('updater:download'),
  installUpdate: () => ipcRenderer.invoke('updater:install'),
  getUpdateStatus: () => ipcRenderer.invoke('updater:getStatus'),
  onUpdateStatus: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('updater:status', listener);
    return () => ipcRenderer.removeListener('updater:status', listener);
  },
  onUpdateProgress: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('updater:progress', listener);
    return () => ipcRenderer.removeListener('updater:progress', listener);
  },
  getYtDlpStatus: () => ipcRenderer.invoke('ytdlp:getStatus'),
  checkYtDlpUpdate: () => ipcRenderer.invoke('ytdlp:check'),
  onYtDlpStatus: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('ytdlp:status', listener);
    return () => ipcRenderer.removeListener('ytdlp:status', listener);
  },
  onPlaylistImportProgress: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('playlist:import-progress', listener);
    return () => ipcRenderer.removeListener('playlist:import-progress', listener);
  },
  onDownloadProgress: (callback) => {
    const listener = (event, data) => callback(presentDownloadTask(data));
    ipcRenderer.on('download:progress', listener);
    return () => ipcRenderer.removeListener('download:progress', listener);
  },
  getDownloads: async () => (await ipcRenderer.invoke('downloads:get')).map(presentDownloadTask),
  getStorageUsage: () => ipcRenderer.invoke('storage:getUsage'),
  getWatchedFolder: () => ipcRenderer.invoke('library:watchedFolderGet'),
  chooseWatchedFolder: () => ipcRenderer.invoke('library:watchedFolderChoose'),
  stopWatchedFolder: () => ipcRenderer.invoke('library:watchedFolderStop'),
  pauseDownload: (id) => ipcRenderer.invoke('downloads:pause', id),
  cancelDownload: (id) => ipcRenderer.invoke('downloads:cancel', id),
  retryDownload: (id) => ipcRenderer.invoke('downloads:retry', id),
  onLibraryChanged: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('library:changed', listener);
    return () => ipcRenderer.removeListener('library:changed', listener);
  },
  onPlaylistsChanged: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('playlists:changed', listener);
    return () => ipcRenderer.removeListener('playlists:changed', listener);
  },
  onAppToast: (callback) => {
    const listener = (event, data) => {
      if (data?.type !== 'error') return callback(data);
      const context = /model/i.test(data.message || '') ? 'ai:preload' : /yerel api/i.test(data.message || '') ? 'api:start' : 'app:toast';
      callback({ ...data, message: toUserMessage(context, data.message) });
    };
    ipcRenderer.on('app:toast', listener);
    return () => ipcRenderer.removeListener('app:toast', listener);
  },
  getApiStatus: () => ipcRenderer.invoke('api:getStatus'),
  regenerateApiToken: () => ipcRenderer.invoke('api:regenerateToken'),
  getStartupReport: () => ipcRenderer.invoke('startup:getReport'),
  getAutoBackupStatus: () => ipcRenderer.invoke('autoBackup:getStatus'),
  setAutoBackup: (options) => ipcRenderer.invoke('autoBackup:set', options || {}),
  pickAutoBackupDirectory: () => ipcRenderer.invoke('autoBackup:pickDirectory'),
  runAutoBackupNow: () => ipcRenderer.invoke('autoBackup:runNow'),
  getStatsYearSummary: (year) => ipcRenderer.invoke('stats:yearSummary', { year }),
  exportStats: (options) => ipcRenderer.invoke('stats:export', options || {}),
  getScrobbleStatus: () => ipcRenderer.invoke('scrobble:getStatus'),
  setListenBrainz: (token, enabled = true) => ipcRenderer.invoke('scrobble:setListenBrainz', { token, enabled }),
  setLastfmKeys: (apiKey, secret) => ipcRenderer.invoke('scrobble:setLastfmKeys', { apiKey, secret }),
  lastfmLogin: (username, password) => ipcRenderer.invoke('scrobble:lastfmLogin', { username, password }),
  lastfmLogout: () => ipcRenderer.invoke('scrobble:lastfmLogout'),
  setScrobbleEnabled: (service, enabled) => ipcRenderer.invoke('scrobble:setEnabled', { service, enabled }),
  flushScrobbleQueue: () => ipcRenderer.invoke('scrobble:flush'),
  onApiCommand: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('api:command', listener);
    return () => ipcRenderer.removeListener('api:command', listener);
  },
  onApiQuery: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('api:query', listener);
    return () => ipcRenderer.removeListener('api:query', listener);
  },
  replyApiQuery: (payload) => ipcRenderer.send('api:queryResult', payload),
  onSettingsChanged: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('settings:changed', listener);
    return () => ipcRenderer.removeListener('settings:changed', listener);
  },
  getLyrics: (title, artist, duration) => ipcRenderer.invoke('lyrics:get', { title, artist, duration }),
  getEditableLyrics: (trackId) => ipcRenderer.invoke('lyrics:editorGet', trackId),
  saveEditableLyrics: (trackId, lines) => ipcRenderer.invoke('lyrics:editorSave', { trackId, lines }),
  shiftEditableLyrics: (trackId, milliseconds) => ipcRenderer.invoke('lyrics:editorShift', { trackId, milliseconds }),
  searchSongByLyrics: (query) => ipcRenderer.invoke('lyrics:searchSong', query),
  deleteLyricsCache: (trackId) => ipcRenderer.invoke('lyrics:deleteCache', trackId),
  forceFetchLyrics: ({ title, artist, trackId }) => ipcRenderer.invoke('lyrics:forceFetch', { title, artist, trackId }),
  retranscribeLyrics: ({ trackId, modelName }) => ipcRenderer.invoke('lyrics:retranscribe', { trackId, modelName }),
  getOrTranscribeLyrics: ({ trackId, filePath, languageCode }) =>
    ipcRenderer.invoke('lyrics:getOrTranscribe', { trackId, filePath, languageCode }),
  getOrTranslateLyrics: ({ trackId, lines, title, artist, provider, sourceLang, targetLang, forceRetranslate }) =>
    ipcRenderer.invoke('lyrics:getOrTranslate', { trackId, lines, title, artist, provider, sourceLang, targetLang, forceRetranslate }),
  hasLyricsTranslation: (trackId) => ipcRenderer.invoke('lyrics:hasTranslation', trackId),
  identifyFromSocialLink: (url) => ipcRenderer.invoke('identify:fromSocialLink', url),
  recognizeVoiceCommand: (buffer, languageCode) => ipcRenderer.invoke('voice:recognizeCommand', { buffer, languageCode }),
  exportLyricsFile: ({ title, artist, lines, format }) => ipcRenderer.invoke('lyrics:exportFile', { title, artist, lines, format }),
  toolkitDownloadMedia: (url, format) => ipcRenderer.invoke('toolkit:downloadMedia', url, format),
  toolkitCompressVideo: () => ipcRenderer.invoke('toolkit:compressVideo'),
  toolkitVideoToGif: (opts) => ipcRenderer.invoke('toolkit:videoToGif', opts),
  toolkitConvertAudio: (targetFormat) => ipcRenderer.invoke('toolkit:convertAudio', targetFormat),
  toolkitMrpackToZip: () => ipcRenderer.invoke('toolkit:mrpackToZip'),
  toolkitCompressImage: () => ipcRenderer.invoke('toolkit:compressImage'),
  toolkitMergePdfs: () => ipcRenderer.invoke('toolkit:mergePdfs'),
  toolkitCompilePython: (showConsole) => ipcRenderer.invoke('toolkit:compilePython', { showConsole }),
  toolkitCompileBat: () => ipcRenderer.invoke('toolkit:compileBat'),
  toolkitShowInFolder: (filePath) => ipcRenderer.send('toolkit:showInFolder', filePath),
  onToolkitProgress: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('toolkit:progress', listener);
    return () => ipcRenderer.removeListener('toolkit:progress', listener);
  },
  addTracksBatch: (urls) => ipcRenderer.invoke('tracks:addBatch', urls),
  onBatchProgress: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('batch:progress', listener);
    return () => ipcRenderer.removeListener('batch:progress', listener);
  },
  onTrayPlayPause: (callback) => {
    const listener = () => callback();
    ipcRenderer.on('tray:playPause', listener);
    return () => ipcRenderer.removeListener('tray:playPause', listener);
  },
  onPlaybackPause: (callback) => {
    const listener = () => callback();
    ipcRenderer.on('playback:pause', listener);
    return () => ipcRenderer.removeListener('playback:pause', listener);
  },
  onTrayNext: (callback) => {
    const listener = () => callback();
    ipcRenderer.on('tray:next', listener);
    return () => ipcRenderer.removeListener('tray:next', listener);
  },
  onTrayPrev: (callback) => {
    const listener = () => callback();
    ipcRenderer.on('tray:prev', listener);
    return () => ipcRenderer.removeListener('tray:prev', listener);
  },
  onTrayVolumeUp: (callback) => {
    const listener = () => callback();
    ipcRenderer.on('tray:volumeUp', listener);
    return () => ipcRenderer.removeListener('tray:volumeUp', listener);
  },
  onTrayVolumeDown: (callback) => {
    const listener = () => callback();
    ipcRenderer.on('tray:volumeDown', listener);
    return () => ipcRenderer.removeListener('tray:volumeDown', listener);
  },
  onTrayShuffle: (callback) => {
    const listener = () => callback();
    ipcRenderer.on('tray:shuffle', listener);
    return () => ipcRenderer.removeListener('tray:shuffle', listener);
  },
  onTrayRepeat: (callback) => {
    const listener = () => callback();
    ipcRenderer.on('tray:repeat', listener);
    return () => ipcRenderer.removeListener('tray:repeat', listener);
  },
  getHistory: () => ipcRenderer.invoke('history:get'),
  removeHistoryEntry: (trackId) => ipcRenderer.invoke('history:removeEntry', trackId),
  recordHistory: (trackId) => ipcRenderer.send('history:record', trackId),
  toggleFavorite: (id) => ipcRenderer.invoke('track:toggleFavorite', id),
  getWaveform: (id) => ipcRenderer.invoke('track:getWaveform', id),
  prepareCompatibleTrack: (id) => ipcRenderer.invoke('track:prepareCompatible', id),
  addLocalFiles: (filePaths) => ipcRenderer.invoke('track:addLocalFiles', filePaths),
  chooseLocalFiles: () => ipcRenderer.invoke('track:chooseLocalFiles'),
  getResumeState: () => ipcRenderer.invoke('history:getResumeState'),
  setResumeState: (trackId, positionSeconds, queueSource, playlistId) => ipcRenderer.send('history:setResumeState', { trackId, positionSeconds, queueSource, playlistId }),
  openMiniPlayer: () => ipcRenderer.invoke('miniPlayer:open'),
  closeMiniPlayer: () => ipcRenderer.send('miniPlayer:close'),
  miniPlayerControl: (action) => ipcRenderer.send('miniPlayer:control', action),
  onMiniPlayerUpdate: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('miniPlayer:update', listener);
    return () => ipcRenderer.removeListener('miniPlayer:update', listener);
  },
  onLyricsOverlayProgress: (callback) => { const listener=(_e,v)=>callback(v); ipcRenderer.on('lyricsOverlay:progress',listener); return()=>ipcRenderer.removeListener('lyricsOverlay:progress',listener); },
  onLyricsOverlaySettings: (callback) => { const listener=(_e,v)=>callback(v); ipcRenderer.on('lyricsOverlay:settings',listener); return()=>ipcRenderer.removeListener('lyricsOverlay:settings',listener); },
  onLyricsOverlayClear: (callback) => { const listener=()=>callback(); ipcRenderer.on('lyricsOverlay:clear',listener); return()=>ipcRenderer.removeListener('lyricsOverlay:clear',listener); },
  windowMinimize: () => ipcRenderer.send('window:minimize'),
  windowMaximizeToggle: () => ipcRenderer.send('window:maximizeToggle'),
  windowClose: () => ipcRenderer.send('window:close'),
  windowReady: () => ipcRenderer.send('window:ready'),
  quitApp: () => ipcRenderer.send('app:quit'),
  onWindowMaximized: (callback) => {
    const listener = (event, isMaximized) => callback(isMaximized);
    ipcRenderer.on('window:maximized', listener);
    return () => ipcRenderer.removeListener('window:maximized', listener);
  },
  onVisibilityChanged: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('app:visibility-changed', listener);
    return () => ipcRenderer.removeListener('app:visibility-changed', listener);
  },
  getOcclusionState: () => ipcRenderer.invoke('window:getOcclusionState'),
  onOcclusionChanged: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('app:occlusion-changed', listener);
    return () => ipcRenderer.removeListener('app:occlusion-changed', listener);
  },
  onGpuSaverChanged: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('app:gpu-saver-changed', listener);
    return () => ipcRenderer.removeListener('app:gpu-saver-changed', listener);
  },
  onGameDetected: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('app:game-detected', listener);
    return () => ipcRenderer.removeListener('app:game-detected', listener);
  },
  getListeningStats: () => ipcRenderer.invoke('stats:get'),
  recordStatsChunk: (payload) => ipcRenderer.send('stats:recordChunk', payload),
  recordSongStart: () => ipcRenderer.send('stats:recordSongStart'),
  getSessionErrors: () => ipcRenderer.invoke('errors:getSession'),
  describeError: (source, message) => toUserMessage(source, message),
  clearSessionErrors: () => ipcRenderer.invoke('errors:clear'),
  reportRendererError: (message) => ipcRenderer.send('errors:renderer', String(message || 'Bilinmeyen renderer hatası')),
  recordRendererMetric: (name, value) => ipcRenderer.send('metrics:renderer', { name, value }),
  onAppError: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('app:error', listener);
    return () => ipcRenderer.removeListener('app:error', listener);
  },
  onCustomErrorModal: (callback) => {
    const listener = (event, data) => callback(data);
    ipcRenderer.on('app:custom-error-modal', listener);
    return () => ipcRenderer.removeListener('app:custom-error-modal', listener);
  },
  onLyricsPartial: (callback) => { const listener = (_event, data) => callback(data); ipcRenderer.on('lyrics:partial', listener); return () => ipcRenderer.removeListener('lyrics:partial', listener); },
  onLyricsTranslationPartial: (callback) => { const listener = (_event, data) => callback(data); ipcRenderer.on('lyrics:translationPartial', listener); return () => ipcRenderer.removeListener('lyrics:translationPartial', listener); },
  mediaSandboxValidate: (url) => ipcRenderer.invoke('mediaSandbox:validate', url),
  mediaSandboxGetMetrics: () => ipcRenderer.invoke('mediaSandbox:getMetrics'),
  setLyricsOffset: (trackId, offsetMs) => ipcRenderer.invoke('lyrics:set-offset', { trackId, offsetMs }),
  getLyricsOffset: (trackId) => ipcRenderer.invoke('lyrics:get-offset', trackId),
  resetLyricsOffset: (trackId) => ipcRenderer.invoke('lyrics:reset-offset', trackId),
  exportLrcFile: (targetPath, lines, metadata) => ipcRenderer.invoke('lyrics:export-lrc', { targetPath, lines, metadata }),
  exportPlaylistM3U8: (playlistId, targetFilePath) => ipcRenderer.invoke('playlist:export-m3u8', { playlistId, targetFilePath }),
  importPlaylistM3U8: (filePathOrContent, playlistName) => ipcRenderer.invoke('playlist:import-m3u8', { filePathOrContent, playlistName }),
  writeTrackTags: (trackId, tags) => ipcRenderer.invoke('track:write-tags', { trackId, tags }),
  listPlugins: () => ipcRenderer.invoke('plugins:list'),
  getEnabledPlugins: () => ipcRenderer.invoke('plugins:getEnabled'),
  installPlugin: (sourcePath) => ipcRenderer.invoke('plugins:install', sourcePath),
  uninstallPlugin: (id) => ipcRenderer.invoke('plugins:uninstall', id),
  togglePlugin: (id, enabled) => ipcRenderer.invoke('plugins:toggle', { id, enabled }),
  approveHighRiskPlugin: (id) => ipcRenderer.invoke('plugins:approveHighRisk', id),
  rejectHighRiskPlugin: (id) => ipcRenderer.invoke('plugins:rejectHighRisk', id),
  getPluginSettings: (id) => ipcRenderer.invoke('plugins:getSettings', id),
  setPluginSettings: (id, settings) => ipcRenderer.invoke('plugins:setSettings', { id, settings }),
  openPluginsFolder: () => ipcRenderer.invoke('plugins:openFolder'),
  fastCheckExists: (filePath) => ipcRenderer.invoke('track:fastCheckExists', filePath),
  verifyNextTrack: (track, use8D) => ipcRenderer.invoke('track:verifyNext', track, use8D),
  notifyDeletedTrack: (trackId, filePath) => ipcRenderer.invoke('track:notifyDeletedTrack', trackId, filePath),
  locateMissingTrack: (trackId) => ipcRenderer.invoke('track:locateMissing', trackId),
  getCaptureProtectionState: () => ipcRenderer.invoke('captureGuard:getState'),
  setCaptureProtection: (hidden) => ipcRenderer.invoke('captureGuard:setHidden', Boolean(hidden)),
  scanVideoRecorders: () => ipcRenderer.invoke('captureGuard:scanNow'),
  onCaptureProtectionChanged: (callback) => {
    const listener = (_event, data) => callback(data);
    ipcRenderer.on('captureGuard:changed', listener);
    return () => ipcRenderer.removeListener('captureGuard:changed', listener);
  },
  onRecorderDetected: (callback) => {
    const listener = (_event, data) => callback(data);
    ipcRenderer.on('captureGuard:recorderDetected', listener);
    return () => ipcRenderer.removeListener('captureGuard:recorderDetected', listener);
  },
  getAppVersion: () => ipcRenderer.invoke('app:getVersion'),
  scanLibraryDoctor: () => ipcRenderer.invoke('libraryDoctor:scan'),
  splitStems: (trackId) => ipcRenderer.invoke('toolkit:splitStems', trackId),
  getWrappedStats: () => ipcRenderer.invoke('stats:getWrapped'),
  onLibraryDoctorIssues: (callback) => {
    const listener = (_event, data) => callback(data);
    ipcRenderer.on('libraryDoctor:issuesFound', listener);
    return () => ipcRenderer.removeListener('libraryDoctor:issuesFound', listener);
  },
  getBeatmap: (trackId, options) => ipcRenderer.invoke('rhythm:getBeatmap', trackId, options),
  preloadRhythmModel: () => ipcRenderer.invoke('rhythm:preloadModel'),
  clearBeatmapCache: () => ipcRenderer.invoke('rhythm:clearCache'),
  onBeatmapReady: (callback) => {
    const listener = (_event, data) => callback(data);
    ipcRenderer.on('rhythm:beatmapReady', listener);
    return () => ipcRenderer.removeListener('rhythm:beatmapReady', listener);
  },
  toFileUrl
};

// Eklentiler köprüyü değiştiremesin (contextBridge davranışı).
Object.defineProperty(window, 'neptune', { value: Object.freeze(neptuneApi), writable: false, configurable: false, enumerable: true });
