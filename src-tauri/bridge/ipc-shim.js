// Arayüzün Electron preload'undan beklediği ipcRenderer davranışını Tauri üzerine kurar.
// file:// adresleri WebView2'de yüklenemediği için aynı kökenli /__media/ adreslerine çevrilir;
// böylece Web Audio ve canvas CORS kısıtına takılmaz.
const internals = window.__TAURI_INTERNALS__;
const MEDIA_PREFIX = '/__media/';
const windowLabel = internals.metadata.currentWindow.label;

function base64FromBytes(bytes) {
  let binary = '';
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) binary += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
  return btoa(binary);
}

function toBackend(value) {
  if (typeof value === 'string') {
    if (value.startsWith(MEDIA_PREFIX)) {
      try { return decodeURIComponent(value.slice(MEDIA_PREFIX.length)); } catch { return value; }
    }
    return value;
  }
  if (value === undefined) return null;
  if (value === null || typeof value !== 'object') return value;
  if (value instanceof ArrayBuffer) return { __neptuneBytes: base64FromBytes(new Uint8Array(value)) };
  if (ArrayBuffer.isView(value)) return { __neptuneBytes: base64FromBytes(new Uint8Array(value.buffer, value.byteOffset, value.byteLength)) };
  if (Array.isArray(value)) return value.map(toBackend);
  const out = {};
  for (const key of Object.keys(value)) {
    if (value[key] !== undefined) out[key] = toBackend(value[key]);
  }
  return out;
}

function fromBackend(value) {
  if (typeof value === 'string') return value.startsWith('file:///') ? MEDIA_PREFIX + encodeURIComponent(value) : value;
  if (value === null || typeof value !== 'object') return value;
  if (Array.isArray(value)) return value.map(fromBackend);
  const out = {};
  for (const key of Object.keys(value)) out[key] = fromBackend(value[key]);
  return out;
}

const listeners = new Map();

function dispatchEvent(channel, payload) {
  const data = fromBackend(payload);
  // Simge durumu ve tepsi: dinleyiciler çalışmadan önce bilinsin; GPU tasarrufu ayarından bağımsızdır.
  if ((channel === 'app:visibility-changed' || channel === 'app:occlusion-changed') && data && typeof data.dormant === 'boolean') {
    window.__neptuneWindowDormant = data.dormant;
  }
  const set = listeners.get(channel);
  if (!set) return;
  for (const listener of [...set]) {
    try { listener({ sender: null }, data); } catch (error) { console.error(error); }
  }
}

internals.invoke('plugin:event|listen', {
  event: 'neptune-ipc',
  target: { kind: 'WebviewWindow', label: windowLabel },
  handler: internals.transformCallback((event) => dispatchEvent(event.payload.channel, event.payload.data))
}).catch((error) => console.error('[bridge] olay dinleyicisi kurulamadı', error));

const rawIpcRenderer = {
  invoke: (channel, ...args) => internals.invoke('ipc_invoke', { channel, args: toBackend(args) }).then(fromBackend),
  send: (channel, ...args) => { internals.invoke('ipc_send', { channel, args: toBackend(args) }).catch((error) => console.warn('[bridge]', channel, error)); },
  on: (channel, listener) => {
    if (!listeners.has(channel)) listeners.set(channel, new Set());
    listeners.get(channel).add(listener);
  },
  removeListener: (channel, listener) => { listeners.get(channel)?.delete(listener); }
};

// Çerçevesiz pencere: Electron'daki -webkit-app-region alanları sürükleme ve çift tıklama ile büyütme yapar.
function regionOf(target) {
  for (let el = target; el && el.nodeType === 1; el = el.parentElement) {
    const style = getComputedStyle(el);
    const region = style.webkitAppRegion || style.getPropertyValue('-webkit-app-region');
    if (region === 'no-drag') return 'no-drag';
    if (region === 'drag') return 'drag';
  }
  return null;
}

// WebView2'nin yerel sürükleme alanı desteği kapalıdır (windows.rs: disable_native_drag_regions); sürükleme
// yalnızca buradan yapılır. Sürükleme Windows'un taşıma döngüsüne girdiği için sayfa fare bırakmayı görmeyebilir;
// çift tıklama bu yüzden tarayıcının tıklama sayısına ek olarak zaman ve konumdan da anlaşılır.
const DOUBLE_CLICK_MS = 500;
const DOUBLE_CLICK_PX = 6;
let lastDragDown = null;
window.addEventListener('mousedown', (event) => {
  if (event.button !== 0 || regionOf(event.target) !== 'drag') return;
  if (event.target.closest?.('button,input,select,textarea,a,[contenteditable="true"]')) return;
  event.preventDefault();
  const now = performance.now();
  const previous = lastDragDown;
  const isDouble = event.detail === 2 || (previous && now - previous.at < DOUBLE_CLICK_MS
    && Math.abs(event.screenX - previous.x) <= DOUBLE_CLICK_PX && Math.abs(event.screenY - previous.y) <= DOUBLE_CLICK_PX);
  if (isDouble) {
    lastDragDown = null;
    rawIpcRenderer.send('window:maximizeToggle');
  } else {
    lastDragDown = { at: now, x: event.screenX, y: event.screenY };
    rawIpcRenderer.send('window:startDragging');
  }
}, true);

// Yeni pencere isteklerini varsayılan tarayıcıya yönlendirir (Electron setWindowOpenHandler karşılığı).
const openExternal = (url) => {
  if (/^https?:\/\//i.test(String(url))) rawIpcRenderer.send('shell:openExternal', String(url));
  return null;
};
window.open = (url) => openExternal(url);
document.addEventListener('click', (event) => {
  const link = event.target.closest?.('a[target="_blank"]');
  if (!link) return;
  event.preventDefault();
  openExternal(link.href);
}, true);

// Dosya bırakma: WebView2'de bırakılan File nesnelerinin yolu yoktur. Dosyalar ana sürece gönderilir,
// gerçek yollar files:dropped olayıyla geri gelir ve arayüzün mevcut bırakma işleyicisine iletilir.
document.addEventListener('drop', (event) => {
  if (event.__neptuneSynthetic) return;
  const files = Array.from(event.dataTransfer?.files || []);
  if (!files.length || !window.chrome?.webview?.postMessageWithAdditionalObjects) return;
  window.chrome.webview.postMessageWithAdditionalObjects('neptune:file-drop', files);
}, true);
rawIpcRenderer.on('files:dropped', (_event, data) => {
  const paths = Array.isArray(data?.paths) ? data.paths.filter((p) => typeof p === 'string' && p) : [];
  if (!paths.length) return;
  const drop = new Event('drop', { bubbles: true, cancelable: true });
  drop.__neptuneSynthetic = true;
  drop.dataTransfer = { files: paths.map((path) => ({ path, name: path.split(/[\\/]/).pop() })) };
  document.dispatchEvent(drop);
});