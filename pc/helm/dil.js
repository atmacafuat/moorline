/* Arayüz dili. ?dil=tr|en (Rust ekler; yoksa tr). Tablolar: helm/dil-tr.js, helm/dil-en.js (window.DIL.tr / .en), bu dosyadan önce yüklenir.
   t('anahtar', {n: 3}) → metin; {ad} yer tutucuları doldurulur. Eksik anahtar Türkçeye, o da yoksa anahtarın kendisine düşer.
   HTML: data-l="anahtar" (metin), data-la (aria-label), data-lt (title), data-lp (placeholder); dil.js gövde sonunda bir kez uygular. */
(() => {
  const D = window.DIL ||= {};
  const q = new URLSearchParams(location.search).get('dil');
  const dil = q === 'en' ? 'en' : 'tr';
  const t = (k, v) => {
    let s = D[dil]?.[k] ?? D.tr?.[k] ?? k;
    if (v) s = s.replace(/\{(\w+)\}/g, (m, a) => (a in v ? v[a] : m));
    return s;
  };
  const uygula = (kok = document) => {
    for (const [a, p] of [['l', ''], ['la', 'aria-label'], ['lt', 'title'], ['lp', 'placeholder']])
      kok.querySelectorAll(`[data-${a}]`).forEach(e => { const s = t(e.dataset[a]); p ? e.setAttribute(p, s) : (e.textContent = s); });
  };
  document.documentElement.lang = dil;
  window.t = t;
  window.dil = dil;
  window.tUygula = uygula;
  uygula();
})();
