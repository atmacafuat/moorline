/* Moorline kabuğu (arayüz): ince ray, sayfa kaydı, sayfa geçişi, görünürlük, kapanış kutusu, tema, köprü sayacı, telefon satırı, canlı adacık.
   Sayfa dosyası kendini kaydeder:  Helm.sayfa('ekran', {baslat(kok){...}, gorunur(acik){...}})
   - baslat(kok): sayfa ilk kez açılınca bir kez; kok = <main class="main sayfa" data-sayfa="ekran"> (.ust .sbas/.sarac, .govde)
   - gorunur(acik): pencere görünür VE bu sayfa seçili olunca true; tepsi/küçültme/başka sayfa → false.
     false gelince yoklama, zamanlayıcı, önizleme durur (Helm.gorunur(ad) ile de sorulabilir).
   Köprü: Helm.api('ekran').durum() === window.pywebview.api.ekran.durum(); kabuk: Helm.api('helm').
   Ortak: Helm.seg(el, cb) bölmeli seçici, Helm.sim(ad) ray simgesi, Helm.rz(ad, n) ray rozeti,
   Helm.telefon({d:'bagli'|'uzak'|'bekliyor'|'yok', t:'iPhone · 2 dk'}) başlık altındaki telefon satırı (helm/cihaz.js yazar; tıklayınca Cihazlar), Helm.temaYenile() tema seçicisini işaretler.
   Canlı adacık: Helm.ada('wake', {sayfa:'wake', ikon:'wake', deger:'%42', p:.42, baslik, alt, ton, dugme:{ad, f}}) ekler/günceller, Helm.ada('wake', null) kaldırır;
   Helm.adaFlas({ikon, baslik, alt, ton:'g'}) en çok 2 sn açık gösterir. Ayrıntı: helm/TASARIM.md. */
