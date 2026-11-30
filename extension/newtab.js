(() => {
  const HC = window.HYDRO_CHROME;
  const EFFECTS = window.HYDRO_EFFECTS;
  const DAEMON_BASE = HC.DAEMON_BASE;

  const BUNDLED_VIDEOS = [
    { label: 'One Piece — Thousand Sunny', url: 'assets/videos/vidlff.mp4' },
    { label: 'Furina — Hydro Focalors', url: 'assets/videos/furina_live.mp4' },
    { label: 'Gemini-chan — Snowy Violet', url: 'assets/videos/geminichan_live.mp4' },
    { label: 'Sasuke — Sharingan & Rinnegan', url: 'assets/videos/sasuke_sharingan_rinnegan_live.mp4' }
  ];

  const BUNDLED_IMAGES = [
    { label: 'WLOP Cosmic Violin (2K)', url: 'assets/images/wlop_cosmic_2k.webp' },
    { label: 'Furina HD Poster', url: 'assets/images/furina-poster.webp' },
    { label: 'Gemini-chan HD Poster', url: 'assets/images/geminichan-poster.webp' },
    { label: 'Sasuke Sharingan HD', url: 'assets/images/sasuke_sharingan_rinnegan_hd.png' },
    { label: 'Starfield Monochrome', url: 'assets/images/starfield-boot-bg.jpg' }
  ];

  const SEARCH_URLS = {
    google: (q) => `https://www.google.com/search?q=${encodeURIComponent(q)}`,
    bing: (q) => `https://www.bing.com/search?q=${encodeURIComponent(q)}`,
    duckduckgo: (q) => `https://duckduckgo.com/?q=${encodeURIComponent(q)}`,
    youtube: (q) => `https://www.youtube.com/results?search_query=${encodeURIComponent(q)}`,
    github: (q) => `https://github.com/search?q=${encodeURIComponent(q)}`
  };

  let config = { ...HC.DEFAULT_CONFIG };
  let userMedia = { images: [], videos: [], audios: [] };
  let daemonAlive = false;
  let daemonInfo = null;
  let fontsInjected = false;
  let toastTimer = null;
  let currentPreviewAudio = null;
  let activeGreetingText = '';
  let lastBgSignature = '';
  let initialRevealPending = true;

  const $ = (id) => document.getElementById(id);

  function showToast(msg) {
    const el = $('hydro-toast');
    if (!el) return;
    el.textContent = msg;
    el.classList.add('show');
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.remove('show'), 2600);
  }

  function injectDaemonFonts() {
    if (fontsInjected || !daemonAlive) return;
    fontsInjected = true;
    const style = document.createElement('style');
    style.id = 'hydro-dynamic-fonts';
    style.textContent = `
      @font-face {
        font-family: 'HydroMali';
        font-style: normal;
        font-weight: 500;
        font-display: swap;
        src: url('${DAEMON_BASE}/assets/fonts/mali-500-vi.woff2') format('woff2');
        unicode-range: U+0102-0103, U+0110-0111, U+0128-0129, U+0168-0169, U+01A0-01A1, U+01AF-01B0, U+1EA0-1EF9;
      }
      @font-face {
        font-family: 'HydroMali';
        font-style: normal;
        font-weight: 500;
        font-display: swap;
        src: url('${DAEMON_BASE}/assets/fonts/mali-500-latin.woff2') format('woff2');
        unicode-range: U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, U+02DC;
      }
      @font-face {
        font-family: 'HydroMali';
        font-style: normal;
        font-weight: 500;
        font-display: swap;
        src: url('${DAEMON_BASE}/assets/fonts/mali-500-latin-ext.woff2') format('woff2');
      }
    `;
    document.head.appendChild(style);
    const root = document.documentElement.style;
    root.setProperty('--hydro-ornament-url', `url("${DAEMON_BASE}/assets/svg/wlop_ornament.svg")`);
    root.setProperty('--hydro-corner-url', `url("${DAEMON_BASE}/assets/svg/wlop_corner.svg")`);
  }

  async function saveConfigPatch(patch) {
    config = { ...config, ...patch };
    await chrome.storage.local.set({ hydroConfig: config });
    chrome.runtime.sendMessage({ type: 'hydro-config-updated', config });

    if (daemonAlive) {
      try {
        const res = await fetch(`${DAEMON_BASE}/config`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(patch)
        });
        if (res.ok) {
          const data = await res.json();
          if (data && data.config) {
            config = { ...HC.DEFAULT_CONFIG, ...data.config };
            await chrome.storage.local.set({ hydroConfig: config });
          }
        }
      } catch {}
    }
    applyThemeAndBackground(false);
    syncControlsFromConfig();
  }

  async function refreshDaemonState(tryWake = false) {
    try {
      const ac = new AbortController();
      const t = setTimeout(() => ac.abort(), 350);
      const r = await fetch(`${DAEMON_BASE}/ping`, { signal: ac.signal, cache: 'no-store' });
      clearTimeout(t);
      if (r.ok) {
        daemonAlive = true;
        daemonInfo = await r.json();
      } else {
        daemonAlive = false;
      }
    } catch {
      daemonAlive = false;
    }

    if (!daemonAlive && tryWake) {
      try {
        const wakeRes = await chrome.runtime.sendMessage({ type: 'hydro-ensure-daemon' });
        if (wakeRes && wakeRes.ok) {
          daemonAlive = true;
        }
      } catch {}
    }

    if (daemonAlive) {
      injectDaemonFonts();
      try {
        const cfgRes = await fetch(`${DAEMON_BASE}/config`, { cache: 'no-store' });
        if (cfgRes.ok) {
          const data = await cfgRes.json();
          if (data && data.config) {
            config = { ...HC.DEFAULT_CONFIG, ...data.config };
            await chrome.storage.local.set({ hydroConfig: config });
          }
          if (data && data.userMedia) {
            userMedia = data.userMedia;
          }
        }
      } catch {}
    }

    updateDaemonBadges();
    applyThemeAndBackground(false);
    syncControlsFromConfig();
    renderMediaLists();
  }

  function updateDaemonBadges() {
    const dot = $('daemon-dot');
    const txt = $('daemon-status-text');
    const studioBadge = $('studio-daemon-badge');
    const ovLine = $('ov-status-line');

    if (daemonAlive) {
      dot?.classList.remove('offline');
      const scope = (daemonInfo && daemonInfo.overlayScope) || config.overlayScope || 'chrome_bar';
      const active = daemonInfo && daemonInfo.overlayActive ? 'ON' : scope;
      if (txt) txt.textContent = `D3D11 Daemon • ${active}`;
      if (studioBadge) studioBadge.textContent = `Daemon đang chạy (Port 47821) • Overlay: ${scope}`;
      if (ovLine) ovLine.textContent = `Đang kết nối • Overlay scope: ${scope}`;
    } else {
      dot?.classList.add('offline');
      if (txt) txt.textContent = 'Daemon Offline (CSS Mode)';
      if (studioBadge) studioBadge.textContent = 'Daemon chưa chạy — bấm Khởi động Daemon để bật Video Overlay';
      if (ovLine) ovLine.textContent = 'Daemon đang tắt — New Tab vẫn chạy ở chế độ CSS Glass';
    }
  }

  function bakeGlassTexture(mediaEl, themeData) {
    const blurPx = Math.max(0, Math.min(18, Number(config.glassBlur ?? 8)));
    if (blurPx <= 0 || !mediaEl) {
      document.documentElement.style.setProperty('--hydro-glass-img', 'none');
      return;
    }
    const sw = mediaEl.videoWidth || mediaEl.naturalWidth || 0;
    const sh = mediaEl.videoHeight || mediaEl.naturalHeight || 0;
    if (sw <= 0 || sh <= 0) return;

    try {
      const c = document.createElement('canvas');
      c.width = 160;
      c.height = 90;
      const ctx = c.getContext('2d');
      if (!ctx) return;
      ctx.filter = `blur(${Math.max(2, Math.round(blurPx * 0.65))}px) saturate(1.15) brightness(0.62)`;
      ctx.drawImage(mediaEl, 0, 0, c.width, c.height);
      ctx.filter = 'none';
      ctx.fillStyle = `rgba(${themeData.overlayRgb || '8, 14, 28'}, 0.42)`;
      ctx.fillRect(0, 0, c.width, c.height);
      const url = c.toDataURL('image/jpeg', 0.72);
      document.documentElement.style.setProperty('--hydro-glass-img', `url("${url}")`);
    } catch {
      document.documentElement.style.setProperty('--hydro-glass-img', 'none');
    }
  }

  function applyThemeAndBackground(forceReveal = false) {
    const { name, data } = HC.themeForConfig(config);
    const root = document.documentElement.style;
    const accent = config.accentColor || data.primary;

    root.setProperty('--hydro-primary', accent);
    root.setProperty('--hydro-secondary', data.secondary);
    root.setProperty('--hydro-glow', data.glow);
    root.setProperty('--hydro-secondary-glow', data.secondaryGlow);
    root.setProperty('--hydro-border', data.borderColor);
    root.setProperty('--hydro-frame-bg', data.frameBg);
    root.setProperty('--hydro-card-bg', data.cardBg);
    root.setProperty('--hydro-modal-bg', data.modalBg);
    root.setProperty('--hydro-input-card-bg', data.inputCardBg);
    root.setProperty('--hydro-bg-pos', data.bgPosition || 'center center');

    const activeThemeLabel = $('active-theme-name');
    if (activeThemeLabel) activeThemeLabel.textContent = name;

    const composerFrame = $('composer-frame');
    if (composerFrame) {
      if (data.isOrnament && config.inputStyle !== 'minimal') {
        composerFrame.setAttribute('data-ornament', '1');
      } else {
        composerFrame.removeAttribute('data-ornament');
      }
    }

    const layer = $('live-bg-layer');
    const vid = $('live-bg-video');
    const img = $('live-bg-img');
    const scrim = $('live-bg-scrim');

    const dimAlpha = Math.max(0, Math.min(85, Number(config.dimming ?? 32))) / 100;
    if (scrim) {
      scrim.style.background = `radial-gradient(circle at 50% 42%, rgba(${data.overlayRgb}, ${(dimAlpha * 0.65).toFixed(2)}) 0%, rgba(${data.overlayRgb}, ${Math.min(0.92, dimAlpha + 0.18).toFixed(2)}) 100%)`;
    }

    const wpEnabled = config.wpEnabled !== false;
    const mode = config.wpMode || 'video';
    const rawVidRel = config.customVideo !== undefined ? String(config.customVideo).trim() : data.wallpaperVideo;
    const rawImgRel = config.customWp !== undefined ? String(config.customWp).trim() : data.wallpaper;
    const effVidRel = rawVidRel || data.wallpaperVideo || '';
    const effImgRel = rawImgRel || data.wallpaper || '';

    const vidUrl = wpEnabled && mode === 'video' && daemonAlive ? HC.resolveMediaUrl(effVidRel, daemonAlive) : '';
    const imgUrl = wpEnabled && daemonAlive ? HC.resolveMediaUrl(effImgRel, daemonAlive) : '';

    const sig = `${wpEnabled}|${mode}|${vidUrl}|${imgUrl}|${name}`;
    const bgChanged = sig !== lastBgSignature;
    lastBgSignature = sig;

    if (!wpEnabled || (!vidUrl && !imgUrl)) {
      if (layer) {
        layer.style.backgroundImage = data.pureBg || `radial-gradient(circle at 30% 25%, ${data.glow}, transparent 60%), linear-gradient(155deg, #090e1b 0%, #050810 100%)`;
      }
      if (vid) {
        try { vid.pause(); } catch {}
        vid.removeAttribute('src');
        vid.style.display = 'none';
      }
      if (img) {
        img.removeAttribute('src');
        img.style.display = 'none';
      }
      root.setProperty('--hydro-glass-img', 'none');
    } else if (vidUrl) {
      if (layer) layer.style.backgroundImage = 'none';
      if (imgUrl && img) {
        if (img.getAttribute('src') !== imgUrl) img.src = imgUrl;
        img.style.display = 'block';
      } else if (img) {
        img.style.display = 'none';
      }
      if (vid && (bgChanged || vid.getAttribute('src') !== vidUrl)) {
        vid.style.display = 'block';
        vid.style.opacity = '0';
        vid.src = vidUrl;
        vid.onloadeddata = () => {
          vid.style.opacity = '1';
          bakeGlassTexture(vid, data);
          if ((forceReveal || initialRevealPending) && config.sketchReveal !== false) {
            initialRevealPending = false;
            runSketchRevealSafe(vid, data.bgPosition);
          }
        };
        vid.play().catch(() => {});
      }
    } else if (imgUrl) {
      if (layer) layer.style.backgroundImage = 'none';
      if (vid) {
        try { vid.pause(); } catch {}
        vid.removeAttribute('src');
        vid.style.display = 'none';
      }
      if (img && (bgChanged || img.getAttribute('src') !== imgUrl)) {
        img.style.display = 'block';
        const onImgReady = () => {
          bakeGlassTexture(img, data);
          if ((forceReveal || initialRevealPending) && config.sketchReveal !== false) {
            initialRevealPending = false;
            runSketchRevealSafe(img, data.bgPosition);
          }
        };
        img.onload = onImgReady;
        img.src = imgUrl;
        if (img.complete && img.naturalWidth > 0) onImgReady();
      }
    }

    const greetEl = $('greeting-line');
    if (greetEl) {
      if (config.tawaGreeting === false) {
        greetEl.style.display = 'none';
      } else {
        greetEl.style.display = 'block';
        if (!activeGreetingText) pickGreeting();
        greetEl.textContent = activeGreetingText;
      }
    }

    const footerInfo = $('footer-mode-info');
    if (footerInfo) {
      footerInfo.textContent = `Preset: ${name} • Blur ${config.glassBlur ?? 8}px • Scrim ${config.dimming ?? 32}%`;
    }
  }

  function runSketchRevealSafe(mediaEl, bgPos) {
    const bootEl = document.getElementById('hydro-boot-overlay');
    if (bootEl) return; // Will run after Boot HUD completes
    if (!EFFECTS) return;
    const target = mediaEl || (
      $('live-bg-video')?.videoWidth > 0 ? $('live-bg-video') :
      $('live-bg-img')?.naturalWidth > 0 ? $('live-bg-img') : null
    );
    EFFECTS.triggerSketchReveal(target, bgPos || '50% 50%');
  }

  function pickGreeting() {
    const list = Array.isArray(config.customGreetings) && config.customGreetings.length > 0
      ? config.customGreetings
      : HC.DEFAULT_CONFIG.customGreetings;
    activeGreetingText = list[Math.floor(Math.random() * list.length)] || '';
  }

  function updateClock() {
    const now = new Date();
    const h24 = config.clock24h !== false;
    let hours = now.getHours();
    let suffix = '';
    if (!h24) {
      suffix = hours >= 12 ? ' PM' : ' AM';
      hours = hours % 12 || 12;
    }
    const hh = String(hours).padStart(2, '0');
    const mm = String(now.getMinutes()).padStart(2, '0');
    const timeEl = $('clock-time');
    if (timeEl) timeEl.textContent = `${hh}:${mm}${suffix}`;

    const dateEl = $('clock-date');
    if (dateEl) {
      try {
        dateEl.textContent = now.toLocaleDateString('vi-VN', {
          weekday: 'long',
          day: '2-digit',
          month: 'long',
          year: 'numeric'
        });
      } catch {
        dateEl.textContent = now.toDateString();
      }
    }
  }

  async function renderShortcuts() {
    const grid = $('shortcuts-grid');
    if (!grid) return;

    let custom = Array.isArray(config.customShortcuts) ? config.customShortcuts : [];
    let items = [];
    if (custom.length > 0) {
      items = custom.map((it, idx) => ({ ...it, isCustom: true, idx }));
    } else {
      let top = [];
      try {
        if (chrome.topSites && chrome.topSites.get) {
          top = await chrome.topSites.get();
        }
      } catch {}
      if (Array.isArray(top) && top.length > 0) {
        items = top.slice(0, 8).map((s) => ({ title: s.title || s.url, url: s.url, isCustom: false }));
      } else {
        items = HC.DEFAULT_SHORTCUTS.map((s) => ({ ...s, isCustom: false }));
      }
    }

    grid.textContent = '';
    for (const item of items) {
      const a = document.createElement('a');
      a.className = 'shortcut-card';
      a.href = item.url;

      const iconWrap = document.createElement('div');
      iconWrap.className = 'shortcut-icon';

      const img = document.createElement('img');
      let domain = '';
      try { domain = new URL(item.url).hostname; } catch {}
      img.alt = '';
      img.src = `https://www.google.com/s2/favicons?sz=64&domain_url=${encodeURIComponent(item.url)}`;
      img.addEventListener('error', () => {
        img.remove();
        const span = document.createElement('span');
        span.style.fontWeight = '700';
        span.style.fontSize = '15px';
        span.style.color = 'var(--hydro-primary)';
        span.textContent = (item.title || domain || '?').trim().charAt(0).toUpperCase();
        iconWrap.appendChild(span);
      }, { once: true });
      iconWrap.appendChild(img);

      const title = document.createElement('span');
      title.className = 'shortcut-title';
      title.textContent = item.title || domain || item.url;

      a.appendChild(iconWrap);
      a.appendChild(title);

      if (item.isCustom) {
        const del = document.createElement('button');
        del.className = 'shortcut-del';
        del.type = 'button';
        del.textContent = '×';
        del.title = 'Xóa lối tắt';
        del.addEventListener('click', (e) => {
          e.preventDefault();
          e.stopPropagation();
          const next = custom.filter((_, i) => i !== item.idx);
          saveConfigPatch({ customShortcuts: next }).then(renderShortcuts);
        });
        a.appendChild(del);
      }
      grid.appendChild(a);
    }
  }

  function renderPresetCards() {
    const grid = $('preset-grid');
    if (!grid) return;
    grid.textContent = '';

    for (const name of HC.THEME_KEYS) {
      const t = HC.THEMES[name];
      const card = document.createElement('div');
      card.className = 'preset-card' + (config.themeName === name ? ' selected' : '');

      const topRow = document.createElement('div');
      topRow.style.display = 'flex';
      topRow.style.justifyContent = 'space-between';
      topRow.style.alignItems = 'center';

      const title = document.createElement('span');
      title.className = 'preset-title';
      title.textContent = name;

      const swatches = document.createElement('div');
      swatches.className = 'swatch-row';
      for (const col of t.swatch || [t.primary, t.secondary]) {
        const dot = document.createElement('span');
        dot.className = 'swatch-dot';
        dot.style.backgroundColor = col;
        swatches.appendChild(dot);
      }

      topRow.appendChild(title);
      topRow.appendChild(swatches);

      const concept = document.createElement('div');
      concept.className = 'preset-concept';
      concept.textContent = t.concept;

      card.appendChild(topRow);
      card.appendChild(concept);

      card.addEventListener('click', () => {
        saveConfigPatch({
          themeName: name,
          accentColor: t.primary,
          customVideo: t.wallpaperVideo || '',
          customWp: t.wallpaper || '',
          wpEnabled: Boolean(t.wallpaper || t.wallpaperVideo || name !== 'Midnight Obsidian'),
          wpMode: t.wallpaperVideo ? 'video' : 'image'
        }).then(() => {
          renderPresetCards();
          showToast(`Đã chuyển sang giao diện ${name}`);
        });
      });

      grid.appendChild(card);
    }
  }

  function renderMediaLists() {
    const bundledList = $('bundled-media-list');
    if (bundledList) {
      bundledList.textContent = '';
      for (const v of BUNDLED_VIDEOS) {
        bundledList.appendChild(makeMediaRow(`[Video] ${v.label}`, v.url, 'video', false));
      }
      for (const im of BUNDLED_IMAGES) {
        bundledList.appendChild(makeMediaRow(`[Ảnh] ${im.label}`, im.url, 'image', false));
      }
    }

    const renderGroup = (elId, arr, kind) => {
      const box = $(elId);
      if (!box) return;
      box.textContent = '';
      if (!Array.isArray(arr) || arr.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'ctrl-sub';
        empty.textContent = daemonAlive ? 'Chưa có tệp nào trong user_media/' : 'Cần bật Daemon để đọc user_media/';
        box.appendChild(empty);
        return;
      }
      for (const entry of arr) {
        box.appendChild(makeMediaRow(entry.name || entry.fileName, entry.url, kind, true));
      }
    };

    renderGroup('user-videos-list', userMedia.videos, 'video');
    renderGroup('user-images-list', userMedia.images, 'image');
    renderGroup('user-audios-list', userMedia.audios, 'audio');

    const readout = $('active-media-readout');
    if (readout) {
      const vidLabel = config.customVideo ? HC.deriveMediaName(config.customVideo) : 'Theo Preset';
      const imgLabel = config.customWp ? HC.deriveMediaName(config.customWp) : 'Theo Preset';
      readout.textContent = `Video: ${vidLabel} • Ảnh: ${imgLabel}`;
    }
  }

  function makeMediaRow(label, relUrl, kind, allowDelete) {
    const row = document.createElement('div');
    row.className = 'media-item';

    const left = document.createElement('span');
    left.textContent = label;
    left.style.overflow = 'hidden';
    left.style.textOverflow = 'ellipsis';
    left.style.whiteSpace = 'nowrap';

    const actions = document.createElement('div');
    actions.style.display = 'flex';
    actions.style.gap = '6px';
    actions.style.flexShrink = '0';

    const useBtn = document.createElement('button');
    useBtn.className = 'btn-sm';
    useBtn.type = 'button';

    if (kind === 'audio') {
      useBtn.textContent = '▶ Phát thử';
      useBtn.addEventListener('click', () => playVoiceUrl(`${DAEMON_BASE}/${relUrl}`));
    } else {
      const curRel = kind === 'video' ? config.customVideo : config.customWp;
      const isActive = HC.canonicalKey(curRel) === HC.canonicalKey(relUrl);
      useBtn.textContent = isActive ? '✓ Đang dùng' : 'Dùng';
      if (isActive) useBtn.style.borderColor = 'var(--hydro-primary)';
      useBtn.addEventListener('click', () => {
        const patch = kind === 'video'
          ? { customVideo: relUrl, wpEnabled: true, wpMode: 'video' }
          : { customWp: relUrl, wpEnabled: true, wpMode: 'image' };
        saveConfigPatch(patch).then(() => {
          renderMediaLists();
          showToast(`Đã áp dụng ${label}`);
        });
      });
    }
    actions.appendChild(useBtn);

    if (allowDelete && daemonAlive) {
      const delBtn = document.createElement('button');
      delBtn.className = 'btn-danger';
      delBtn.type = 'button';
      delBtn.textContent = 'Xóa';
      delBtn.addEventListener('click', async () => {
        try {
          const r = await fetch(`${DAEMON_BASE}/delete_media`, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ url: relUrl })
          });
          if (r.ok) {
            const d = await r.json();
            if (d.media) userMedia = d.media;
            await refreshDaemonState(false);
            showToast(`Đã xóa ${label}`);
          }
        } catch {
          showToast('Lỗi kết nối Daemon khi xóa tệp');
        }
      });
      actions.appendChild(delBtn);
    }

    row.appendChild(left);
    row.appendChild(actions);
    return row;
  }

  function syncControlsFromConfig() {
    const engineSel = $('engine-select');
    if (engineSel) engineSel.value = config.searchEngine || 'google';

    $('cfg-accent-color').value = config.accentColor || '#38bdf8';
    $('cfg-wp-enabled').checked = config.wpEnabled !== false;
    $('cfg-wp-mode').value = config.wpMode || 'video';
    $('cfg-dimming').value = String(config.dimming ?? 32);
    $('val-dimming').textContent = `${config.dimming ?? 32}%`;
    $('cfg-glass-blur').value = String(config.glassBlur ?? 8);
    $('val-glass-blur').textContent = `${config.glassBlur ?? 8}px`;
    $('cfg-clock24h').checked = config.clock24h !== false;

    $('cfg-overlay-scope').value = config.overlayScope || 'chrome_bar';
    $('cfg-overlay-opacity').value = String(config.overlayOpacity ?? 34);
    $('val-overlay-opacity').textContent = `${config.overlayOpacity ?? 34}%`;
    $('cfg-overlay-toolbar').value = String(config.overlayToolbarPx ?? 124);
    $('val-overlay-toolbar').textContent = `${config.overlayToolbarPx ?? 124}px`;
    $('cfg-overlay-fill').value = config.overlayFill || 'scale';
    $('cfg-smart-glow').checked = config.overlaySmartGlow !== false;
    $('cfg-autopause').checked = config.overlayAutoPause !== false;
    $('cfg-dwm-border').checked = config.dwmBorderEnabled !== false;

    $('cfg-boot-mode').value = config.bootMode || 'session';
    $('cfg-sketch-reveal').checked = config.sketchReveal !== false;
    $('cfg-tawa-greeting').checked = config.tawaGreeting !== false;
    const gList = Array.isArray(config.customGreetings) ? config.customGreetings : HC.DEFAULT_CONFIG.customGreetings;
    $('cfg-greetings-text').value = gList.join('\n');

    $('cfg-voice-enabled').checked = config.taskVoiceEnabled !== false;
    $('cfg-voice-vol').value = String(config.taskVoiceVol ?? 75);
    $('val-voice-vol').textContent = `${config.taskVoiceVol ?? 75}%`;
    $('cfg-web-scrollbars').checked = config.webScrollbars !== false;
    $('cfg-web-dark-glass').checked = Boolean(config.webDarkGlass);

    renderPresetCards();
  }

  function playVoiceUrl(customUrl) {
    if (!daemonAlive) {
      showToast('Cần khởi động Daemon để phát Voice MP3');
      return;
    }
    if (currentPreviewAudio) {
      try { currentPreviewAudio.pause(); } catch {}
    }
    let url = customUrl;
    if (!url) {
      const audios = Array.isArray(userMedia.audios) ? userMedia.audios : [];
      if (audios.length > 0) {
        const pick = audios[Math.floor(Math.random() * audios.length)];
        url = `${DAEMON_BASE}/${pick.url}`;
      } else {
        const n = 1 + Math.floor(Math.random() * 4);
        url = `${DAEMON_BASE}/assets/voice/tawa_voice${n}.mp3`;
      }
    }
    const audio = new Audio(url);
    audio.volume = Math.max(0, Math.min(1, Number(config.taskVoiceVol ?? 75) / 100));
    currentPreviewAudio = audio;
    audio.play().catch(() => showToast('Không thể phát âm thanh'));
  }

  function openStudio(tabName = 'themes') {
    $('studio-backdrop')?.classList.add('open');
    switchStudioTab(tabName);
    syncControlsFromConfig();
    renderMediaLists();
  }

  function closeStudio() {
    $('studio-backdrop')?.classList.remove('open');
  }

  function switchStudioTab(tabName) {
    document.querySelectorAll('#studio-tabs .studio-tab').forEach((btn) => {
      btn.classList.toggle('active', btn.dataset.tab === tabName);
    });
    document.querySelectorAll('.studio-panel').forEach((panel) => {
      panel.classList.toggle('active', panel.dataset.panel === tabName);
    });
  }

  async function runBootSequence(force = false) {
    if (!EFFECTS) return;
    const mode = config.bootMode || 'session';
    if (!force) {
      if (mode === 'off') return;
      if (mode === 'session') {
        try {
          if (chrome.storage && chrome.storage.session) {
            const s = await chrome.storage.session.get('hydroBootShown');
            if (s && s.hydroBootShown) return;
            await chrome.storage.session.set({ hydroBootShown: true });
          }
        } catch {}
      }
    }

    EFFECTS.launchBootHud({
      baseUrl: DAEMON_BASE,
      force: true,
      onFinished: () => {
        if (config.sketchReveal !== false) {
          const { data } = HC.themeForConfig(config);
          initialRevealPending = false;
          runSketchRevealSafe(null, data.bgPosition);
        }
      }
    });
  }

  function bindEvents() {
    $('btn-open-studio')?.addEventListener('click', () => openStudio('themes'));
    $('btn-active-theme')?.addEventListener('click', () => openStudio('themes'));
    $('btn-close-studio')?.addEventListener('click', closeStudio);
    $('studio-backdrop')?.addEventListener('click', (e) => {
      if (e.target === $('studio-backdrop')) closeStudio();
    });

    $('btn-daemon-status')?.addEventListener('click', async () => {
      showToast('Đang kiểm tra / đánh thức Daemon...');
      await refreshDaemonState(true);
      showToast(daemonAlive ? 'Daemon đã kết nối!' : 'Chưa bật được Daemon — hãy chạy install-win.ps1');
    });

    $('btn-sync-daemon')?.addEventListener('click', () => {
      refreshDaemonState(true).then(() => showToast('Đã đồng bộ cấu hình'));
    });

    $('btn-wake-daemon')?.addEventListener('click', () => {
      refreshDaemonState(true).then(() => showToast(daemonAlive ? 'Daemon đã chạy!' : 'Không tìm thấy Native Host — xem hướng dẫn cài đặt'));
    });

    $('btn-refresh-overlay')?.addEventListener('click', async () => {
      if (!daemonAlive) return showToast('Daemon chưa chạy');
      await fetch(`${DAEMON_BASE}/action`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ cmd: 'refresh_overlay' })
      }).catch(() => {});
      showToast('Đã làm mới Direct3D 11 Overlay');
    });

    $('btn-boot-replay')?.addEventListener('click', () => runBootSequence(true));
    $('btn-test-boot')?.addEventListener('click', () => {
      closeStudio();
      runBootSequence(true);
    });

    $('btn-sketch-replay')?.addEventListener('click', () => {
      const { data } = HC.themeForConfig(config);
      runSketchRevealSafe(null, data.bgPosition);
    });
    $('btn-test-sketch')?.addEventListener('click', () => {
      closeStudio();
      const { data } = HC.themeForConfig(config);
      runSketchRevealSafe(null, data.bgPosition);
    });

    $('btn-voice-test')?.addEventListener('click', () => playVoiceUrl(''));
    $('btn-test-voice-modal')?.addEventListener('click', () => playVoiceUrl(''));

    document.querySelectorAll('#studio-tabs .studio-tab').forEach((btn) => {
      btn.addEventListener('click', () => switchStudioTab(btn.dataset.tab));
    });

    // Search form
    $('engine-select')?.addEventListener('change', (e) => {
      saveConfigPatch({ searchEngine: e.target.value });
    });

    $('search-form')?.addEventListener('submit', (e) => {
      e.preventDefault();
      const raw = ($('search-input')?.value || '').trim();
      if (!raw) return;
      if (/^https?:\/\//i.test(raw)) {
        window.location.href = raw;
        return;
      }
      if (!raw.includes(' ') && /^[\w-]+(\.[\w-]+)+(:\d+)?(\/.*)?$/.test(raw)) {
        window.location.href = `https://${raw}`;
        return;
      }
      const engine = $('engine-select')?.value || config.searchEngine || 'google';
      const builder = SEARCH_URLS[engine] || SEARCH_URLS.google;
      window.location.href = builder(raw);
    });

    // Shortcuts Modal
    $('btn-add-shortcut')?.addEventListener('click', () => {
      $('sc-title').value = '';
      $('sc-url').value = '';
      $('shortcut-backdrop').classList.add('open');
      $('sc-title').focus();
    });
    $('btn-cancel-shortcut')?.addEventListener('click', () => $('shortcut-backdrop').classList.remove('open'));
    $('shortcut-backdrop')?.addEventListener('click', (e) => {
      if (e.target === $('shortcut-backdrop')) $('shortcut-backdrop').classList.remove('open');
    });
    $('shortcut-form')?.addEventListener('submit', (e) => {
      e.preventDefault();
      const title = $('sc-title').value.trim();
      let url = $('sc-url').value.trim();
      if (!title || !url) return;
      if (!/^https?:\/\//i.test(url)) url = `https://${url}`;
      const baseList = Array.isArray(config.customShortcuts) && config.customShortcuts.length > 0
        ? [...config.customShortcuts]
        : [...HC.DEFAULT_SHORTCUTS];
      baseList.push({ title, url });
      $('shortcut-backdrop').classList.remove('open');
      saveConfigPatch({ customShortcuts: baseList }).then(() => {
        renderShortcuts();
        showToast(`Đã thêm lối tắt "${title}"`);
      });
    });

    // Appearance controls
    $('cfg-accent-color')?.addEventListener('change', (e) => saveConfigPatch({ accentColor: e.target.value }));
    $('btn-reset-accent')?.addEventListener('click', () => {
      const { data } = HC.themeForConfig(config);
      saveConfigPatch({ accentColor: data.primary });
    });
    $('cfg-wp-enabled')?.addEventListener('change', (e) => saveConfigPatch({ wpEnabled: e.target.checked }));
    $('cfg-wp-mode')?.addEventListener('change', (e) => saveConfigPatch({ wpMode: e.target.value }));

    $('cfg-dimming')?.addEventListener('input', (e) => {
      $('val-dimming').textContent = `${e.target.value}%`;
    });
    $('cfg-dimming')?.addEventListener('change', (e) => saveConfigPatch({ dimming: Number(e.target.value) }));

    $('cfg-glass-blur')?.addEventListener('input', (e) => {
      $('val-glass-blur').textContent = `${e.target.value}px`;
    });
    $('cfg-glass-blur')?.addEventListener('change', (e) => saveConfigPatch({ glassBlur: Number(e.target.value) }));

    $('cfg-clock24h')?.addEventListener('change', (e) => {
      saveConfigPatch({ clock24h: e.target.checked }).then(updateClock);
    });

    // Media Upload
    $('btn-upload-media')?.addEventListener('click', () => {
      if (!daemonAlive) return showToast('Cần khởi động Daemon để tải tệp lên user_media/');
      $('media-upload-input')?.click();
    });
    $('media-upload-input')?.addEventListener('change', async (e) => {
      const file = e.target.files && e.target.files[0];
      e.target.value = '';
      if (!file) return;
      showToast(`Đang tải lên ${file.name}...`);
      try {
        const res = await fetch(`${DAEMON_BASE}/upload?name=${encodeURIComponent(file.name)}`, {
          method: 'POST',
          body: file
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
          showToast(data.error || 'Tải lên thất bại');
          return;
        }
        if (data.kind === 'video') {
          await saveConfigPatch({ customVideo: data.url, wpEnabled: true, wpMode: 'video' });
        } else if (data.kind === 'image') {
          await saveConfigPatch({ customWp: data.url, wpEnabled: true, wpMode: 'image' });
        }
        await refreshDaemonState(false);
        showToast(data.duplicate ? `Đã dùng lại tệp trùng hash: ${data.name}` : `Đã tải lên ${data.name}`);
      } catch {
        showToast('Không kết nối được Daemon khi upload');
      }
    });

    $('btn-clear-custom-media')?.addEventListener('click', () => {
      const { data } = HC.themeForConfig(config);
      saveConfigPatch({
        customVideo: data.wallpaperVideo || '',
        customWp: data.wallpaper || ''
      }).then(() => {
        renderMediaLists();
        showToast('Đã khôi phục media mặc định của Preset');
      });
    });

    // Overlay controls
    $('cfg-overlay-scope')?.addEventListener('change', (e) => saveConfigPatch({ overlayScope: e.target.value }));
    $('cfg-overlay-opacity')?.addEventListener('input', (e) => {
      $('val-overlay-opacity').textContent = `${e.target.value}%`;
    });
    $('cfg-overlay-opacity')?.addEventListener('change', (e) => saveConfigPatch({ overlayOpacity: Number(e.target.value) }));

    $('cfg-overlay-toolbar')?.addEventListener('input', (e) => {
      $('val-overlay-toolbar').textContent = `${e.target.value}px`;
    });
    $('cfg-overlay-toolbar')?.addEventListener('change', (e) => saveConfigPatch({ overlayToolbarPx: Number(e.target.value) }));

    $('cfg-overlay-fill')?.addEventListener('change', (e) => saveConfigPatch({ overlayFill: e.target.value }));
    $('cfg-smart-glow')?.addEventListener('change', (e) => saveConfigPatch({ overlaySmartGlow: e.target.checked }));
    $('cfg-autopause')?.addEventListener('change', (e) => saveConfigPatch({ overlayAutoPause: e.target.checked }));
    $('cfg-dwm-border')?.addEventListener('change', (e) => saveConfigPatch({ dwmBorderEnabled: e.target.checked }));

    // FX & Voice controls
    $('cfg-boot-mode')?.addEventListener('change', (e) => saveConfigPatch({ bootMode: e.target.value }));
    $('cfg-sketch-reveal')?.addEventListener('change', (e) => saveConfigPatch({ sketchReveal: e.target.checked }));
    $('cfg-tawa-greeting')?.addEventListener('change', (e) => saveConfigPatch({ tawaGreeting: e.target.checked }));
    $('btn-save-greetings')?.addEventListener('click', () => {
      const lines = ($('cfg-greetings-text')?.value || '')
        .split(/\r?\n/)
        .map((s) => s.trim())
        .filter(Boolean);
      activeGreetingText = lines[0] || '';
      saveConfigPatch({ customGreetings: lines.length ? lines : HC.DEFAULT_CONFIG.customGreetings })
        .then(() => showToast('Đã lưu danh sách lời chào'));
    });

    $('cfg-voice-enabled')?.addEventListener('change', (e) => saveConfigPatch({ taskVoiceEnabled: e.target.checked }));
    $('cfg-voice-vol')?.addEventListener('input', (e) => {
      $('val-voice-vol').textContent = `${e.target.value}%`;
    });
    $('cfg-voice-vol')?.addEventListener('change', (e) => saveConfigPatch({ taskVoiceVol: Number(e.target.value) }));
    $('cfg-web-scrollbars')?.addEventListener('change', (e) => saveConfigPatch({ webScrollbars: e.target.checked }));
    $('cfg-web-dark-glass')?.addEventListener('change', (e) => saveConfigPatch({ webDarkGlass: e.target.checked }));

    // Export / Import / Reset
    $('btn-export-cfg')?.addEventListener('click', () => {
      const blob = new Blob([JSON.stringify(config, null, 2)], { type: 'application/json' });
      const a = document.createElement('a');
      a.href = URL.createObjectURL(blob);
      a.download = 'hydro-chrome-config.json';
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 1000);
    });

    $('btn-import-cfg')?.addEventListener('click', () => $('import-cfg-input')?.click());
    $('import-cfg-input')?.addEventListener('change', async (e) => {
      const file = e.target.files && e.target.files[0];
      e.target.value = '';
      if (!file) return;
      try {
        const parsed = JSON.parse(await file.text());
        if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
          await saveConfigPatch(parsed);
          await renderShortcuts();
          showToast('Đã nhập cấu hình thành công');
        }
      } catch {
        showToast('Tệp JSON không hợp lệ');
      }
    });

    $('btn-reset-all')?.addEventListener('click', () => {
      activeGreetingText = '';
      saveConfigPatch({ ...HC.DEFAULT_CONFIG }).then(() => {
        renderShortcuts();
        showToast('Đã đặt lại cấu hình mặc định');
      });
    });

    // Global keyboard shortcut Ctrl+Shift+H & Escape
    window.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') {
        if ($('shortcut-backdrop')?.classList.contains('open')) {
          $('shortcut-backdrop').classList.remove('open');
        } else if ($('studio-backdrop')?.classList.contains('open')) {
          closeStudio();
        }
      } else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'h') {
        e.preventDefault();
        if ($('studio-backdrop')?.classList.contains('open')) closeStudio();
        else openStudio('themes');
      }
    });
  }

  async function init() {
    try {
      const res = await chrome.storage.local.get('hydroConfig');
      if (res && res.hydroConfig) {
        config = { ...HC.DEFAULT_CONFIG, ...res.hydroConfig };
      }
    } catch {}

    pickGreeting();
    updateClock();
    setInterval(updateClock, 1000);
    bindEvents();
    applyThemeAndBackground(false);
    syncControlsFromConfig();
    await renderShortcuts();

    if (window.location.hash === '#studio') {
      openStudio('themes');
    }

    await runBootSequence(false);
    await refreshDaemonState(true);
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init, { once: true });
  } else {
    init();
  }
})();
