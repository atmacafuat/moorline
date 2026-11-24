// pywebview köprüsünün Tauri karşılığı: arayüz kodu değişmeden `window.pywebview.api.<sayfa>.<metot>(...)` çağırır.
// __HARITA__: pencerenin arka ucunun açtığı metotlar ({ad: 0 | {...}}), Rust pencereyi kurarken yazar.
(() => {
  const cagir = (yol, args) => window.__TAURI_INTERNALS__.invoke('kopru', { yol, args });
  const kur = (h, on) => Object.fromEntries(Object.entries(h).map(([k, v]) =>
    [k, v === 0 ? (...a) => cagir(on + k, a) : kur(v, on + k + '.')]));
  window.pywebview = { api: kur(__HARITA__, ''), platform: 'tauri' };
  // Bırakılan dosyaların tam yolu (pywebview'deki gibi WebView2 ek nesneleriyle): Rust okur, yerel Wake seçicisine iletir.
  // Geçersiz çağrı anahtarı: Tauri sessizce yok sayar, yalnız bizim dinleyicimiz alır.
  addEventListener('drop', e => {
    const f = e.dataTransfer?.files;
    if (f?.length) window.chrome?.webview?.postMessageWithAdditionalObjects?.(JSON.stringify({
      cmd: 'birak', callback: 0, error: 0, payload: { x: e.clientX, y: e.clientY }, __TAURI_INVOKE_KEY__: 'moorline-birak' }), f);
  }, true);
  addEventListener('DOMContentLoaded', () => setTimeout(() => dispatchEvent(new Event('pywebviewready'))));
})();