(() => {
  // hata defteri (denemeler window.__hata'yı okur): yakalanmamış hata, söz reddi, console.error; iptal edilen animasyon hata değil
  const H = window.__hata = [], ce = console.error.bind(console);
  console.error = (...a) => { H.push(a.map(String).join(' ').slice(0, 300)); ce(...a); };
  addEventListener('error', e => H.push(`${e.message} @${(e.filename || '').split('/').pop()}:${e.lineno}`));
  addEventListener('unhandledrejection', e => { if (e.reason?.name === 'AbortError') e.preventDefault(); else H.push('söz: ' + String(e.reason).slice(0, 300)); });
  const SAYFALAR = ['bugun', 'goz', 'wake', 'pano', 'kumanda', 'ekran', 'kamera', 'ses', 'ayarlar'];  // ray sırası (tasarım v3)
  const AD = { bugun: t('kabuk.bugun'), pano: t('kabuk.pano'), goz: t('kabuk.goz'), kumanda: t('kabuk.pc'), ekran: t('kabuk.ekran'), kamera: t('kabuk.kamera'), wake: t('kabuk.wake'), ses: t('kabuk.ses'), ayarlar: t('kabuk.ayarlar') };
  const KABUK_ACAR = ['bugun', 'pano', 'kumanda', 'ekran', 'kamera', 'wake', 'ses'];  // iskeletini kabuğun kurduğu sayfalar (Göz, Ayarlar arayuz.html'de)
  const V = new URLSearchParams(location.search).get('v') || '';
  const AZ = matchMedia('(prefers-reduced-motion: reduce)');
  const tanim = {}, kurulu = new Set(), gorunen = {}, dinleyen = [];
  let etkin = null, pencere = true, acik = SAYFALAR.slice(), TEMA = '', ZORLA = '', cagri = 0;
  let TEL = { d: 'yok', t: t('kabuk.telefon_yok') };
  const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const kok = ad => $(`.sayfa[data-sayfa="${ad}"]`);
  const api = ad => window.pywebview?.api?.[ad];

  // ---- simgeler (taslak "geometrik + denizci" seti; .oz seçilince kırmızı, .ozd kırmızı öz) ----
  const S = {
    bugun: `<circle cx="12" cy="12" r="4"/><path d="M12 2.8v2M12 19.2v2M2.8 12h2M19.2 12h2M5.5 5.5l1.4 1.4M17.1 17.1l1.4 1.4M5.5 18.5l1.4-1.4M17.1 6.9l1.4-1.4"/><circle class="ozd" cx="12" cy="12" r="1.4"/>`,
    pano: `<rect x="5" y="4.5" width="14" height="16.5" rx="2"/><path d="M9 4.5V3h6v1.5M9 10h6M9 14h4"/>`,
    goz: `<path d="M2.2 12C5.6 5.4 18.4 5.4 21.8 12C18.4 18.6 5.6 18.6 2.2 12Z"/><g class="g-bebek"><circle class="oz" cx="12" cy="12" r="3.9"/><rect x="11.1" y="10.2" width="1.8" height="3.6" rx=".9" fill="currentColor" stroke="none"/><circle class="ozd" cx="12" cy="12" r="1.9" stroke="none"/></g>`,
    kumanda: `<path class="p-d1 oz" d="M9.6 3.6a3.4 3.4 0 0 1 4.8 0"/><path class="p-d2 oz" d="M7.6 1.8a6.2 6.2 0 0 1 8.8 0"/><rect x="7.5" y="6.4" width="9" height="15.6" rx="3"/><circle cx="12" cy="11" r="2.5"/><path d="M10.4 17.4h.01M13.6 17.4h.01" stroke-width="2.1"/><circle class="oz tam" cx="12" cy="11" r=".9" stroke="none"/><circle class="ozd" cx="12" cy="11" r="1.1"/>`,
    ekran: `<rect x="2.5" y="5" width="12.5" height="10" rx="2"/><path d="M8.75 15v3.2M6.3 18.4h4.9"/><rect class="e-tel" x="17" y="7.5" width="4.5" height="9.5" rx="1.5"/><rect class="e-pen oz" x="4.8" y="7.4" width="4.6" height="3.8" rx=".9"/><rect class="ozd" x="4.8" y="7.4" width="4.6" height="3.8" rx=".9"/>`,
    kamera: `<g class="k-civ"><circle cx="12" cy="12" r="9.6"/><path d="M6.66 6.66h.01M17.34 6.66h.01M6.66 17.34h.01M17.34 17.34h.01" stroke-width="2"/></g><g clip-path="url(#h-mercek)"><path d="M12 6.4L16.24 15.16M16.84 9.2L11.37 17.25M16.84 14.8L7.14 14.08M12 17.6L7.76 8.84M7.16 14.8L12.63 6.76M7.16 9.2L16.86 9.92"/></g><circle class="oz" cx="12" cy="12" r="5.6"/><circle class="ozd" cx="12" cy="12" r="1.4"/>`,
    wake: `<path d="M13 9.6L3.4 5"/><path d="M13 14.4L3.4 19"/><path class="w-govde oz tam" d="M21 12C19.3 14.2 16.6 14.8 12.8 14.7V9.3C16.6 9.2 19.3 9.8 21 12Z"/><path class="ozd" d="M21 12C19.3 14.2 16.6 14.8 12.8 14.7V9.3C16.6 9.2 19.3 9.8 21 12Z"/>`,
    ses: `<path class="c-kab" d="M14.79 13.96A1.37 1.37 0 0 0 12.05 13.96A2.28 2.28 0 0 0 16.61 13.96A3.76 3.76 0 0 0 9.09 13.96A6.16 6.16 0 0 0 21.4 13.96A10.07 10.07 0 0 0 2.6 8.92L8.08 11.19"/><circle class="ozd" cx="13.42" cy="13.96" r="1.05"/>`,
    ayarlar: `<path d="M4 7h16M4 12h16M4 17h16"/><circle class="a-d a-1" cx="8.5" cy="7" r="2.1"/><circle class="a-d a-2" cx="15.5" cy="12" r="2.1"/><circle class="a-d a-3" cx="10" cy="17" r="2.1"/>`,
  };
  const sim = (ad, c = '') => `<svg class="s s-${ad} ${c}" viewBox="0 0 24 24" aria-hidden="true">${S[ad] || ''}</svg>`;
  document.body.insertAdjacentHTML('afterbegin', '<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs><clipPath id="h-mercek"><circle cx="12" cy="12" r="5.6"/></clipPath></defs></svg>');
  // yaylar: SwiftUI response/damping -> CSS linear() (maketteki tek yay motoru); --yay yumuşak, --sicra sıçramalı
  function yay(t, d) {
    const w = 2 * Math.PI / t, wd = w * Math.sqrt(1 - d * d), T = Math.log(1000) / (d * w), n = 56, p = [];
    for (let i = 0; i <= n; i++) { const x = T * i / n; p.push((1 - Math.exp(-d * w * x) * (Math.cos(wd * x) + (d * w / wd) * Math.sin(wd * x))).toFixed(4)); }
    p[n] = '1'; return [`linear(${p.join(',')})`, T.toFixed(3) + 's'];
  }
  if (CSS.supports('transition-timing-function', 'linear(0, 1)')) {
    const R = document.documentElement.style, [ye, ys] = yay(.42, .88), [se, ss] = yay(.5, .72);
    R.setProperty('--yay', ye); R.setProperty('--yay-s', ys); R.setProperty('--sicra', se); R.setProperty('--sicra-s', ss);
  }

  // ---- ray: simge + ad; Ayarlar en altta, güncelleme onun üstünde ----
  const ray = $('.ray');
  ray.innerHTML = '<i class="ray-bos"></i>';
  // güncelleme düğmesi: Rust Helm.guncel({d: var|iniyor|hazir|hata, s, p, k, sor}) ile yazar; null -> gizli
  ray.insertAdjacentHTML('beforeend', '<button class="gun" hidden><svg viewBox="0 0 24 24" aria-hidden="true"><circle class="g-iz" cx="12" cy="12" r="10.5"/><circle class="g-yay" cx="12" cy="12" r="10.5" pathLength="100"/><path class="g-ok" d="M12 16.5v-9M8 11l4-4 4 4"/><path class="g-tekrar" d="M16.6 9.2A5.2 5.2 0 1 0 17.2 13M17 6.4v3.2h-3.2"/></svg><span class="g-s"></span></button>');
  const gun = $('.gun');
  let GUN = null;
  const HATA = { kur: 'kabuk.guncel_kurulamadi', gecici: 'kabuk.guncel_gecici' };  // GUN.k; yoksa indirme hatası
  async function guncelSor() {
    if ($('.kapanis') || GUN?.d !== 'hazir') return;
    let sat = [];  // süren iş: kapanış kutusundaki satırlar
    try { sat = mesgulSatir(await api('helm')?.mesgul_ayrinti?.()); } catch (e) { console.error(e); }
    if ($('.kapanis') || GUN?.d !== 'hazir') return;
    const k = document.createElement('div'); k.className = 'kapanis';
    k.innerHTML = `<div role="alertdialog" aria-labelledby="kpb"><b id="kpb">${t('kabuk.guncel_hazir', { s: esc(GUN.s) })}</b>${sat.length ? `<p>${sat.join(' · ')}</p>` : ''}<div class="alt"><button class="btn${sat.length ? '' : ' ana'}" data-m="kur">${t('kabuk.yeniden_baslat')}</button><button class="btn ${sat.length ? 'ana' : 'sade'}" data-m="sonra">${t('kabuk.sonra')}</button></div></div>`;
    document.body.appendChild(k); k.querySelector('.ana').focus();
    k.querySelectorAll('[data-m]').forEach(b => b.onclick = () => { if (b.dataset.m === 'kur') api('helm')?.guncel_kur?.(); k.remove(); });
    k.onkeydown = e => { if (e.key === 'Escape') k.remove(); };
  }
  function guncel(v) {
    const once = GUN?.d; GUN = v?.d ? v : null;
    gun.hidden = !GUN; if (!GUN) return;
    gun.dataset.d = GUN.d;
    gun.style.setProperty('--p', GUN.d === 'iniyor' ? GUN.p || 0 : 100);
    gun.querySelector('.g-s').textContent = GUN.d === 'iniyor' ? `${GUN.p || 0}%` : GUN.s;
    gun.setAttribute('aria-label', t({ var: 'kabuk.guncel', iniyor: 'kabuk.guncel_iniyor', hazir: 'kabuk.guncel_hazir', hata: HATA[GUN.k] || 'kabuk.guncel_hata' }[GUN.d], { s: GUN.s }));
    gun.title = gun.getAttribute('aria-label');
    if (GUN.d === 'hata') window.tost?.(gun.title, { tur: 'hata' });
    if (GUN.d === 'hazir' && (once === 'iniyor' || GUN.sor)) guncelSor();
  }
  gun.onclick = () => { if (GUN?.d === 'hazir') guncelSor(); else if (GUN?.d === 'var' || GUN?.d === 'hata') api('helm')?.guncel_indir?.(); };
  for (const ad of SAYFALAR) {
    const b = document.createElement('button');
    b.className = 'rd'; b.dataset.s = ad; b.setAttribute('aria-label', AD[ad]);
    b.innerHTML = sim(ad) + `<span class="re" aria-hidden="true">${AD[ad]}</span>` + (ad === 'ayarlar' ? '' : '<span class="rz"></span>');
    b.onclick = () => git(ad);
    if (ad === 'ayarlar') ray.appendChild(b); else ray.insertBefore(b, $('.ray-bos'));
  }

  // ---- sayfa iskeletleri: başlık (ad + alt satır + telefon satırı + eylemler) ve gövde ----
  for (const ad of KABUK_ACAR) {
    const m = document.createElement('main');
    m.className = 'main sayfa'; m.dataset.sayfa = ad; m.hidden = true;
    m.innerHTML = `<header class="ust"><div class="sbas"><b>${AD[ad]}</b><small></small></div><div class="sarac"></div></header><div class="govde"></div>`;
    $('#sahne').appendChild(m);
  }
  const ROZET = '<span class="rozet" data-d="yok"><i class="rn"></i><span class="rt"></span></span>';
  $$('.sayfa>.ust').forEach(u => { if (!u.querySelector('.rozet')) (u.querySelector('.sbas') || u).insertAdjacentHTML('beforeend', ROZET); });
  function rozetCiz() { $$('.rozet').forEach(r => { r.dataset.d = TEL.d; r.dataset.pil = TEL.p || ''; r.querySelector('.rt').textContent = TEL.t; }); }
  rozetCiz();

  // ---- alt solma: gövde aşağıda içerik saklıyorsa ----
  function tasarla(g) { if (g) g.classList.toggle('tasar', g.scrollHeight - g.clientHeight - g.scrollTop > 24); }
  const izle = new ResizeObserver(es => es.forEach(e => tasarla(e.target.closest?.('.govde') || e.target)));
  function govdeIzle(g) {
    if (!g || g._iz) return; g._iz = 1;
    g.addEventListener('scroll', () => tasarla(g), { passive: true });
    izle.observe(g); new MutationObserver(() => tasarla(g)).observe(g, { childList: true, subtree: true });
  }

  function kur(ad) {
    if (kurulu.has(ad) || !tanim[ad]) return;
    kurulu.add(ad);
    try { tanim[ad].baslat?.(kok(ad)); } catch (e) { console.error(ad, e); }
    govdeIzle(kok(ad)?.querySelector('.govde'));
    kok(ad)?.querySelectorAll('.seg').forEach(s => s._yer?.());
  }
  // görünmezken animasyonlar durur (arayuz.html [data-dinlen]); WebView gizli pencerede de 'visible' diyebiliyor
  const dinlen = () => document.documentElement.toggleAttribute('data-dinlen', !pencere || document.hidden);
  document.addEventListener('visibilitychange', dinlen);
  function bildir() {
    for (const ad of acik) {
      const b = pencere && etkin === ad;
      if (gorunen[ad] === b) continue;
      gorunen[ad] = b;
      if (kurulu.has(ad)) try { tanim[ad].gorunur?.(b); } catch (e) { console.error(ad, e); }
    }
    dinleyen.forEach(f => { try { f(); } catch (e) { console.error(e); } });
  }

  // ---- sayfa geçişi: eski sayfa hemen gizlenir, yeni sayfa yayla 8 px yukarı süzülür (yalnız sayfa değişince) ----
  function gecis(eski, yeni) {
    if (eski) eski.hidden = true;
    yeni.classList.remove('gir');
    if (!eski || AZ.matches) return;
    void yeni.offsetWidth; yeni.classList.add('gir');
    clearTimeout(yeni._gt); yeni._gt = setTimeout(() => yeni.classList.remove('gir'), 1200);
  }

  // ---- canlı adacık: tek kapsül; ilgili sayfa açıkken görünmez, birden çok iş varsa 4 sn'de bir döner, içerik boşsa kapanır ----
  const ADA = new Map();
  document.querySelector('.app').insertAdjacentHTML('beforeend', `<div class="ada gone" role="group" aria-label="${t('kabuk.ada')}"><button class="lay ada-c" aria-expanded="false"></button><div class="lay ada-x"></div></div>`);
  const adaEl = $('.ada'), adaC = $('.ada-c'), adaX = $('.ada-x');
  let adaAcik = false, adaK = null, adaTur = 0, adaDon = 0, adaFl = 0, adaV = null;
  const adaIk = i => !i ? '' : i[0] === '<' ? i : S[i] ? sim(i) : `<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><use href="#${esc(i)}"/></svg>`;
  const halka = p => { const r = 6.5, C = 2 * Math.PI * r; return `<svg class="halka" viewBox="0 0 18 18" aria-hidden="true"><circle class="ab" cx="9" cy="9" r="${r}"/><circle class="on" cx="9" cy="9" r="${r}" stroke-dasharray="${C.toFixed(2)}" stroke-dashoffset="${(C * (1 - Math.min(1, Math.max(0, p)))).toFixed(2)}"/></svg>`; };
  const adaAc = v => `<button class="ada-sat" data-a="git"><span class="ada-ik ${esc(v.ton || '')}">${adaIk(v.ikon)}</span><span class="t"><b>${esc(v.baslik || '')}</b><span class="s2">${esc(v.alt || '')}</span></span>${v.deger != null ? `<span class="buyuk">${esc(v.deger)}</span>` : ''}</button>`
    + (v.p != null ? `<div class="ada-cz" style="--p:${+v.p || 0}"><i></i></div>${v.alt2 ? `<div class="ada-alt s2"><span>${esc(v.alt2)}</span><span>${esc(v.hiz || '')}</span></div>` : ''}` : '')
    + (v.dugme ? `<button class="ada-d" data-a="dugme">${esc(v.dugme.ad)}</button>` : '');
  function adaOlc() {
    let w, h, r;
    if (adaAcik) { w = 440; h = adaX.offsetHeight; r = 28; } else { w = Math.max(96, adaC.offsetWidth); h = 34; r = 17; }
    Object.assign(adaEl.style, { width: w + 'px', height: h + 'px', borderRadius: r + 'px' });
    adaEl.classList.toggle('acik', adaAcik); adaC.setAttribute('aria-expanded', adaAcik);
  }
  function adaCiz() {
    if (adaFl) return;
    const L = [...ADA.entries()].filter(([, v]) => v.sayfa !== etkin);
    const cur = L.length ? L[adaTur % L.length] : null;
    if ((cur && cur[0]) !== adaK) { adaK = cur && cur[0]; adaAcik = false; }
    adaV = cur && cur[1];
    const c = adaV ? `<span class="it">${adaV.p != null ? halka(adaV.p) : adaIk(adaV.ikon)}</span>${adaV.deger != null ? `<span class="it num">${esc(adaV.deger)}</span>` : ''}` : '';
    const x = adaV && adaV.baslik ? adaAc(adaV) : '';
    if (adaC.innerHTML !== c) adaC.innerHTML = c;
    if (adaX.innerHTML !== x) adaX.innerHTML = x;
    if (!x) adaAcik = false;  // takılmama: açık içerik boşaldıysa kapan
    adaC.setAttribute('aria-label', adaV ? [adaV.baslik, adaV.deger].filter(v => v != null).join(' ') : '');
    adaEl.classList.toggle('gone', !adaV || !pencere);
    adaOlc();
    const don = L.length > 1 && pencere && !adaAcik;  // dönüş yalnız gerekince; tepside zamanlayıcı yok
    if (don && !adaDon) adaDon = setInterval(() => { adaTur++; adaCiz(); }, 4000);
    else if (!don && adaDon) { clearInterval(adaDon); adaDon = 0; }
  }
  function adaFlas(v, ms = 1800) {
    if (!v) return;
    clearTimeout(adaFl); adaX.innerHTML = adaAc(v); adaAcik = true;
    adaEl.classList.toggle('gone', !pencere); adaOlc();
    adaFl = setTimeout(() => { adaFl = 0; adaAcik = false; adaCiz(); }, Math.min(ms, 2000));
  }
  adaC.onclick = () => { if (!adaV) return; if (adaX.innerHTML.trim()) { adaAcik = !adaAcik; adaCiz(); if (adaAcik) adaX.querySelector('button')?.focus(); } else git(adaV.sayfa); };
  adaX.onclick = e => {
    const b = e.target.closest('[data-a]'); if (!b || !adaV || adaFl) return;
    const v = adaV; adaAcik = false;
    if (b.dataset.a === 'dugme') { try { v.dugme?.f?.(); } catch (er) { console.error(er); } adaCiz(); }
    else if (v.sayfa) git(v.sayfa); else adaCiz();
  };
  adaEl.addEventListener('keydown', e => { if (e.key === 'Escape' && adaAcik) { adaAcik = false; adaCiz(); adaC.focus(); } });
  document.addEventListener('pointerdown', e => { if (adaAcik && !adaFl && !adaEl.contains(e.target)) { adaAcik = false; adaCiz(); } });
  function git(ad, yaz = true) {
    if (!acik.includes(ad)) ad = acik[0];
    if (ad === etkin) return;
    const onceki = etkin, eski = onceki && kok(onceki), yeni = kok(ad);
    etkin = ad;
    $('#app').dataset.sayfa = ad;
    $$('.rd').forEach(b => { const s = b.dataset.s === ad; b.classList.toggle('on', s); b.querySelector('svg.s').classList.toggle('on', s); s ? b.setAttribute('aria-current', 'page') : b.removeAttribute('aria-current'); });
    $$('.sayfa').forEach(s => { if (s !== yeni && s !== eski) s.hidden = true; });
    yeni.hidden = false;
    const g = yeni.querySelector('.govde'); if (g) g.scrollTop = 0;
    kur(ad);
    gecis(eski, yeni);
    yeni.querySelectorAll('.seg').forEach(s => s._yer?.());
    tasarla(g);
    bildir();
    adaCiz();
    if (yaz) api('helm')?.sayfa(ad);
  }

  // ---- bölmeli seçici: <div class="seg"><button data-v=..>..</button>…</div>; kayan hap .sh ----
  function seg(el, cb) {
    if (!el || el._sec) return el;
    const sh = document.createElement('i'); sh.className = 'sh'; el.prepend(sh);
    const bs = () => [...el.querySelectorAll(':scope>button')];
    const yer = (b, anli = true) => {
      if (!b || !b.offsetWidth) return;
      if (!anli) sh.style.transition = 'none';
      sh.style.width = b.offsetWidth + 'px'; sh.style.transform = `translateX(${b.offsetLeft - 2}px)`;
      if (!anli) { void sh.offsetWidth; sh.style.transition = ''; }
    };
    el.addEventListener('click', e => {
      const b = e.target.closest('button'); if (!b || b.parentElement !== el || b.disabled || b.classList.contains('on')) return;
      bs().forEach(x => x.classList.toggle('on', x === b)); yer(b); cb?.(b.dataset.v, b, e);
    });
    el._yer = () => yer(el.querySelector(':scope>button.on'), false);
    el._sec = (v, anli = true) => { const b = bs().find(x => x.dataset.v === v); bs().forEach(x => x.classList.toggle('on', x === b)); if (b) yer(b, anli); else sh.style.width = '0'; };
    new ResizeObserver(() => el._yer()).observe(el);
    return el;
  }

  function tema() {
    const t = ZORLA || TEMA || 'sistem';
    document.documentElement.dataset.tema = t === 'acik' || t === 'sistem' && (location.hash === '#acik' || location.hash !== '#koyu' && matchMedia('(prefers-color-scheme: light)').matches) ? 'acik' : '';
    const ts = $('#temasec');
    if (ts?._sec) ts._sec(TEMA || 'sistem', false);
    else $$('#temasec [data-t]').forEach(b => b.classList.toggle('sel', b.dataset.t === (TEMA || 'sistem')));
  }
  // her köprü çağrısı sayılır (tepside 0 olmalı: tasarim/helm testleri Helm.cagri'yı okur)
  function say(o) {
    for (const k of Object.keys(o)) {
      const f = o[k];
      if (typeof f === 'function') o[k] = (...a) => { cagri++; return f.apply(o, a); };
      else if (f && typeof f === 'object') say(f);
    }
  }
  function yukle(ad) {  // helm/<ad>.css (kabuğun açtığı sayfalar) + helm/<ad>.js
    if (KABUK_ACAR.includes(ad)) { const l = document.createElement('link'); l.rel = 'stylesheet'; l.href = `helm/${ad}.css?v=${V}`; document.head.appendChild(l); }
    const s = document.createElement('script'); s.src = `helm/${ad}.js?v=${V}`; document.body.appendChild(s);
  }

  // kapanış kutusu (kabuk X'e basılınca çağırır): m = {goz: işlenen gönderi, wake: süren aktarım, ekran: 1, kamera: 1} (sayı: eski Göz)
  // "Bitince kapat" yalnız Göz işi varken: Kamera ve İkinci ekran kendiliğinden bitmez; aktarımı beklemez, o sürerken de yok
  const MESGUL = { goz: x => t(x == 1 ? 'kabuk.goz_isleniyor_1' : 'kabuk.goz_isleniyor', { n: esc(x) }), wake: () => t('kabuk.aktarim_suruyor'), kamera: () => t('kabuk.kamera_acik'), ekran: () => t('kabuk.ekran_acik'), ses: () => t('kabuk.ses_caliyor') };
  const mesgulSatir = m => Object.keys(MESGUL).filter(a => m?.[a] > 0).map(a => MESGUL[a](m[a]));
  function kapanisSor(m) {
    if ($('.kapanis')) return;
    if (typeof m !== 'object' || !m) m = { goz: +m || 0 };
    const sat = mesgulSatir(m), g = m.goz > 0 && !(m.wake > 0);
    const k = document.createElement('div'); k.className = 'kapanis';
    k.innerHTML = `<div role="alertdialog" aria-labelledby="kpb"><b id="kpb">${sat.length ? sat.join(' · ') : t('kabuk.kapat')}</b>${g ? `<p>${t('kabuk.kapat_uyari')}</p>` : ''}<div class="alt">${g ? `<button class="btn ana" data-m="bitince">${t('kabuk.bitince')}</button>` : ''}<button class="btn${g ? '' : ' ana'}" data-m="tepsi">${t('kabuk.tepsi')}</button><button class="btn" data-m="simdi">${t('kabuk.tamamen')}</button><button class="btn sade" data-m="vazgec">${t('kabuk.vazgec')}</button></div></div>`;
    document.body.appendChild(k); k.querySelector('.ana').focus();
    k.querySelectorAll('[data-m]').forEach(b => b.onclick = () => { api('helm')?.kapat(b.dataset.m); k.remove(); if (b.dataset.m === 'bitince') window.tost?.(t('kabuk.sira_bitince'), { tur: 'canli' }); });
    k.onkeydown = e => { if (e.key === 'Escape') { api('helm')?.kapat('vazgec'); k.remove(); } };
  }

  // arayüz dili: kaydedilir, dil değiştiyse sayfa yeni dille yeniden yüklenir (tepsi menüsünü Rust kurar)
  document.addEventListener('click', async e => {
    const b = e.target.closest('#dilsec [data-v]'); if (!b) return;
    const r = await api('helm')?.dil?.(b.dataset.v);
    const d = r?.dil || (b.dataset.v === 'sistem' ? window.dil : b.dataset.v);
    if (d !== window.dil) { const u = new URL(location.href); u.searchParams.set('dil', d); location.replace(u); }
  });
  document.addEventListener('click', e => { const b = e.target.closest('#temasec [data-t]'); if (!b) return; TEMA = b.dataset.t; api('helm')?.tema(TEMA); tema(); });
  document.addEventListener('keydown', e => {  // Ctrl+1..8 sayfa, Ctrl+, Ayarlar
    if (!e.ctrlKey || e.altKey || e.shiftKey) return;
    const n = +e.key, liste = SAYFALAR.filter(a => acik.includes(a));
    if (n >= 1 && n <= liste.length) { e.preventDefault(); git(liste[n - 1]); }
    else if (e.key === ',' && acik.includes('ayarlar')) { e.preventDefault(); git('ayarlar'); }
  });
  matchMedia('(prefers-color-scheme: light)').addEventListener('change', tema);
  addEventListener('resize', () => { $$('.sayfa:not([hidden]) .seg').forEach(s => s._yer?.()); });
  document.fonts?.ready.then(() => { $$('.seg').forEach(s => s._yer?.()); });
  tema();
  govdeIzle(kok('goz')?.querySelector('.govde'));

  addEventListener('pywebviewready', async () => {
    say(window.pywebview.api);
    let s = null;
    try { s = await api('helm')?.sayfalar(); } catch (e) { console.error(e); }
    if (s) { acik = SAYFALAR.filter(a => s.sayfalar.includes(a)); TEMA = s.tema || ''; ZORLA = s.tema_zorla || ''; document.title = s.ad; }
    const ds = $('#dilsec'); if (ds) { Helm.seg(ds); ds._sec(s?.dil_secim || 'sistem', false); }
    $$('.rd').forEach(b => { b.hidden = !acik.includes(b.dataset.s); });
    tema();
    acik.filter(a => a !== 'goz').forEach(yukle);
    git(s?.sayfa || acik[0], false);
    try { guncel(await api('helm')?.guncel?.()); } catch { /* eski arka uç: düğme yok */ }
  });

  window.Helm = {
    sayfa(ad, t) { tanim[ad] = t; if (etkin === ad) { kur(ad); gorunen[ad] = undefined; bildir(); } },
    git,
    gorunur: ad => pencere && etkin === ad,
    degisti: f => dinleyen.push(f),       // her görünürlük değişiminde (sayfa, tepsi) çağrılır
    pencere(b) { pencere = !!b; bildir(); dinlen(); adaCiz(); },  // kabuk (Moorline.exe) çağırır
    ada(k, v) { if (v) ADA.set(k, v); else ADA.delete(k); adaCiz(); },
    adaFlas,
    api,
    kapanisSor,
    guncel,
    bos: (ciz, metin) => `<div class="bos arac">${ciz}<b>${metin}</b></div>`,
    seg,
    sim,
    rz(ad, n) { const r = $(`.rd[data-s="${ad}"] .rz`); if (!r) return; r.classList.toggle('var', !!n); if (n) r.textContent = n > 99 ? '99+' : n; },
    telefon(t) { if (t && (t.d !== TEL.d || t.t !== TEL.t || (t.p || '') !== (TEL.p || ''))) { TEL = { d: t.d || 'yok', t: t.t || '', p: t.p || '' }; rozetCiz(); document.dispatchEvent(new CustomEvent('helm-telefon', { detail: TEL })); } },
    get tel() { return { ...TEL }; },  // son telefon durumu (Göz yoklaması günceller; 'helm-telefon' olayı)
    temaYenile: tema,
    tasarla: () => tasarla(kok(etkin)?.querySelector('.govde')),
    get etkin() { return etkin; },
    get pencereAcik() { return pencere; },  // pencere görünür mü (tepsi/küçük değil)
    get cagri() { return cagri; },
  };
})();
