// Preload for capture-electron.ps1: electron.exe -r <this file> . (run from raycast-clone).
//
// It runs before electron/main.cjs and changes nothing under raycast-clone. What it does, all driven by RC_* env vars:
//   RC_USERDATA   profile directory (required). main.cjs resets userData to %TEMP%\raycast-clone-review when
//                 LAUNCHER_SCREENSHOT is set; this keeps our seeded profile instead, and never the real one.
//   RC_THEME      dark | light. Sets nativeTheme.themeSource, which drives prefers-color-scheme (the app has no
//                 theme setting of its own), so the Windows theme is not touched.
//   RC_DISPLAY    WxH in DIPs, e.g. 1440x900. Reports one fake display of that size at (0,0) so the launcher,
//                 dock overlay and notes window get the same bounds on every machine.
//   RC_SCALE      device scale used for the fake display (pass --force-device-scale-factor=<n> as well).
//   RC_DEMO_HOME  folder whose Desktop/Documents/Downloads/Pictures/Videos/Music replace the real ones for the file index.
//   RC_CLONE_ROOT raycast-clone folder (needed by RC_REDIRECT=blocked).
//   RC_PRECAPTURE_JS_<HASH>  JS file run in the window whose URL hash is <HASH> (DOCK, NOTES, LAUNCHER, FOCUSBAR)
//                 right before main.cjs captures it, then RC_PRECAPTURE_MS (default 700) of settle time.
//   RC_REDIRECT=blocked  when main.cjs captures the launcher, capture the full-screen Blocked page instead
//                 (main.cjs has no review hook for it). Same window options as focus.cjs showBlocked().
// It also pins the Windows accent colour to #0078d4 and disables global shortcuts and clipboard reads, so a capture can't steal a hotkey from the real app
// or pick up whatever is on the real clipboard.
'use strict';

const fs = require('node:fs');
const path = require('node:path');
const electron = require('electron');
const { app, BrowserWindow, clipboard, dialog, globalShortcut, nativeTheme, systemPreferences } = electron;

const env = process.env;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

if (!env.RC_USERDATA) {
  console.error('[rc-hook] RC_USERDATA is required; refusing to run against the real profile');
  process.exit(2);
}
console.log('[rc-hook] loaded');
// A main-process exception would open a modal error box and hang the run; print it and exit instead.
dialog.showErrorBox = (title, content) => console.error('[rc-hook] error box:', title, content);
process.on('uncaughtException', (err) => {
  console.error('[rc-hook] uncaught', err && err.stack ? err.stack : err);
  process.exit(3);
});
const safe = (label, fn) => {
  try {
    fn();
  } catch (err) {
    console.error('[rc-hook] ' + label + ' failed:', err.message);
  }
};

// ---- profile ----
app.setPath('userData', env.RC_USERDATA);
app.setPath('sessionData', env.RC_USERDATA);
const realSetPath = app.setPath.bind(app);
app.setPath = (name, value) => {
  if (name === 'userData' || name === 'sessionData') return; // main.cjs would move us to the shared review dir
  return realSetPath(name, value);
};

// ---- folders the file index walks ----
if (env.RC_DEMO_HOME) {
  const realGetPath = app.getPath.bind(app);
  const demo = { desktop: 'Desktop', documents: 'Documents', downloads: 'Downloads', pictures: 'Pictures', videos: 'Videos', music: 'Music' };
  app.getPath = (name) => (demo[name] ? path.join(env.RC_DEMO_HOME, demo[name]) : realGetPath(name));
}

// ---- theme ----
if (env.RC_THEME) safe('theme', () => (nativeTheme.themeSource = env.RC_THEME));

// ---- clipboard: never read the real one ----
safe('clipboard stub', () => {
  clipboard.readText = async () => '';
  clipboard.has = async () => false;
});

// ---- Windows accent colour: notes.cjs tints checkboxes and the caret with it; pin it to its own fallback ----
safe('accent stub', () => (systemPreferences.getAccentColor = () => '0078d4ff'));

// ---- global shortcuts: never register ----
safe('globalShortcut stub', () => (globalShortcut.register = () => false));

// ---- pre-capture JS and redirect ----
const hashOf = (wc) => {
  try {
    return new URL(wc.getURL()).hash.slice(1).toUpperCase();
  } catch {
    return '';
  }
};

async function captureBlocked() {
  const d = electron.screen.getPrimaryDisplay();
  const w = new BrowserWindow({
    ...d.bounds,
    show: false,
    frame: false,
    transparent: true,
    resizable: false,
    movable: false,
    skipTaskbar: true,
    hasShadow: false,
    alwaysOnTop: true,
    backgroundColor: '#00000000',
    webPreferences: { preload: path.join(env.RC_CLONE_ROOT, 'electron', 'preload.cjs'), contextIsolation: true, nodeIntegration: false, sandbox: true },
  });
  w.setBounds(d.bounds); // a new window is clamped to the real screen; setBounds is what focus.cjs does too
  w.setAlwaysOnTop(true, 'screen-saver');
  await w.loadFile(path.join(env.RC_CLONE_ROOT, 'dist', 'index.html'), { hash: 'blocked' });
  w.webContents.send('focus:blocked', {
    kind: env.RC_BLOCKED_KIND || 'website',
    label: env.RC_BLOCKED_LABEL || 'youtube.com',
    key: 'site:demo',
    goal: env.RC_BLOCKED_GOAL || 'Write the quarterly report',
    snoozeMinutes: 3, // focus.cjs SNOOZE_MS
  });
  w.show();
  w.focus();
  await sleep(1500);
  return w.webContents.capturePage();
}

app.on('web-contents-created', (_e, wc) => {
  const original = wc.capturePage.bind(wc);
  wc.capturePage = async (...args) => {
    const hash = hashOf(wc);
    if (hash === 'LAUNCHER' && env.RC_REDIRECT === 'blocked') return captureBlocked();
    const file = env[`RC_PRECAPTURE_JS_${hash}`];
    if (file) {
      try {
        const result = await wc.executeJavaScript(fs.readFileSync(file, 'utf8'));
        console.log(`[rc-hook] precapture ${hash}:`, JSON.stringify(result));
      } catch (err) {
        console.error(`[rc-hook] precapture ${hash} failed:`, err.message);
      }
      await sleep(Number(env.RC_PRECAPTURE_MS) || 700);
    }
    return original(...args);
  };
});

// ---- fake display ----
app.whenReady().then(() => {
  if (!env.RC_DISPLAY) return;
  const [W, H] = env.RC_DISPLAY.split('x').map(Number);
  const scale = Number(env.RC_SCALE || 2);
  const display = () => ({
    id: 1,
    label: 'review',
    bounds: { x: 0, y: 0, width: W, height: H },
    workArea: { x: 0, y: 0, width: W, height: H },
    size: { width: W, height: H },
    workAreaSize: { width: W, height: H },
    scaleFactor: scale,
    rotation: 0,
    internal: false,
    touchSupport: 'unknown',
    monochrome: false,
    accelerometerSupport: 'unknown',
    colorSpace: '',
    colorDepth: 24,
    depthPerComponent: 8,
    displayFrequency: 60,
  });
  safe('display stub', () => {
    const screen = electron.screen;
    screen.getPrimaryDisplay = display;
    screen.getDisplayNearestPoint = display;
    screen.getAllDisplays = () => [display()];
    screen.getCursorScreenPoint = () => ({ x: Math.round(W / 2), y: Math.round(H / 2) });
  });
  console.log(`[rc-hook] display ${W}x${H}@${scale}`);
});
