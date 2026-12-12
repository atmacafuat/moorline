/* Cihazlar (uygulama düzeyi, her sayfada): başlık çipi (yok · onay bekliyor · bağlı · uzak), Cihazlar paneli,
   ilk açılış "Telefonu bağla" kartı (QR kendiliğinden, süre dolunca yenilenir) ve onay kartı.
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
    cop: '<path d="M4 7h16M10 7V4h4v3M6 7l1 13h10l1-13"/>',
    arti: '<path d="M12 5v14M5 12h14"/>',
    pano: '<rect x="5.5" y="4.5" width="13" height="16" rx="2.5"/><path d="M9.5 4.5V3.5h5v1M9 10h6M9 14h4"/>',
    conch: '<rect x="6" y="3" width="12" height="18" rx="3"/><circle cx="12" cy="14.5" r="3"/><path d="M12 7.5h.01"/>',
    deck: '<rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5"/>',
    deck_duzen: '<rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><path d="M14 20.5l.5-2.5 5-5 2 2-5 5z"/>',
    ekran: '<rect x="3" y="4.5" width="18" height="12" rx="2"/><path d="M8.5 20h7M12 16.5V20"/><circle cx="12" cy="10.5" r="2.5"/>',
    caldir: '<path d="M12 4.5a5 5 0 0 0-5 5c0 5-2 6-2 6h14s-2-1-2-6a5 5 0 0 0-5-5zM10 19a2 2 0 0 0 4 0"/>',
    dokunmatik: '<rect x="3.5" y="5" width="17" height="14" rx="3"/><path d="M3.5 14.5h17M12 14.5V19"/>',
  };
  // 3 adım: telefonda Moorline · tara · burada onayla (çizim, yazı yok denecek kadar az)
  const ADIM = [
    [t('cihaz.ac'), `<rect x="20" y="6" width="24" height="44" rx="6"/><path d="M29 45h6"/><circle cx="32" cy="24" r="6.5"/><path d="M32 13.5v4M32 30.5v4M21.5 24h4M38.5 24h4"/><circle class="cb-kir" cx="32" cy="24" r="2.2"/>`],
    [t('cihaz.tara'), `<rect x="20" y="6" width="24" height="44" rx="6"/><path d="M26 18v-3h3M35 15h3v3M38 30v3h-3M29 33h-3v-3"/><path class="cb-tarama" d="M25 24h14"/>`],
    [t('cihaz.onayla'), `<rect x="6" y="10" width="44" height="30" rx="4"/><path d="M20 48h16M28 40v8"/><rect x="16" y="17" width="24" height="16" rx="3"/><rect class="cb-kirf" x="22" y="26" width="12" height="4" rx="2"/>`],
  ];
  const adimHTML = () => `<ol class="cb-adim">${ADIM.map(([t, d], i) => `<li style="--i:${i}"><svg viewBox="0 0 56 56" aria-hidden="true">${d}</svg><span class="mono">${i + 1}</span><b>${t}</b></li>`).join('<li class="cb-ok" aria-hidden="true"></li>')}</ol>`;
  const IZIN = [['ses', t('cihaz.izin_ses'), 'ses'], ['kilitle', t('cihaz.izin_kilitle'), 'kilitle'], ['uyku', t('cihaz.izin_uyku'), 'uyku'], ['guc', t('cihaz.izin_guc'), 'guc'], ['conch', 'Conch', 'conch'], ['pano', t('cihaz.izin_pano'), 'pano'], ['ekran', t('cihaz.izin_ekran'), 'ekran'], ['deck', t('cihaz.izin_deck'), 'deck'], ['deck_duzen', t('cihaz.izin_deck_duzen'), 'deck_duzen'], ['caldir', t('cihaz.izin_caldir'), 'caldir'], ['dokunmatik', t('cihaz.izin_dokunmatik'), 'dokunmatik']];
  const once = ts => { const s = Date.now() / 1000 - ts; return s < 60 ? t('cihaz.simdi') : s < 3600 ? t('cihaz.dk', { n: Math.floor(s / 60) }) : s < 86400 ? t('cihaz.sa', { n: Math.floor(s / 3600) }) : t('cihaz.g', { n: Math.floor(s / 86400) }); };

  let D = null, sonBes = 0, zam = 0, surdu = false, UYG = [], parlat = '', yeniAcik = false;
  const kapatilan = new Set();   // kartı karar vermeden kapatılan istekler (yeni istek gelene dek yeniden açılmaz)
  let sonra = false;             // ilk açılış kartı bu oturumda ertelendi
  const QR = { svg: '', bitis: 0, sure: 120, iste: false };

  // ---- katmanlar ----
  document.body.insertAdjacentHTML('beforeend', `
<dialog class="cb-onay" id="cb-onay" aria-labelledby="cb-oad"><div class="cb-ok-kart">
 <div class="cb-bag" aria-hidden="true">${sv(I.tel, 'cb-bt')}<i class="cb-hat"><i></i><i></i><i></i></i>${sv(I.pc, 'cb-bp')}</div>
 <b class="cb-oad" id="cb-oad"></b><span class="cb-oip mono"></span>
 <div class="cb-oe"><button class="hapd buyuk sade" data-o="red">${t('cihaz.reddet')}</button><button class="hapd buyuk kir" data-o="evet">${t('cihaz.onayla')}</button></div>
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
  ilk.innerHTML = `<button class="hapd sade cb-sonra" data-i="sonra">${t('cihaz.sonra')}</button>
<div class="cb-ik"><div class="cb-isol"><b class="cb-ib" id="cb-ib">${t('cihaz.telefonu_bagla')}</b>${adimHTML()}</div>
<div class="cb-qrk"><div class="cb-qr buyuk" data-qr></div><i class="cb-sure"><i></i></i></div></div>`;
  $('#sahne').appendChild(ilk);

  // ---- başlık çipi: düğme olur, tıklayınca panel ----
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
    const pt = p ? ` · %${p.seviye}` : '', pd = p ? (p.seviye <= 20 && !p.sarj ? 'dusuk' : 'var') : '';
    Helm.telefon(bek.length ? { d: 'bekliyor', t: t('cihaz.onay_bekliyor') } : !e.var ? { d: 'yok', t: t('cihaz.telefon_yok') }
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
    ilk.hidden = sonra || !!d.eslesme.var;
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
  }
  async function qrTaze() {
    if (QR.iste) return; QR.iste = true;
    try {
      const q = await api().eslestirme_ac();
      QR.svg = q.svg; QR.sure = q.kalan; QR.bitis = Date.now() + q.kalan * 1000;
      if (D) D.eslestirme = { acik: true, kalan: q.kalan };
      qrCiz(true);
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
    onay._tamam = true; onay.classList.add('tamam'); parlat = id;
    if (d) isle({ ...D, ...d });
    setTimeout(() => { if (!onay._tamam) return; onay.close(); ac(); }, AZ.matches ? 900 : 1500);
  });

  // ---- panel ----
  async function ac() {
    if (!panel.open) panel.showModal();
    sonra = true; ilk.hidden = true;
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
  <div class="cb-cm"><b>${esc(c.ad)}</b><span class="mono">${on ? esc([c.ip, c.son ? once(c.son) : ''].filter(Boolean).join(' · ')) : t('cihaz.onay_bekliyor_k') + ' · ' + esc(c.ip || '')}</span></div>
  ${on ? `<button class="hapd yuv cb-sil" data-sil aria-label="${t('cihaz.kaldir')}">${sv(I.cop)}</button>` : `<button class="hapd sade" data-red>${t('cihaz.reddet')}</button><button class="hapd kir" data-evet>${t('cihaz.onayla')}</button>`}</div>
 ${on ? `<div class="cb-izb mono">${sv(I.kapali)}<span>Kumanda · ${iz.size ? t('cihaz.izin_sayi', { a: iz.size, b: izinler.length }) : t('cihaz.izin_hepsi_kapali')}</span></div>
 <div class="cb-iz" role="group" aria-label="${t('cihaz.kumanda_izinleri')}">${izinler.map(([i, a, s]) => `<button class="cb-t${iz.has(i) ? ' on' : ''}" data-i="${esc(i)}" aria-pressed="${iz.has(i)}">${sv(s)}<span>${esc(a)}</span><i></i></button>`).join('')}</div>` : ''}
</article>`;
    }).join('');
    $$('#cb-liste .cb-c').forEach(k => {
      const id = k.dataset.c;
      k.querySelector('[data-evet]')?.addEventListener('click', async () => { parlat = id; isle({ ...D, ...await api().cihaz_onayla(id) }); });
      k.querySelector('[data-red]')?.addEventListener('click', async () => { kapatilan.add(id); isle({ ...D, ...await api().cihaz_kaldir(id) }); });
      const s = k.querySelector('[data-sil]');
      if (s) s.onclick = async () => {
        if (!s.classList.contains('onay')) { s.classList.add('onay'); s.innerHTML = t('cihaz.kaldir_q'); setTimeout(() => { if (s.isConnected) { s.classList.remove('onay'); s.innerHTML = sv(I.cop); } }, 4000); return; }
        isle({ ...D, ...await api().cihaz_kaldir(id) });
      };
      k.querySelectorAll('[data-i]').forEach(b => b.onclick = async () => {
        const acik = !b.classList.contains('on');
        b.classList.toggle('on', acik); b.setAttribute('aria-pressed', acik);
        isle({ ...D, ...await api().cihaz_izin(id, b.dataset.i, acik) });
      });
    });
  }

  ilk.addEventListener('click', e => { if (e.target.closest('[data-i=sonra]')) { sonra = true; ilk.hidden = true; qrGerek(); } });

  // Göz sayfası zaten durum() çekiyor: aynı veriyi buraya verir (ikinci yoklama olmaz)
  Helm.cihazVeri = d => { sonBes = Date.now(); isle(d); };
  Helm.cihazIstek = () => { kapatilan.clear(); yokla(true); };
  Helm.cihazlarAc = ac;
  Helm.degisti(() => { yokla(); if (D) qrGerek(); });
  addEventListener('pywebviewready', () => setTimeout(yokla, 0));
})();
