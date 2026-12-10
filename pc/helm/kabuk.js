/* Helm kabuğu (arayüz): yüzen ray, sayfa kaydı, yönlü geçiş, görünürlük, kapanış kutusu, tema, köprü sayacı, telefon rozeti.
   Sayfa dosyası kendini kaydeder:  Helm.sayfa('ekran', {baslat(kok){...}, gorunur(acik){...}})
   - baslat(kok): sayfa ilk kez açılınca bir kez; kok = <main class="main sayfa" data-sayfa="ekran"> (.ust .sbas/.sarac, .govde)
   - gorunur(acik): pencere görünür VE bu sayfa seçili olunca true; tepsi/küçültme/başka sayfa → false.
     false gelince yoklama, zamanlayıcı, önizleme durur (Helm.gorunur(ad) ile de sorulabilir).
   Köprü: Helm.api('ekran').durum() === window.pywebview.api.ekran.durum(); kabuk: Helm.api('helm').
   Ortak: Helm.seg(el, cb) bölmeli seçici, Helm.sim(ad) ray simgesi, Helm.rz(ad, n) ray rozeti,
   Helm.telefon({d:'bagli'|'uzak'|'bekliyor'|'yok', t:'iPhone · 2 dk'}) başlık rozeti (helm/cihaz.js yazar; tıklayınca Cihazlar), Helm.temaYenile() tema seçicisini işaretler. */
