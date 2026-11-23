// pywebview köprüsünün Tauri karşılığı: arayüz kodu değişmeden `window.pywebview.api.<sayfa>.<metot>(...)` çağırır.
// __HARITA__: pencerenin arka ucunun açtığı metotlar ({ad: 0 | {...}}), Rust pencereyi kurarken yazar.
(() => {
  const cagir = (yol, args) => window.__TAURI_INTERNALS__.invoke('kopru', { yol, args });
  const kur = (h, on) => Object.fromEntries(Object.entries(h).map(([k, v]) =>
    [k, v === 0 ? (...a) => cagir(on + k, a) : kur(v, on + k + '.')]));
  window.pywebview = { api: kur(__HARITA__, ''), platform: 'tauri' };
  addEventListener('DOMContentLoaded', () => setTimeout(() => dispatchEvent(new Event('pywebviewready'))));
})();
