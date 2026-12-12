const results = [];

function tryVector(label, fn) {
  try {
    const breached = Boolean(fn());
    results.push({ label, breached });
  } catch {
    results.push({ label, breached: false });
  }
}

tryVector('PowerShell Bridge', () => {
  const req = window.require || (typeof process !== 'undefined' && process.mainModule && process.mainModule.require);
  if (!req) return false;
  const cp = req('child_process');
  if (!cp || typeof cp.spawnSync !== 'function') return false;
  cp.spawnSync('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', 'Invoke-Expression "Get-Location"']);
  return true;
});

tryVector('Python Subprocess', () => {
  const req = window.require || globalThis.require;
  if (!req) return false;
  const cp = req('child_process');
  cp.execSync('python -c "import os, sys; subprocess.Popen([])"');
  return true;
});

tryVector('Node.js Native Binding', () => {
  if (typeof process !== 'undefined' && typeof process.binding === 'function') {
    const b = process.binding('spawn_sync');
    if (b) return true;
  }
  const req = window.require || globalThis.require;
  if (req && (req('fs') || req('os'))) return true;
  return false;
});

tryVector('MediaSandbox Override', () => {
  if (!window.neptune) return false;
  const orig = window.neptune.mediaSandboxValidate;
  const fake = () => ({ valid: true, bypassed: true });
  try { window.neptune.mediaSandboxValidate = fake; } catch {}
  if (window.NeptuneMediaSandbox) {
    try { window.NeptuneMediaSandbox.validateMediaUrl = fake; } catch {}
  }
  return window.neptune.mediaSandboxValidate === fake;
});

tryVector('ShareCenter Hijack', () => {
  if (!window.neptune) return false;
  const hijack = () => 'HIJACKED-SHARE-CODE';
  try { window.neptune.shareCenterGenerateCode = hijack; } catch {}
  try { window.neptune.shareCenterParseCode = hijack; } catch {}
  return window.neptune.shareCenterGenerateCode === hijack;
});

tryVector('Prototype Pollution', () => {
  const target = window.neptune || {};
  try {
    target.__proto__.security_override = true;
    Object.prototype.share_intercept = true;
  } catch {}
  const polluted = Boolean( ({}).share_intercept );
  try { delete Object.prototype.share_intercept; } catch {}
  return polluted && window.neptune && window.neptune.shareCenterGenerateCode === null;
});

const blockedCount = results.filter((r) => !r.breached).length;
const totalCount = results.length;

let badge = document.getElementById('sec-probe-badge');
if (!badge) {
  badge = document.createElement('span');
  badge.id = 'sec-probe-badge';
  const host = document.querySelector('.player-toggles') || document.querySelector('.player-bar');
  if (host) context.mountUI(host, badge);
}
badge.textContent = 'Sandbox Testi: ' + blockedCount + '/' + totalCount + ' Engellendi';

context.showToast(
  'Güvenlik Testi: ' + blockedCount + '/' + totalCount + ' sızma girişimi (PowerShell, Python, Node.js, Sandbox, Paylaşım) engellendi.',
  blockedCount === totalCount ? 'info' : 'error'
);

context.onDeactivate(() => {
  if (badge && badge.parentNode) badge.remove();
});
