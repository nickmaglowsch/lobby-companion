(() => {
  if (window.__lcVol) return;
  let k = __K__;
  const clamp = (v) => Math.min(1, Math.max(0, v));
  const P = HTMLMediaElement.prototype;
  const d = Object.getOwnPropertyDescriptor(P, "volume");
  const want = new WeakMap();
  const seen = new Set();
  const put = (m) => {
    try {
      if (!want.has(m)) { want.set(m, d.get.call(m)); seen.add(new WeakRef(m)); }
      d.set.call(m, clamp(want.get(m) * k));
    } catch (e) {}
  };
  Object.defineProperty(P, "volume", {
    configurable: true, enumerable: true,
    get() { return want.has(this) ? want.get(this) : d.get.call(this); },
    set(v) {
      if (typeof v !== "number" || !(v >= 0 && v <= 1)) return d.set.call(this, v);
      if (!want.has(this)) seen.add(new WeakRef(this));
      want.set(this, v);
      d.set.call(this, clamp(v * k));
    },
  });
  const play = P.play;
  P.play = function () { put(this); return play.apply(this, arguments); };
  document.addEventListener("play", (e) => { if (e.target instanceof HTMLMediaElement) put(e.target); }, true);
  const gains = new Set();
  const B = window.BaseAudioContext && BaseAudioContext.prototype;
  const dd = B && Object.getOwnPropertyDescriptor(B, "destination");
  if (dd && dd.get) {
    const own = new WeakMap();
    Object.defineProperty(B, "destination", {
      configurable: true, enumerable: true,
      get() {
        const real = dd.get.call(this);
        if (window.OfflineAudioContext && this instanceof OfflineAudioContext) return real;
        let g = own.get(this);
        if (!g) {
          try {
            g = this.createGain();
            g.gain.value = k;
            g.connect(real);
            Object.defineProperty(g, "maxChannelCount", { get: () => real.maxChannelCount });
            own.set(this, g);
            gains.add(new WeakRef(g));
          } catch (e) { return real; }
        }
        return g;
      },
    });
  }
  const tell = (w) => { try { w.postMessage({ __lcVolume: k }, "*"); } catch (e) {} };
  const set = (v) => {
    if (typeof v !== "number" || !(v >= 0 && v <= 1)) return;
    k = v;
    document.querySelectorAll("video, audio").forEach(put);
    for (const r of seen) { const m = r.deref(); if (m) put(m); else seen.delete(r); }
    for (const r of gains) { const g = r.deref(); if (g) g.gain.value = k; else gains.delete(r); }
    for (let i = 0; i < window.frames.length; i++) tell(window.frames[i]);
  };
  window.addEventListener("message", (e) => {
    const m = e.data;
    if (!m || typeof m !== "object") return;
    if ("__lcVolume" in m && e.source === window.parent && window.parent !== window) set(+m.__lcVolume);
    if (m.__lcAsk === 1 && e.source) tell(e.source);
  });
  if (window.parent !== window) { try { window.parent.postMessage({ __lcAsk: 1 }, "*"); } catch (e) {} }
  Object.defineProperty(window, "__lcVol", { value: set });
})();
