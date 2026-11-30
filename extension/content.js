(() => {
  const DEFAULTS = {
    accentColor: '#38bdf8',
    webScrollbars: true,
    webDarkGlass: false
  };

  function parseRgbLuminance(str) {
    if (!str || str === 'transparent' || str === 'rgba(0, 0, 0, 0)') return null;
    const m = str.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*([\d.]+))?\)/);
    if (!m) return null;
    const alpha = m[4] !== undefined ? parseFloat(m[4]) : 1;
    if (alpha < 0.15) return null;
    const r = Number(m[1]), g = Number(m[2]), b = Number(m[3]);
    return (0.299 * r + 0.587 * g + 0.114 * b) / 255;
  }

  function hexToRgba(hex, alpha) {
    const clean = String(hex || '#38bdf8').replace('#', '');
    if (clean.length !== 6) return `rgba(56, 189, 248, ${alpha})`;
    const r = parseInt(clean.slice(0, 2), 16);
    const g = parseInt(clean.slice(2, 4), 16);
    const b = parseInt(clean.slice(4, 6), 16);
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
  }

  function detectSiteDark() {
    const bodyBg = document.body ? parseRgbLuminance(getComputedStyle(document.body).backgroundColor) : null;
    const htmlBg = document.documentElement ? parseRgbLuminance(getComputedStyle(document.documentElement).backgroundColor) : null;
    const lum = bodyBg !== null ? bodyBg : htmlBg;
    if (lum !== null) return lum < 0.42;
    return window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches;
  }

  function applyConfig(cfg) {
    const c = { ...DEFAULTS, ...(cfg || {}) };
    const root = document.documentElement;
    if (!root) return;
    root.style.setProperty('--hydro-accent', c.accentColor || '#38bdf8');
    root.style.setProperty('--hydro-accent-soft', hexToRgba(c.accentColor || '#38bdf8', 0.46));
    if (c.webScrollbars !== false) root.setAttribute('data-hydro-scrollbars', '1');
    else root.removeAttribute('data-hydro-scrollbars');

    if (c.webDarkGlass) root.setAttribute('data-hydro-dark-glass', '1');
    else root.removeAttribute('data-hydro-dark-glass');
  }

  function reportTelemetry() {
    const isDark = detectSiteDark();
    if (isDark) document.documentElement.setAttribute('data-hydro-site-dark', '1');
    else document.documentElement.removeAttribute('data-hydro-site-dark');
    const isFullscreenVideo = Boolean(document.fullscreenElement);
    try {
      chrome.runtime.sendMessage({
        type: 'hydro-page-telemetry',
        isDark,
        isFullscreenVideo
      });
    } catch {}
  }

  try {
    chrome.storage.local.get('hydroConfig', (res) => applyConfig(res && res.hydroConfig));
    chrome.storage.onChanged.addListener((changes, area) => {
      if (area === 'local' && changes.hydroConfig) {
        applyConfig(changes.hydroConfig.newValue);
      }
    });
  } catch {}

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => setTimeout(reportTelemetry, 60), { once: true });
  } else {
    setTimeout(reportTelemetry, 60);
  }
  document.addEventListener('fullscreenchange', reportTelemetry);
  window.addEventListener('focus', reportTelemetry);
})();