(() => {
  // hata defteri (denemeler window.__hata'yı okur): yakalanmamış hata, söz reddi, console.error; iptal edilen animasyon hata değil
  const H = window.__hata = [], ce = console.error.bind(console);
  console.error = (...a) => { H.push(a.map(String).join(' ').slice(0, 300)); ce(...a); };
  addEventListener('error', e => H.push(`${e.message} @${(e.filename || '').split('/').pop()}:${e.lineno}`));
  addEventListener('unhandledrejection', e => { if (e.reason?.name === 'AbortError') e.preventDefault(); else H.push('söz: ' + String(e.reason).slice(0, 300)); });
  const SAYFALAR =['goz', 'kumanda', 'ekran', 'kamera', 'wake', 'ses', 'ayarlar'];  // ray sırası
  const AD = { goz: t('kabuk.goz'), kumanda: t('kabuk.pc'), ekran: t('kabuk.ekran'), kamera: t('kabuk.kamera'), wake: t('kabuk.wake'), ses: t('kabuk.ses'), ayarlar: t('kabuk.ayarlar') };
  const KABUK_ACAR = ['kumanda', 'ekran', 'kamera', 'wake', 'ses'];  // iskeletini kabuğun kurduğu sayfalar (Göz, Ayarlar arayuz.html'de)
  const V = new URLSearchParams(location.search).get('v') || '';
  const AZ = matchMedia('(prefers-reduced-motion: reduce)');
  const tanim = {}, kurulu = new Set(), gorunen = {}, dinleyen = [];
  let etkin = null, pencere = true, acik = SAYFALAR.slice(), TEMA = '', ZORLA = '', cagri = 0, tur = 0, hapY = null;
  let TEL = { d: 'yok', t: t('kabuk.telefon_yok') };
  const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const kok = ad => $(`.sayfa[data-sayfa="${ad}"]`);
  const api = ad => window.pywebview?.api?.[ad];

  // ---- simgeler (taslak "geometrik + denizci" seti; .oz seçilince kırmızı, .ozd kırmızı öz) ----
  const S = {
    goz: `<path d="M2.2 12C5.6 5.4 18.4 5.4 21.8 12C18.4 18.6 5.6 18.6 2.2 12Z"/><g class="g-bebek"><circle class="oz" cx="12" cy="12" r="3.9"/><rect x="11.1" y="10.2" width="1.8" height="3.6" rx=".9" fill="currentColor" stroke="none"/><circle class="ozd" cx="12" cy="12" r="1.9" stroke="none"/></g>`,
    kumanda: `<path class="p-d1 oz" d="M9.6 3.6a3.4 3.4 0 0 1 4.8 0"/><path class="p-d2 oz" d="M7.6 1.8a6.2 6.2 0 0 1 8.8 0"/><rect x="7.5" y="6.4" width="9" height="15.6" rx="3"/><circle cx="12" cy="11" r="2.5"/><path d="M10.4 17.4h.01M13.6 17.4h.01" stroke-width="2.1"/><circle class="oz tam" cx="12" cy="11" r=".9" stroke="none"/><circle class="ozd" cx="12" cy="11" r="1.1"/>`,
    ekran: `<rect x="2.5" y="5" width="12.5" height="10" rx="2"/><path d="M8.75 15v3.2M6.3 18.4h4.9"/><rect class="e-tel" x="17" y="7.5" width="4.5" height="9.5" rx="1.5"/><rect class="e-pen oz" x="4.8" y="7.4" width="4.6" height="3.8" rx=".9"/><rect class="ozd" x="4.8" y="7.4" width="4.6" height="3.8" rx=".9"/>`,
    kamera: `<g class="k-civ"><circle cx="12" cy="12" r="9.6"/><path d="M6.66 6.66h.01M17.34 6.66h.01M6.66 17.34h.01M17.34 17.34h.01" stroke-width="2"/></g><g clip-path="url(#h-mercek)"><path d="M12 6.4L16.24 15.16M16.84 9.2L11.37 17.25M16.84 14.8L7.14 14.08M12 17.6L7.76 8.84M7.16 14.8L12.63 6.76M7.16 9.2L16.86 9.92"/></g><circle class="oz" cx="12" cy="12" r="5.6"/><circle class="ozd" cx="12" cy="12" r="1.4"/>`,
    wake: `<path d="M13 9.6L3.4 5"/><path d="M13 14.4L3.4 19"/><path class="w-govde oz tam" d="M21 12C19.3 14.2 16.6 14.8 12.8 14.7V9.3C16.6 9.2 19.3 9.8 21 12Z"/><path class="ozd" d="M21 12C19.3 14.2 16.6 14.8 12.8 14.7V9.3C16.6 9.2 19.3 9.8 21 12Z"/>`,
    ses: `<path class="c-kab" d="M14.79 13.96A1.37 1.37 0 0 0 12.05 13.96A2.28 2.28 0 0 0 16.61 13.96A3.76 3.76 0 0 0 9.09 13.96A6.16 6.16 0 0 0 21.4 13.96A10.07 10.07 0 0 0 2.6 8.92L8.08 11.19"/><circle class="ozd" cx="13.42" cy="13.96" r="1.05"/>`,
    ayarlar: `<path d="M4 7h16M4 12h16M4 17h16"/><circle class="a-d a-1" cx="8.5" cy="7" r="2.1"/><circle class="a-d a-2" cx="15.5" cy="12" r="2.1"/><circle class="a-d a-3" cx="10" cy="17" r="2.1"/>`,
    dumen: `<circle cx="12" cy="12" r="7.9"/><circle cx="12" cy="12" r="2.7"/><path d="M12 9.3V.7M13.9 10.1l6.08-6.08M14.7 12h8.6M13.9 13.9l6.08 6.08M12 14.7v8.6M10.1 13.9l-6.08 6.08M9.3 12H.7M10.1 10.1L4.02 4.02"/><circle cx="12" cy="12" r="1.4" fill="var(--kir)" stroke="none"/>`,
  };
  const sim = (ad, c = '') => `<svg class="s s-${ad} ${c}" viewBox="0 0 24 24" aria-hidden="true">${S[ad] || ''}</svg>`;
  document.body.insertAdjacentHTML('afterbegin', '<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs><clipPath id="h-mercek"><circle cx="12" cy="12" r="5.6"/></clipPath></defs></svg>');
  function kip(svg) {
    if (!svg || AZ.matches) return;
    svg.classList.remove('kip'); void svg.getBoundingClientRect(); svg.classList.add('kip');
    clearTimeout(svg._t); svg._t = setTimeout(() => svg.classList.remove('kip'), 420);
  }

  // ---- ray ----
  const ray = $('.ray');
  ray.innerHTML = `<div class="dumen" aria-hidden="true">${sim('dumen')}</div><div class="kapsul" role="list"><i class="ray-hap"></i></div>`;
  const kapsul = $('.kapsul'), hap = $('.ray-hap');
  // güncelleme düğmesi (rayın altı): Rust Helm.guncel({d: var|iniyor|hazir|hata, s, p}) ile yazar; null → gizli
  ray.insertAdjacentHTML('beforeend', '<button class="gun" hidden><svg viewBox="0 0 24 24" aria-hidden="true"><circle class="g-iz" cx="12" cy="12" r="10.5"/><circle class="g-yay" cx="12" cy="12" r="10.5" pathLength="100"/><path class="g-ok" d="M12 16.5v-9M8 11l4-4 4 4"/><path class="g-tekrar" d="M16.6 9.2A5.2 5.2 0 1 0 17.2 13M17 6.4v3.2h-3.2"/></svg><span class="g-s"></span></button>');
  const gun = $('.gun');
  let GUN = null;
  function guncelSor() {
    if ($('.kapanis') || GUN?.d !== 'hazir') return;
    const k = document.createElement('div'); k.className = 'kapanis';
    k.innerHTML = `<div role="alertdialog" aria-labelledby="kpb"><b id="kpb">${t('kabuk.guncel_hazir', { s: esc(GUN.s) })}</b><div class="alt"><button class="btn ana" data-m="kur">${t('kabuk.yeniden_baslat')}</button><button class="btn sade" data-m="sonra">${t('kabuk.sonra')}</button></div></div>`;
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
    gun.setAttribute('aria-label', t({ var: 'kabuk.guncel', iniyor: 'kabuk.guncel_iniyor', hazir: 'kabuk.guncel_hazir', hata: 'kabuk.guncel_hata' }[GUN.d], { s: GUN.s }));
    gun.title = gun.getAttribute('aria-label');
    if (GUN.d === 'hazir' && once === 'iniyor') guncelSor();
  }
  gun.onclick = () => { if (GUN?.d === 'hazir') guncelSor(); else if (GUN?.d === 'var' || GUN?.d === 'hata') api('helm')?.guncel_indir?.(); };
  for (const ad of SAYFALAR) {
    if (ad === 'ayarlar') kapsul.insertAdjacentHTML('beforeend', '<i class="ray-ay"></i>');
    const b = document.createElement('button');
    b.className = 'rd'; b.dataset.s = ad; b.setAttribute('aria-label', AD[ad]);
    b.innerHTML = sim(ad) + `<span class="re">${AD[ad]}</span>` + (ad === 'ayarlar' ? '' : '<span class="rz"></span>');
    b.onpointerenter = () => { kip(b.querySelector('svg.s')); clearTimeout(b._t); b._t = setTimeout(() => b.classList.add('adli'), 300); };
    b.onpointerleave = () => { clearTimeout(b._t); b.classList.remove('adli'); };
    b.onclick = () => { clearTimeout(b._t); b.classList.remove('adli'); git(ad); };
    kapsul.appendChild(b);
  }
  function hapGit(an) {
    const b = $(`.rd[data-s="${etkin}"]`);
    if (!b || !b.offsetHeight) return;
    const y = b.offsetTop, y0 = hapY; hapY = y;
    hap.classList.add('hazir');
    hap.style.transform = `translateY(${y}px)`;
    if (!an || AZ.matches || y0 === null || y === y0) return;
    const d = y - y0, yon = Math.sign(d), s = 1 + Math.min(Math.abs(d) / 44, 4) * .16;
    hap.animate([{ transform: `translateY(${y0}px)` }, { transform: `translateY(${y0 + d * .5}px) scaleY(${s}) scaleX(.9)`, offset: .42 },
      { transform: `translateY(${y + yon * 3}px) scaleY(.92) scaleX(1.05)`, offset: .76 }, { transform: `translateY(${y}px)` }], { duration: 460, easing: 'cubic-bezier(.3,.7,.25,1)' });
  }

  // ---- sayfa iskeletleri: başlık (serif ad + alt satır + eylemler + rozet) ve gövde ----
  for (const ad of KABUK_ACAR) {
    const m = document.createElement('main');
    m.className = 'main sayfa'; m.dataset.sayfa = ad; m.hidden = true;
    m.innerHTML = `<header class="ust"><div class="sbas"><b>${AD[ad]}</b><small></small></div><div class="sarac"></div></header><div class="govde"></div>`;
    $('#sahne').appendChild(m);
  }
  const ROZET = '<span class="rozet" data-d="yok"><svg class="rs" viewBox="0 0 16 16"><circle class="hl" cx="8" cy="8" r="6"/><path class="cz" d="M3.8 12.2l8.4-8.4"/><circle class="ny" cx="8" cy="8" r="3.4"/></svg><span class="rt"></span></span>';
  $$('.sayfa>.ust').forEach(u => { if (!u.querySelector('.rozet')) u.insertAdjacentHTML('beforeend', ROZET); });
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

  // ---- yönlü geçiş: yeni sayfa raydaki yönden perdeyle gelir, eski geri çekilip söner ----
  const an = (el, kf, o) => el.animate(kf, o);
  function harfle(b) {
    if (!b || b.querySelector('.hf') || b.children.length) return [];
    const t = b.textContent; b.innerHTML = [...t].map(c => `<span class="hf">${c === ' ' ? '&nbsp;' : c.replace(/[&<>]/g, x => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' }[x]))}</span>`).join('');
    const hf = [...b.querySelectorAll('.hf')];
    setTimeout(() => { if (b.querySelector('.hf')) b.textContent = t; }, 1400);  // sayfa başlığı sonradan yazarsa bozulmasın
    return hf;
  }
  function gecis(eski, yeni, yon) {
    $$('.sayfa.gidiyor').forEach(s => { s.getAnimations().forEach(a => a.cancel()); s.classList.remove('gidiyor'); if (s !== yeni) s.hidden = true; });
    if (!eski || AZ.matches) { if (eski) eski.hidden = true; return; }
    eski.classList.add('gidiyor');
    an(eski, [{ opacity: 1, transform: 'none', filter: 'none' }, { opacity: 0, transform: `translateY(${-yon * 80}px) scale(.94)`, filter: 'blur(4px) brightness(.5)', offset: .62 },
      { opacity: 0, transform: `translateY(${-yon * 90}px) scale(.93)`, filter: 'blur(4px) brightness(.5)' }], { duration: 560, easing: 'cubic-bezier(.3,.7,.2,1)', fill: 'forwards' })
      .finished.then(() => { eski.classList.remove('gidiyor'); eski.getAnimations().forEach(a => a.cancel()); if (eski.dataset.sayfa !== etkin) eski.hidden = true; }).catch(() => {});
    an(yeni, [{ clipPath: yon > 0 ? 'inset(100% 0 0 0 round 36px 36px 0 0)' : 'inset(0 0 100% 0 round 0 0 36px 36px)', transform: `translateY(${yon * 90}px)` },
      { clipPath: 'inset(0 0 0 0 round 0px)', transform: 'none' }], { duration: 620, easing: 'cubic-bezier(.22,1,.3,1)' });
    const g = yeni.querySelector('.govde');
    const parca = g ? [...(g.querySelectorAll('[data-g]').length ? g.querySelectorAll('[data-g]') : g.children)].filter(e => e.offsetParent).slice(0, 12) : [];
    parca.forEach((e, i) => an(e, [{ opacity: 0, transform: `translateY(${yon * 34}px) scale(.98)` }, { opacity: 1, transform: 'none' }], { duration: 620, delay: 110 + i * 38, easing: 'cubic-bezier(.2,.9,.2,1)', fill: 'backwards' }));
    harfle(yeni.querySelector('.sbas b')).forEach((s, i) => an(s, [{ transform: `translateY(${yon > 0 ? 105 : -105}%) rotate(${yon * 6}deg)` }, { transform: 'none' }], { duration: 640, delay: 90 + i * 34, easing: 'cubic-bezier(.2,.95,.2,1)', fill: 'backwards' }));
  }
  function git(ad, yaz = true) {
    if (!acik.includes(ad)) ad = 'goz';
    if (ad === etkin) return;
    const onceki = etkin, eski = onceki && kok(onceki), yeni = kok(ad);
    const yon = onceki ? Math.sign(SAYFALAR.indexOf(ad) - SAYFALAR.indexOf(onceki)) || 1 : 1;
    etkin = ad;
    $('#app').dataset.sayfa = ad;
    // seçili simge önce dolar (geçişte boş kalmaz), sonra hap kayar
    $$('.rd').forEach(b => { const s = b.dataset.s === ad; b.classList.toggle('on', s); b.querySelector('svg.s').classList.toggle('on', s); s ? b.setAttribute('aria-current', 'page') : b.removeAttribute('aria-current'); });
    if (onceki) { tur += 45 * yon; $('.dumen svg').style.transform = `rotate(${tur}deg)`; }
    hapGit(!!onceki);
    $$('.sayfa').forEach(s => { if (s !== yeni && s !== eski && !s.classList.contains('gidiyor')) s.hidden = true; });
    yeni.hidden = false;
    const g = yeni.querySelector('.govde'); if (g) g.scrollTop = 0;
    kur(ad);
    gecis(eski, yeni, yon);
    yeni.querySelectorAll('.seg').forEach(s => s._yer?.());
    tasarla(g);
    bildir();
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
      sh.style.width = b.offsetWidth + 'px'; sh.style.transform = `translateX(${b.offsetLeft - 3}px)`;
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

  // kapanış kutusu (kabuk X'e basılınca çağırır): m = {goz: işlenen gönderi, ekran: 1, kamera: 1} (sayı: eski Göz)
  // "Bitince kapat" yalnız Göz işi varken: Kamera ve İkinci ekran kendiliğinden bitmez
  const MESGUL = { goz: x => t(x == 1 ? 'kabuk.goz_isleniyor_1' : 'kabuk.goz_isleniyor', { n: esc(x) }), kamera: () => t('kabuk.kamera_acik'), ekran: () => t('kabuk.ekran_acik'), ses: () => t('kabuk.ses_caliyor') };
  function kapanisSor(m) {
    if ($('.kapanis')) return;
    if (typeof m !== 'object' || !m) m = { goz: +m || 0 };
    const sat = Object.keys(MESGUL).filter(a => m[a] > 0).map(a => MESGUL[a](m[a])), g = m.goz > 0;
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
  document.addEventListener('keydown', e => {  // Ctrl+1..6 sayfa, Ctrl+, Ayarlar
    if (!e.ctrlKey || e.altKey || e.shiftKey) return;
    const n = +e.key, liste = SAYFALAR.filter(a => acik.includes(a));
    if (n >= 1 && n <= liste.length) { e.preventDefault(); git(liste[n - 1]); }
    else if (e.key === ',' && acik.includes('ayarlar')) { e.preventDefault(); git('ayarlar'); }
  });
  matchMedia('(prefers-color-scheme: light)').addEventListener('change', tema);
  addEventListener('resize', () => { hapGit(false); $$('.sayfa:not([hidden]) .seg').forEach(s => s._yer?.()); });
  document.fonts?.ready.then(() => { hapGit(false); $$('.seg').forEach(s => s._yer?.()); });
  tema();
  govdeIzle(kok('goz')?.querySelector('.govde'));

  addEventListener('pywebviewready', async () => {
    say(window.pywebview.api);
    let s = null;
    try { s = await api('helm')?.sayfalar(); } catch (e) { console.error(e); }
    if (s) { acik = SAYFALAR.filter(a => s.sayfalar.includes(a)); TEMA = s.tema || ''; ZORLA = s.tema_zorla || ''; document.title = s.ad; }
    const ds = $('#dilsec'); if (ds) { Helm.seg(ds); ds._sec(s?.dil_secim || 'sistem', false); }
    $$('.rd').forEach(b => { b.hidden = !acik.includes(b.dataset.s); });
    $('.ray-ay').hidden = !acik.some(a => a !== 'goz' && a !== 'ayarlar');
    tema();
    acik.filter(a => a !== 'goz').forEach(yukle);
    git(s?.sayfa || 'goz', false);
    try { guncel(await api('helm')?.guncel?.()); } catch { /* eski arka uç: düğme yok */ }
  });

  window.Helm = {
    sayfa(ad, t) { tanim[ad] = t; if (etkin === ad) { kur(ad); gorunen[ad] = undefined; bildir(); } },
    git,
    gorunur: ad => pencere && etkin === ad,
    degisti: f => dinleyen.push(f),       // her görünürlük değişiminde (sayfa, tepsi) çağrılır
    pencere(b) { pencere = !!b; bildir(); dinlen(); },  // kabuk (Moorline.exe) çağırır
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
