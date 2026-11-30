(() => {
  const HC = window.HYDRO_CHROME;
  const DAEMON_BASE = HC.DAEMON_BASE;
  let config = { ...HC.DEFAULT_CONFIG };
  let daemonAlive = false;

  const $ = (id) => document.getElementById(id);

  async function patchConfig(patch) {
    config = { ...config, ...patch };
    await chrome.storage.local.set({ hydroConfig: config });
    chrome.runtime.sendMessage({ type: 'hydro-config-updated', config });
    if (daemonAlive) {
      try {
        await fetch(`${DAEMON_BASE}/config`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(patch)
        });
      } catch {}
    }
    renderPresets();
  }

  function renderPresets() {
    const wrap = $('pop-presets');
    if (!wrap) return;
    wrap.textContent = '';
    for (const name of HC.THEME_KEYS) {
      const t = HC.THEMES[name];
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'preset-btn' + (config.themeName === name ? ' active' : '');

      const sw = document.createElement('span');
      sw.className = 'swatch';
      sw.style.backgroundColor = t.primary;

      const label = document.createElement('span');
      label.textContent = name;
      label.style.overflow = 'hidden';
      label.style.textOverflow = 'ellipsis';
      label.style.whiteSpace = 'nowrap';

      btn.appendChild(sw);
      btn.appendChild(label);
      btn.addEventListener('click', () => {
        patchConfig({
          themeName: name,
          accentColor: t.primary,
          customVideo: t.wallpaperVideo || '',
          customWp: t.wallpaper || '',
          wpEnabled: Boolean(t.wallpaper || t.wallpaperVideo || name !== 'Midnight Obsidian'),
          wpMode: t.wallpaperVideo ? 'video' : 'image'
        });
      });
      wrap.appendChild(btn);
    }
  }

  async function checkDaemon(wake = false) {
    try {
      const r = await fetch(`${DAEMON_BASE}/ping`, { cache: 'no-store' });
      daemonAlive = r.ok;
    } catch {
      daemonAlive = false;
    }
    if (!daemonAlive && wake) {
      try {
        const res = await chrome.runtime.sendMessage({ type: 'hydro-ensure-daemon' });
        daemonAlive = Boolean(res && res.ok);
      } catch {}
    }
    const dot = $('pop-dot');
    const st = $('pop-status');
    if (daemonAlive) {
      dot?.classList.remove('off');
      if (st) st.textContent = 'Daemon ON';
      try {
        const cr = await fetch(`${DAEMON_BASE}/config`, { cache: 'no-store' });
        if (cr.ok) {
          const d = await cr.json();
          if (d && d.config) config = { ...HC.DEFAULT_CONFIG, ...d.config };
        }
      } catch {}
    } else {
      dot?.classList.add('off');
      if (st) st.textContent = 'Offline';
    }
    const scopeSel = $('pop-scope');
    if (scopeSel) scopeSel.value = config.overlayScope || 'chrome_bar';
    renderPresets();
  }

  async function init() {
    try {
      const res = await chrome.storage.local.get('hydroConfig');
      if (res && res.hydroConfig) config = { ...HC.DEFAULT_CONFIG, ...res.hydroConfig };
    } catch {}
    renderPresets();

    $('pop-scope')?.addEventListener('change', (e) => patchConfig({ overlayScope: e.target.value }));
    $('pop-wake')?.addEventListener('click', () => checkDaemon(true));
    $('pop-open-studio')?.addEventListener('click', () => {
      chrome.tabs.create({ url: chrome.runtime.getURL('newtab.html#studio') });
      window.close();
    });

    await checkDaemon(false);
  }

  document.addEventListener('DOMContentLoaded', init, { once: true });
})();
