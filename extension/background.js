const DAEMON_BASE = 'http://127.0.0.1:47821';
const NATIVE_HOST = 'com.hydro.chrome.theme';

let lastWakeAttempt = 0;
let currentTabState = {
  isNewTab: false,
  isDark: true,
  isFullscreenVideo: false,
  borderHex: '#38bdf8'
};

async function pingDaemon(timeoutMs = 300) {
  const ac = new AbortController();
  const id = setTimeout(() => ac.abort(), timeoutMs);
  try {
    const r = await fetch(`${DAEMON_BASE}/ping`, { signal: ac.signal, cache: 'no-store' });
    return r.ok;
  } catch {
    return false;
  } finally {
    clearTimeout(id);
  }
}

async function ensureDaemonRunning() {
  if (await pingDaemon(250)) return true;
  const now = Date.now();
  if (now - lastWakeAttempt < 5000) return false;
  lastWakeAttempt = now;
  try {
    const res = await new Promise((resolve) => {
      chrome.runtime.sendNativeMessage(NATIVE_HOST, { cmd: 'ensure_daemon' }, (reply) => {
        if (chrome.runtime.lastError) resolve(null);
        else resolve(reply);
      });
    });
    return Boolean(res && res.ok);
  } catch {
    return false;
  }
}

async function getStoredConfig() {
  const res = await chrome.storage.local.get('hydroConfig');
  return res.hydroConfig || {};
}

async function syncConfigFromDaemon() {
  const ok = await ensureDaemonRunning();
  if (!ok) return;
  try {
    const r = await fetch(`${DAEMON_BASE}/config`, { cache: 'no-store' });
    if (!r.ok) return;
    const data = await r.json();
    if (data && data.config) {
      await chrome.storage.local.set({ hydroConfig: data.config });
    }
  } catch {}
}

async function pushTabState(partial = {}) {
  currentTabState = { ...currentTabState, ...partial };
  const cfg = await getStoredConfig();
  if (cfg.accentColor) {
    currentTabState.borderHex = cfg.accentColor;
  }
  try {
    await fetch(`${DAEMON_BASE}/tab_state`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(currentTabState)
    });
  } catch {}
}

async function evaluateActiveTab() {
  try {
    const [tab] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
    if (!tab) return;
    const url = tab.url || tab.pendingUrl || '';
    const isNewTab = url.startsWith('chrome://newtab') || url.includes('newtab.html');
    if (isNewTab) {
      await pushTabState({ isNewTab: true, isDark: true, isFullscreenVideo: false });
    } else if (url.startsWith('chrome://')) {
      await pushTabState({ isNewTab: false, isDark: true, isFullscreenVideo: false });
    } else {
      await pushTabState({ isNewTab: false });
    }
  } catch {}
}

async function playCompletionVoice() {
  const cfg = await getStoredConfig();
  if (cfg.taskVoiceEnabled === false) return;
  const vol = Math.max(0, Math.min(100, Number(cfg.taskVoiceVol ?? 75))) / 100;
  if (vol <= 0.01) return;

  let voiceUrl = '';
  try {
    const r = await fetch(`${DAEMON_BASE}/user_media_list`, { cache: 'no-store' });
    if (r.ok) {
      const list = await r.json();
      const audios = Array.isArray(list.audios) ? list.audios : [];
      if (audios.length > 0) {
        const pick = audios[Math.floor(Math.random() * audios.length)];
        voiceUrl = `${DAEMON_BASE}/${pick.url}`;
      }
    }
  } catch {}
  if (!voiceUrl) {
    const n = 1 + Math.floor(Math.random() * 4);
    voiceUrl = `${DAEMON_BASE}/assets/voice/tawa_voice${n}.mp3`;
  }

  try {
    const hasDoc = await chrome.offscreen.hasDocument();
    if (!hasDoc) {
      await chrome.offscreen.createDocument({
        url: 'offscreen.html',
        reasons: ['AUDIO_PLAYBACK'],
        justification: 'Play task/download completion voice and immediately close.'
      });
    }
    chrome.runtime.sendMessage({ type: 'hydro-play-voice', url: voiceUrl, vol });
  } catch {}
}

chrome.runtime.onInstalled.addListener(() => {
  syncConfigFromDaemon().then(evaluateActiveTab);
});

chrome.runtime.onStartup.addListener(() => {
  syncConfigFromDaemon().then(evaluateActiveTab);
});

chrome.tabs.onActivated.addListener(() => {
  evaluateActiveTab();
});

chrome.tabs.onUpdated.addListener((_tabId, info, tab) => {
  if (tab && tab.active && (info.status === 'complete' || info.url)) {
    evaluateActiveTab();
  }
});

chrome.windows.onFocusChanged.addListener(() => {
  evaluateActiveTab();
});

chrome.downloads.onChanged.addListener((delta) => {
  if (delta && delta.state && delta.state.current === 'complete') {
    playCompletionVoice();
  }
});

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (!msg || typeof msg !== 'object') return false;
  if (msg.type === 'hydro-page-telemetry') {
    if (sender && sender.tab && sender.tab.active) {
      pushTabState({
        isNewTab: false,
        isDark: Boolean(msg.isDark),
        isFullscreenVideo: Boolean(msg.isFullscreenVideo)
      });
    }
    return false;
  }
  if (msg.type === 'hydro-ensure-daemon') {
    ensureDaemonRunning().then((ok) => sendResponse({ ok }));
    return true;
  }
  if (msg.type === 'hydro-close-offscreen') {
    chrome.offscreen.closeDocument().catch(() => {});
    return false;
  }
  if (msg.type === 'hydro-config-updated') {
    if (msg.config) {
      chrome.storage.local.set({ hydroConfig: msg.config });
      pushTabState({ borderHex: msg.config.accentColor || '#38bdf8' });
    }
    return false;
  }
  return false;
});
