chrome.runtime.onMessage.addListener((msg) => {
  if (!msg || msg.type !== 'hydro-play-voice' || !msg.url) return;
  try {
    const audio = new Audio(msg.url);
    audio.volume = Math.max(0, Math.min(1, Number(msg.vol ?? 0.75)));
    const done = () => {
      try {
        audio.pause();
        audio.removeAttribute('src');
        audio.load();
      } catch {}
      setTimeout(() => {
        chrome.runtime.sendMessage({ type: 'hydro-close-offscreen' });
      }, 250);
    };
    audio.addEventListener('ended', done, { once: true });
    audio.addEventListener('error', done, { once: true });
    audio.play().catch(done);
  } catch {
    chrome.runtime.sendMessage({ type: 'hydro-close-offscreen' });
  }
});
