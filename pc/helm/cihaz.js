/* Cihazlar (uygulama düzeyi, her sayfada; tasarım v3 maket pair() + .sheet): başlık çipi (yok · onay bekliyor · bağlı · uzak),
   Cihazlar paneli, eşleşme ekranı (QR kendiliğinden, kalan süre, süre dolunca yenilenir; "Sonra" eşleşmeyi değiştirmez,
   sayfaların tepesine "Telefon bağlı değil · Eşleştir" bloğu koyar) ve onay kartı (iki cihazda aynı 6 haneli kod + kalan süre).
   Kod: istek kaydında `kod` varsa gösterilir (sunucu.rs: SHA256(jeton) ilk 4 bayt BE % 1e6, iOS Eslestirici.kod ile aynı).
   Veri: goz.cihaz_durum() (tek kaynak guven.eslesme_ozet). Pencere görünürken 1 sn yoklama; Göz sayfası zaten
   durum() çektiğinde onu besler (Helm.cihazVeri). Telefon QR'ı okutunca Moorline.exe (sunucu.rs) Helm.cihazIstek() ile anında haber verir. */
(() => {
  const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const AZ = matchMedia('(prefers-reduced-motion: reduce)');
  const api = () => Helm.api('goz');
  const sv = (d, c = '') => `<svg class="cb-i ${c}" viewBox="0 0 24 24" aria-hidden="true">${d}</svg>`;
  const I = {
    tel: '<rect x="7" y="2.5" width="10" height="19" rx="2.5"/><path d="M11 18.5h2"/>',
    pc: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>',
    x: '<path d="M6 6l12 12M18 6L6 18"/>',
    ses: '<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/><path d="M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11"/>',
    kilitle: '<rect x="5" y="10.5" width="14" height="10" rx="2.5"/><path d="M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5"/>',
    uyku: '<path d="M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z"/>',
    guc: '<path d="M12 3.5v8"/><path d="M7 6.5a7.5 7.5 0 1 0 10 0"/>',
    uyg: '<rect x="4" y="4" width="16" height="16" rx="4.5"/><path d="M9.5 9.5h5v5h-5z"/>',
    kapali: '<rect x="5" y="10.5" width="14" height="10" rx="2.5"/><path d="M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5"/><path d="M12 14.5v2"/>',
    arti: '<path d="M12 5v14M5 12h14"/>',
    qr: '<rect x="4" y="4" width="6" height="6" rx="1"/><rect x="14" y="4" width="6" height="6" rx="1"/><rect x="4" y="14" width="6" height="6" rx="1"/><path d="M14 14h2v2M20 14v.01M14 20h.01M17 17h3v3h-3"/>',
    check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
    sure: '<circle cx="12" cy="13" r="7.5"/><path d="M12 9.5V13l2.5 1.5M9.5 2.5h5"/>',
    pano: '<rect x="5.5" y="4.5" width="13" height="16" rx="2.5"/><path d="M9.5 4.5V3.5h5v1M9 10h6M9 14h4"/>',
    conch: '<rect x="6" y="3" width="12" height="18" rx="3"/><circle cx="12" cy="14.5" r="3"/><path d="M12 7.5h.01"/>',
    deck: '<rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5"/>',
    deck_duzen: '<rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><path d="M14 20.5l.5-2.5 5-5 2 2-5 5z"/>',
    ekran: '<rect x="3" y="4.5" width="18" height="12" rx="2"/><path d="M8.5 20h7M12 16.5V20"/><circle cx="12" cy="10.5" r="2.5"/>',
    caldir: '<path d="M12 4.5a5 5 0 0 0-5 5c0 5-2 6-2 6h14s-2-1-2-6a5 5 0 0 0-5-5zM10 19a2 2 0 0 0 4 0"/>',
    ac: '<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>',
    dokunmatik: '<rect x="3.5" y="5" width="17" height="14" rx="3"/><path d="M3.5 14.5h17M12 14.5V19"/>',
  };
  // 3 adım (maket .steps): telefonda aç · QR'ı tara · kodu onayla; aralarında noktalı çizgi
  const ADIM = [[I.tel, t('cihaz.ac')], [I.qr, t('cihaz.tara')], [I.check, t('cihaz.kodu_onayla')]];
  const adimHTML = () => `<ol class="cb-adim">${ADIM.map(([d, a]) => `<li>${sv(d)}<span>${a}</span></li>`).join('<li class="cb-ok" aria-hidden="true"></li>')}</ol>`;
  // maket logoTile / linkGlyph
  const LOGO = `<span class="cb-logo" aria-hidden="true"><svg viewBox="0 0 64 64"><circle cx="32" cy="32" r="13.6" fill="none" stroke="currentColor" stroke-width="2.4"/><path d="M32 11.9v40.2M11.9 32h40.2M17.79 17.79l28.42 28.42M46.21 17.79L17.79 46.21" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/><circle cx="32" cy="32" r="5.8" fill="currentColor"/><circle cx="32" cy="32" r="3.4" fill="#0b0b0c"/><circle cx="32" cy="32" r="2.4" fill="#E04A2C"/></svg></span>`;
  const BAG = '<svg class="cb-bg" viewBox="0 0 150 64" aria-hidden="true"><rect x="6" y="10" width="26" height="46" rx="6"/><path d="M16 15h6"/><rect x="92" y="10" width="52" height="34" rx="4"/><path d="M110 56h16M118 44v12"/><path d="M40 33h44" stroke-dasharray="2 6"/></svg>';
  const dk = sn => `${Math.floor(sn / 60)}:${String(sn % 60).padStart(2, '0')}`;
  const kodYaz = k => /^\d{6}$/.test(k || '') ? `${k.slice(0, 3)} ${k.slice(3)}` : '';
  const ONAY_SN = 300;   // iPhone onay bekleme döngüsüyle aynı (Esles.swift: 5 dk); PC kaydı süresiz, yalnız sayaç
  const IZIN = [['ses', t('cihaz.izin_ses'), 'ses'], ['kilitle', t('cihaz.izin_kilitle'), 'kilitle'], ['uyku', t('cihaz.izin_uyku'), 'uyku'], ['guc', t('cihaz.izin_guc'), 'guc'], ['conch', t('cihaz.izin_conch'), 'conch'], ['pano', t('cihaz.izin_pano'), 'pano'], ['ekran', t('cihaz.izin_ekran'), 'ekran'], ['deck', t('cihaz.izin_deck'), 'deck'], ['deck_duzen', t('cihaz.izin_deck_duzen'), 'deck_duzen'], ['caldir', t('cihaz.izin_caldir'), 'caldir'], ['dokunmatik', t('cihaz.izin_dokunmatik'), 'dokunmatik'], ['ac', t('cihaz.izin_ac'), 'ac']];
  const once = ts => { const s = Date.now() / 1000 - ts; return s < 60 ? t('cihaz.simdi') : s < 3600 ? t('cihaz.dk', { n: Math.floor(s / 60) }) : s < 86400 ? t('cihaz.sa', { n: Math.floor(s / 3600) }) : t('cihaz.g', { n: Math.floor(s / 86400) }); };

  let D = null, sonBes = 0, zam = 0, surdu = false, UYG = [], parlat = '', yeniAcik = false;
  const kapatilan = new Set();   // kartı karar vermeden kapatılan istekler (yeni istek gelene dek yeniden açılmaz)
  let sonra = false;             // eşleşme ekranı bu oturumda ertelendi ("Sonra"; eşleşmeyi değiştirmez)
  let zorla = false;             // eşleşme ekranı elle açıldı (Ayarlar "Telefon ekle", "Eşleştir"): telefon bağlıyken de görünür
  let tik = 0;                   // kalan süre sayacı (yalnız QR ya da onay kartı görünürken)
  const QR = { svg: '', bitis: 0, sure: 120, iste: false };

  // ---- katmanlar ----
  document.body.insertAdjacentHTML('beforeend', `
<dialog class="cb-onay" id="cb-onay" aria-labelledby="cb-oad"><div class="cb-ok-kart">
 <div class="cb-bag" aria-hidden="true">${sv(I.tel, 'cb-bt')}<i class="cb-hat"><i></i><i></i><i></i></i>${sv(I.pc, 'cb-bp')}</div>
 <b class="cb-oad" id="cb-oad"></b><span class="cb-oip"></span>
 <div class="cb-kod"><div class="cb-k6"></div><span>${t('cihaz.kod_ayni')}</span></div>
 <span class="cb-okalan">${sv(I.sure)}<span data-okalan></span></span>
 <div class="cb-oe"><button class="hapd buyuk" data-o="red">${t('cihaz.reddet')}</button><button class="hapd buyuk kir" data-o="evet">${t('cihaz.onayla')}</button></div>
 <div class="cb-tamam" aria-hidden="true"><svg viewBox="0 0 64 64"><circle cx="32" cy="32" r="26"/><path d="M20 33l8 8 16-17"/></svg><b>${t('cihaz.baglandi')}</b></div>
</div></dialog>
<dialog class="cb-panel" id="cb-panel" aria-labelledby="cb-pb"><div class="cb-pk">
 <header><b id="cb-pb">${t('cihaz.cihazlar')}</b><button class="hapd yuv" data-p="kapat" aria-label="${t('cihaz.kapat')}">${sv(I.x)}</button></header>
 <div class="cb-pg"><div id="cb-liste"></div>
  <section class="cb-yeni"><button class="cb-ys" data-p="yeni" aria-expanded="false">${sv(I.arti)}<b>${t('cihaz.yeni_telefon')}</b></button><div class="cb-ya"><div class="cb-qr" data-qr></div>${adimHTML()}</div></section>
 </div></div></dialog>`);
  const onay = $('#cb-onay'), panel = $('#cb-panel');
  const ilk = document.createElement('section');
  ilk.className = 'cb-ilk'; ilk.hidden = true; ilk.setAttribute('aria-labelledby', 'cb-ib');
  ilk.innerHTML = `<button class="hapd cb-sonra" data-i="sonra">${t('cihaz.sonra')}</button>
<div class="cb-ik">${LOGO}<div class="cb-qr buyuk" data-qr></div><i class="cb-sure"><i></i></i><span class="cb-kalan" data-kalan></span>
<b class="cb-ib" id="cb-ib">${t('cihaz.telefonu_bagla')}</b>${adimHTML()}</div>`;
  $('#sahne').appendChild(ilk);

  // ---- başlık çipi: düğme olur, tıklayınca panel ----
  // "Sonra" sonrası: her sayfanın başlığı altında nötr blok (maket "Telefon bağlı değil" + Eşleştir); Ayarlar'da Cihazlar satırı zaten var
  function yokBlok() {
    $$('.sayfa:not([data-sayfa=ayarlar])>.ust').forEach(u => {
      if (u.querySelector('.cb-yokb')) return;
      u.insertAdjacentHTML('beforeend', `<div class="uyari cb-yokb" hidden>${BAG}<b>${t('cihaz.bagli_degil')}</b><button class="hapd kir" data-esles>${sv(I.qr)}${t('cihaz.eslestir')}</button></div>`);
      u.querySelector('[data-esles]').onclick = () => Helm.eslesAc();
    });
    const g = !!D && !D.eslesme.var && ilk.hidden;
    $$('.cb-yokb').forEach(b => { if (b.hidden === g) b.hidden = !g; });
  }
  function cipBagla() {
    $$('.sayfa>.ust .rozet').forEach(r => {
      if (r._cb) return; r._cb = 1;
      r.setAttribute('role', 'button'); r.tabIndex = 0; r.setAttribute('aria-label', t('cihaz.cihazlar'));
      r.onclick = () => ac();
      r.onkeydown = e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); ac(); } };
    });
  }

  // ---- durum ----
  function cip() {
    const e = D?.eslesme || {}, bek = e.bekleyen || [];
    const ad = (e.kimlik || 'iPhone').split(', ')[0];
    const k = ad.length > 18 ? ad.slice(0, 17) + '…' : ad;
    const p = e.pil && Date.now() / 1000 - e.pil.zaman < 600 ? e.pil : null;  // 10 dk'dan eski pil: gösterilmez
    const pt = p ? ` · ${window.dil === 'en' ? p.seviye + '%' : '%' + p.seviye}` : '', pd = p ? (p.seviye <= 20 && !p.sarj ? 'dusuk' : 'var') : '';
    Helm.telefon(bek.length ? { d: 'bekliyor', t: t('cihaz.onay_bekliyor') } : !e.var ? { d: 'yok', t: t('cihaz.bagli_degil') }
      : e.zaman && Date.now() / 1000 - e.zaman < 600 ? { d: 'bagli', t: `${k} · ${once(e.zaman)}${pt}`, p: pd } : { d: 'uzak', t: k + pt, p: pd });
  }
  function isle(d) {
    if (!d || !d.eslesme) return;
    D = d; cipBagla(); cip();
    const bek = d.eslesme.bekleyen || [];
    // onay kartı: bekleyen ilk istek (kapatılmadıysa)
    const ilkBek = bek.find(c => !kapatilan.has(c.id));
    if (ilkBek && !onay.open && !onay._tamam) onayAc(ilkBek);
    else if (onay.open && !onay._tamam && !bek.some(c => c.id === onay._id)) onay.close();  // başka yerden karar verildi
    ilk.hidden = !zorla && (sonra || !!d.eslesme.var);
    yokBlok();
    if (panel.open) listeCiz();
    qrGerek();
  }
  async function yokla(zorla = false) {
    clearTimeout(zam);
    if (!api()?.cihaz_durum) return;
    if ((zorla || Helm.pencereAcik && !(Helm.etkin === 'goz' && Date.now() - sonBes < 1600)) && !surdu) {
      surdu = true;
      try { isle(await api().cihaz_durum()); } catch (e) { console.error(e); }
      surdu = false;
    }
    if (Helm.pencereAcik) zam = setTimeout(yokla, 1000);
  }

  // ---- QR: görünür bir tüketici varken açık, süre dolmadan yenilenir ----
  function qrGerek() {
    const ister = !!D && (!ilk.hidden || panel.open && yeniGoster()) && Helm.pencereAcik && !onay.open;
    if (ister && (!QR.svg || QR.bitis - Date.now() < 4000 || D.eslestirme && !D.eslestirme.acik && QR.svg)) qrTaze();
    if (!ister && QR.svg) { QR.svg = ''; QR.bitis = 0; api()?.eslestirme_kapat?.().catch?.(() => {}); qrCiz(); }
    sayac();
  }
  // kalan süre yazısı (m:ss, eşit genişlikte rakam): QR altında ve onay kartında; ikisi de görünmezken sayaç durur
  function sayac() {
    const gerek = (!ilk.hidden && !!QR.svg) || onay.open;
    if (gerek && !tik) tik = setInterval(sayac, 1000);
    if (!gerek && tik) { clearInterval(tik); tik = 0; }
    const q = $('[data-kalan]');
    q.textContent = QR.svg ? dk(Math.max(0, Math.ceil((QR.bitis - Date.now()) / 1000))) : '';
    const c = onay.open && (D?.eslesme?.bekleyen || []).find(x => x.id === onay._id);
    const k = c && c.olusma ? Math.max(0, Math.round(c.olusma + ONAY_SN - Date.now() / 1000)) : -1;
    onay.querySelector('[data-okalan]').textContent = k >= 0 ? dk(k) : '';
    onay.querySelector('.cb-okalan').hidden = k <= 0 || onay._tamam;   // süre bitince sayaç gizlenir (PC kaydı süresiz; Onayla açık kalır)
  }
  async function qrTaze() {
    if (QR.iste) return; QR.iste = true;
    try {
      const q = await api().eslestirme_ac();
      QR.svg = q.svg; QR.sure = q.kalan; QR.bitis = Date.now() + q.kalan * 1000;
      if (D) D.eslestirme = { acik: true, kalan: q.kalan };
      qrCiz(true); sayac();
    } catch (e) { console.error(e); }
    QR.iste = false;
  }
  function qrCiz(yeni) {
    $$('[data-qr]').forEach(k => {
      k.innerHTML = QR.svg || '';
      if (yeni && QR.svg && !AZ.matches) k.animate([{ opacity: 0, filter: 'blur(6px)' }, { opacity: 1, filter: 'none' }], { duration: 360, easing: 'cubic-bezier(.2,.9,.2,1)' });
    });
    const s = $('.cb-sure>i');
    if (s && QR.svg) {
      const kalan = Math.max(0, QR.bitis - Date.now());
      s.getAnimations().forEach(a => a.cancel());
      s.style.transform = `scaleX(${kalan / (QR.sure * 1000)})`;
      if (!AZ.matches) s.animate([{ transform: `scaleX(${kalan / (QR.sure * 1000)})` }, { transform: 'scaleX(0)' }], { duration: kalan, easing: 'linear', fill: 'forwards' });
    }
  }

  // ---- onay kartı ----
  function onayAc(c) {
    onay._id = c.id; onay._tamam = false;
    onay.classList.remove('tamam');
    onay.querySelector('.cb-oad').textContent = c.ad || t('cihaz.telefon');
    onay.querySelector('.cb-oip').textContent = c.ip || '';
    const k = kodYaz(c.kod);
    onay.querySelector('.cb-k6').textContent = k;
    onay.querySelector('.cb-k6').setAttribute('aria-label', (c.kod || '').split('').join(' '));
    onay.querySelector('.cb-kod').hidden = !k;
    onay.querySelectorAll('[data-o]').forEach(b => { b.disabled = false; });
    if (!onay.open) onay.showModal();
    onay.querySelector('[data-o=evet]').focus();
    qrGerek();
  }
  onay.addEventListener('cancel', () => { if (!onay._tamam) kapatilan.add(onay._id); });
  onay.addEventListener('close', () => { onay._tamam = false; qrGerek(); });
  onay.addEventListener('click', async e => {
    const b = e.target.closest('[data-o]'); if (!b) return;
    const id = onay._id;
    onay.querySelectorAll('[data-o]').forEach(x => { x.disabled = true; });
    if (b.dataset.o === 'red') {
      kapatilan.add(id);
      try { isle({ ...D, ...await api().cihaz_kaldir(id) }); } catch (er) { console.error(er); }
      return onay.close();
    }
    let d = null;
    try { d = await api().cihaz_onayla(id); } catch (er) { console.error(er); }
    onay._tamam = true; onay.classList.add('tamam'); parlat = id; zorla = false;
    if (d) isle({ ...D, ...d });
    setTimeout(() => { if (!onay._tamam) return; onay.close(); ac(); }, AZ.matches ? 900 : 1500);
  });

  // ---- panel ----
  async function ac() {
    if (!panel.open) panel.showModal();
    sonra = true; zorla = false; ilk.hidden = true; yokBlok();
    try { const e = await Helm.api('kumanda')?.eylemler?.(); UYG = (e?.eylemler || []).filter(x => x.tur === 'uygulama'); } catch { UYG = []; }
    listeCiz(); qrGerek();
    try { isle(await api().cihaz_durum()); } catch (e) { console.error(e); }
  }
  // QR panelde yalnız hiç cihaz yokken ya da "Yeni telefon" açılınca (eşleşme penceresi boşuna açık kalmasın)
  const yeniGoster = () => yeniAcik || !(D?.cihazlar || []).length;
  function yeniCiz() {
    const a = yeniGoster();
    $('.cb-yeni').classList.toggle('acik', a); $('.cb-ys').setAttribute('aria-expanded', a);
  }
  panel.addEventListener('close', () => { parlat = ''; yeniAcik = false; qrGerek(); });
  panel.addEventListener('click', e => {
    if (e.target === panel || e.target.closest('[data-p=kapat]')) return panel.close();
    if (e.target.closest('[data-p=yeni]')) { yeniAcik = !yeniGoster(); yeniCiz(); qrGerek(); }
  });
  function listeCiz() {
    yeniCiz();
    const l = D?.cihazlar || [];
    const anahtar = JSON.stringify([l, UYG.map(u => u.id), parlat]);
    if ($('#cb-liste')._k === anahtar) return; $('#cb-liste')._k = anahtar;
    const izinler = [...IZIN.map(([i, a, s]) => [i, a, I[s]]), ...UYG.map(u => ['uygulama:' + u.id, u.ad, I.uyg])];
    $('#cb-liste').innerHTML = !l.length ? '' : l.map(c => {
      const iz = new Set(c.izinler || []), on = c.onayli, taze = c.son && Date.now() / 1000 - c.son < 600;
      return `<article class="cb-c${on ? '' : ' bek'}${c.id === parlat ? ' yeni' : ''}" data-c="${esc(c.id)}">
 <div class="cb-cu"><span class="cb-cik">${sv(I.tel)}<i class="cb-d${on ? taze ? ' var' : '' : ' bek'}"></i></span>
  <div class="cb-cm"><b>${esc(c.ad)}</b><span>${on ? esc([c.ip, c.son ? once(c.son) : ''].filter(Boolean).join(' · ')) : [kodYaz(c.kod), t('cihaz.onay_bekliyor_k'), esc(c.ip || '')].filter(Boolean).join(' · ')}</span></div>
  ${on ? `<button class="hapd sade cb-sil" data-sil>${t('cihaz.unut')}</button>` : `<button class="hapd sade" data-red>${t('cihaz.reddet')}</button><button class="hapd kir" data-evet>${t('cihaz.onayla')}</button>`}</div>
 ${on ? `<div class="cb-izb">${sv(I.kapali)}<span>${t('cihaz.kumanda')} · ${iz.size ? t('cihaz.izin_sayi', { a: iz.size, b: izinler.length }) : t('cihaz.izin_hepsi_kapali')}</span></div>
 <div class="cb-iz" role="group" aria-label="${t('cihaz.kumanda_izinleri')}">${izinler.map(([i, a, s]) => `<button class="cb-t${iz.has(i) ? ' on' : ''}" data-i="${esc(i)}" aria-pressed="${iz.has(i)}">${sv(s)}<span>${esc(a)}</span><i></i></button>`).join('')}</div>` : ''}
</article>`;
    }).join('');
    $$('#cb-liste .cb-c').forEach(k => {
      const id = k.dataset.c;
      k.querySelector('[data-evet]')?.addEventListener('click', async () => { parlat = id; isle({ ...D, ...await api().cihaz_onayla(id) }); });
      k.querySelector('[data-red]')?.addEventListener('click', async () => { kapatilan.add(id); isle({ ...D, ...await api().cihaz_kaldir(id) }); });
      const s = k.querySelector('[data-sil]');
      if (s) s.onclick = async () => {
        if (!s.classList.contains('onay')) { s.classList.add('onay'); s.textContent = t('cihaz.unut_q'); setTimeout(() => { if (s.isConnected) { s.classList.remove('onay'); s.textContent = t('cihaz.unut'); } }, 4000); return; }
        isle({ ...D, ...await api().cihaz_kaldir(id) });
      };
      k.querySelectorAll('[data-i]').forEach(b => b.onclick = async () => {
        const acik = !b.classList.contains('on');
        b.classList.toggle('on', acik); b.setAttribute('aria-pressed', acik);
        isle({ ...D, ...await api().cihaz_izin(id, b.dataset.i, acik) });
      });
    });
  }

  ilk.addEventListener('click', e => { if (e.target.closest('[data-i=sonra]')) { sonra = true; zorla = false; ilk.hidden = true; yokBlok(); qrGerek(); } });

  // Göz sayfası zaten durum() çekiyor: aynı veriyi buraya verir (ikinci yoklama olmaz)
  Helm.cihazVeri = d => { sonBes = Date.now(); isle(d); };
  Helm.cihazIstek = () => { kapatilan.clear(); yokla(true); };
  Helm.cihazlarAc = ac;
  // eşleşme ekranını aç (Ayarlar "Telefon ekle · QR göster", sayfa bloğu "Eşleştir"): eşleşmeyi değiştirmez, yalnız QR'ı gösterir
  Helm.eslesAc = () => { if (panel.open) panel.close(); zorla = true; ilk.hidden = false; yokBlok(); qrGerek(); ilk.querySelector('[data-i=sonra]').focus(); };
  Helm.degisti(() => { yokla(); if (D) qrGerek(); });
  addEventListener('pywebviewready', () => setTimeout(yokla, 0));
})();
