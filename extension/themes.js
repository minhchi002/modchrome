(() => {
  const DAEMON_BASE = 'http://127.0.0.1:47821';
  const NATIVE_HOST = 'com.hydro.chrome.theme';

  const THEMES = {
    'One Piece Sunny': {
      concept: 'Thousand Sunny Live MP4 • Ocean Cyan & Solar Amber',
      primary: '#38bdf8',
      secondary: '#fbbf24',
      glow: 'rgba(56, 189, 248, 0.30)',
      secondaryGlow: 'rgba(251, 191, 36, 0.20)',
      overlayRgb: '5, 11, 22',
      bgPosition: 'center center',
      frameBg: 'linear-gradient(135deg, rgba(56, 189, 248, 0.78) 0%, rgba(251, 191, 36, 0.58) 52%, rgba(14, 165, 233, 0.72) 100%)',
      cardBg: 'rgba(8, 15, 30, 0.72)',
      modalBg: 'rgba(7, 12, 24, 0.96)',
      inputCardBg: 'linear-gradient(145deg, rgba(10, 18, 36, 0.84) 0%, rgba(6, 10, 20, 0.90) 100%)',
      borderColor: 'rgba(56, 189, 248, 0.36)',
      wallpaper: 'assets/images/wlop_cosmic_2k.webp',
      wallpaperVideo: 'assets/videos/vidlff.mp4',
      isOrnament: true,
      swatch: ['#38bdf8', '#fbbf24', '#060c1a']
    },
    'Furina Live': {
      concept: 'Hydro Focalors Animated MP4 • Deep Ocean Crystal',
      primary: '#38bdf8',
      secondary: '#e2e8f0',
      glow: 'rgba(56, 189, 248, 0.28)',
      secondaryGlow: 'rgba(186, 230, 253, 0.18)',
      overlayRgb: '5, 8, 16',
      bgPosition: 'center 35%',
      frameBg: 'linear-gradient(135deg, rgba(56, 189, 248, 0.74) 0%, rgba(226, 232, 240, 0.45) 50%, rgba(14, 165, 233, 0.68) 100%)',
      cardBg: 'rgba(8, 12, 22, 0.72)',
      modalBg: 'rgba(8, 11, 19, 0.96)',
      inputCardBg: 'linear-gradient(145deg, rgba(10, 15, 28, 0.86) 0%, rgba(6, 9, 18, 0.92) 100%)',
      borderColor: 'rgba(148, 197, 255, 0.34)',
      wallpaper: 'assets/images/furina-poster.webp',
      wallpaperVideo: 'assets/videos/furina_live.mp4',
      isOrnament: false,
      swatch: ['#38bdf8', '#bae6fd', '#05080f']
    },
    'Gemini-chan Live': {
      concept: 'Snowy Violet MP4 • Starfield Boot & Tawa Voice',
      primary: '#c084fc',
      secondary: '#f472b6',
      glow: 'rgba(192, 132, 252, 0.30)',
      secondaryGlow: 'rgba(244, 114, 182, 0.20)',
      overlayRgb: '10, 8, 20',
      bgPosition: 'center 30%',
      frameBg: 'linear-gradient(135deg, rgba(192, 132, 252, 0.76) 0%, rgba(244, 114, 182, 0.54) 50%, rgba(139, 92, 246, 0.70) 100%)',
      cardBg: 'rgba(15, 12, 28, 0.74)',
      modalBg: 'rgba(11, 9, 22, 0.96)',
      inputCardBg: 'linear-gradient(145deg, rgba(16, 12, 30, 0.86) 0%, rgba(9, 7, 18, 0.92) 100%)',
      borderColor: 'rgba(192, 132, 252, 0.36)',
      wallpaper: 'assets/images/geminichan-poster.webp',
      wallpaperVideo: 'assets/videos/geminichan_live.mp4',
      isOrnament: false,
      swatch: ['#c084fc', '#f472b6', '#0a0814']
    },
    'WLOP Cosmic': {
      concept: 'Cosmic Violin & Starlight • Filigree Ornament Glass',
      primary: '#fbbf24',
      secondary: '#38bdf8',
      glow: 'rgba(251, 191, 36, 0.28)',
      secondaryGlow: 'rgba(56, 189, 248, 0.22)',
      overlayRgb: '4, 8, 18',
      bgPosition: 'center center',
      frameBg: 'linear-gradient(135deg, rgba(251, 191, 36, 0.80) 0%, rgba(56, 189, 248, 0.60) 50%, rgba(245, 158, 11, 0.72) 100%)',
      cardBg: 'rgba(8, 15, 32, 0.74)',
      modalBg: 'rgba(8, 14, 28, 0.96)',
      inputCardBg: 'linear-gradient(145deg, rgba(8, 16, 34, 0.86) 0%, rgba(5, 10, 22, 0.92) 100%)',
      borderColor: 'rgba(251, 191, 36, 0.38)',
      wallpaper: 'assets/images/wlop_cosmic_2k.webp',
      wallpaperVideo: '',
      isOrnament: true,
      swatch: ['#fbbf24', '#38bdf8', '#040812']
    },
    'Sasuke Sharingan': {
      concept: 'Eternal Mangekyou & Rinnegan • Crimson Violet Surge',
      primary: '#ef4444',
      secondary: '#a855f7',
      glow: 'rgba(239, 68, 68, 0.30)',
      secondaryGlow: 'rgba(168, 85, 247, 0.22)',
      overlayRgb: '14, 5, 10',
      bgPosition: 'center center',
      frameBg: 'linear-gradient(135deg, rgba(239, 68, 68, 0.78) 0%, rgba(168, 85, 247, 0.58) 52%, rgba(220, 38, 38, 0.72) 100%)',
      cardBg: 'rgba(20, 8, 14, 0.76)',
      modalBg: 'rgba(14, 6, 10, 0.96)',
      inputCardBg: 'linear-gradient(145deg, rgba(24, 9, 16, 0.88) 0%, rgba(12, 5, 10, 0.93) 100%)',
      borderColor: 'rgba(239, 68, 68, 0.38)',
      wallpaper: 'assets/images/sasuke_sharingan_rinnegan_hd.png',
      wallpaperVideo: 'assets/videos/sasuke_sharingan_rinnegan_live.mp4',
      isOrnament: false,
      swatch: ['#ef4444', '#a855f7', '#0e050a']
    },
    'Midnight Obsidian': {
      concept: 'Pure CSS Gradient • Zero Media Decode (Ultra-Light)',
      primary: '#a78bfa',
      secondary: '#38bdf8',
      glow: 'rgba(167, 139, 250, 0.26)',
      secondaryGlow: 'rgba(56, 189, 248, 0.18)',
      overlayRgb: '8, 10, 18',
      bgPosition: 'center center',
      frameBg: 'linear-gradient(135deg, rgba(167, 139, 250, 0.68) 0%, rgba(56, 189, 248, 0.48) 100%)',
      pureBg: 'radial-gradient(circle at 75% 25%, rgba(167, 139, 250, 0.22) 0%, transparent 55%), radial-gradient(circle at 20% 80%, rgba(56, 189, 248, 0.16) 0%, transparent 50%), linear-gradient(160deg, #0b0f19 0%, #070910 100%)',
      cardBg: 'rgba(13, 18, 30, 0.78)',
      modalBg: 'rgba(11, 15, 25, 0.96)',
      inputCardBg: 'linear-gradient(145deg, rgba(15, 21, 36, 0.88) 0%, rgba(10, 14, 24, 0.94) 100%)',
      borderColor: 'rgba(167, 139, 250, 0.34)',
      wallpaper: '',
      wallpaperVideo: '',
      isOrnament: false,
      swatch: ['#a78bfa', '#38bdf8', '#070910']
    }
  };

  const DEFAULT_CONFIG = {
    themeName: 'One Piece Sunny',
    accentColor: '#38bdf8',
    wpEnabled: true,
    wpMode: 'video',
    dimming: 32,
    glassBlur: 8,
    inputStyle: 'sync',
    customWp: '',
    customVideo: 'assets/videos/vidlff.mp4',
    bootMode: 'session',
    sketchReveal: true,
    tawaGreeting: true,
    customGreetings: [
      'Chào mừng Sensei quay lại — hôm nay mình mở gì đây?',
      'Hydro Chrome sẵn sàng • Mọi ý tưởng bắt đầu từ một tab mới.'
    ],
    taskVoiceEnabled: true,
    taskVoiceVol: 75,
    overlayScope: 'chrome_bar',
    overlayOpacity: 34,
    overlayFill: 'scale',
    overlaySmartGlow: true,
    overlayAutoPause: true,
    overlayToolbarPx: 124,
    dwmBorderEnabled: true,
    webScrollbars: true,
    webDarkGlass: false,
    clock24h: true,
    searchEngine: 'google',
    customShortcuts: []
  };

  const DEFAULT_SHORTCUTS = [
    { title: 'YouTube', url: 'https://www.youtube.com' },
    { title: 'GitHub', url: 'https://github.com' },
    { title: 'ChatGPT', url: 'https://chatgpt.com' },
    { title: 'Gmail', url: 'https://mail.google.com' },
    { title: 'Google Drive', url: 'https://drive.google.com' },
    { title: 'Translate', url: 'https://translate.google.com' }
  ];

  function resolveMediaUrl(relOrAbs, daemonAlive = true) {
    if (!relOrAbs) return '';
    const s = String(relOrAbs).trim();
    if (!s) return '';
    if (/^(https?:|data:|blob:|chrome-extension:)/i.test(s)) return s;
    const clean = s.replace(/^\.\//, '').replace(/^\/+/, '');
    if (daemonAlive) {
      return `${DAEMON_BASE}/${clean}`;
    }
    return '';
  }

  function themeForConfig(cfg) {
    const name = cfg && THEMES[cfg.themeName] ? cfg.themeName : 'One Piece Sunny';
    return { name, data: THEMES[name] };
  }

  function deriveMediaName(urlOrName, fallback = 'Custom Media') {
    if (!urlOrName) return fallback;
    const s = String(urlOrName).trim().split('?')[0].split('/').pop() || '';
    try {
      const dec = decodeURIComponent(s);
      return dec.replace(/^\d{10,}_/, '') || fallback;
    } catch {
      return s.replace(/^\d{10,}_/, '') || fallback;
    }
  }

  function canonicalKey(urlStr) {
    const s = String(urlStr || '').trim();
    const m = s.match(/(?:^|\/)(user_media\/[^?#]+)/i);
    if (m) {
      try {
        return 'user_media/' + decodeURIComponent(m[1].slice('user_media/'.length));
      } catch {
        return m[1];
      }
    }
    return s;
  }

  window.HYDRO_CHROME = {
    DAEMON_BASE,
    NATIVE_HOST,
    THEMES,
    THEME_KEYS: Object.keys(THEMES),
    DEFAULT_CONFIG,
    DEFAULT_SHORTCUTS,
    resolveMediaUrl,
    themeForConfig,
    deriveMediaName,
    canonicalKey
  };
})();
