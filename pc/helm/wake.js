/* Aktarım sayfası (modül kimliği 'wake'): telefon ↔ PC dosya aktarımı (arka uç masaustu/src/wake.rs, köprü Helm.api('wake')).
   Düzen (tasarım v3): başlık + "Telefona gönder"; süren aktarım kartı (rota iPhone ——●—— PC); Gelen ve Giden çerçevesiz listeler; Gezgin sağ tık anahtarı.
   Görünürken saniyede bir durum() (aktarım sürerken 400 ms). Görünmezken yalnız süren aktarım varken yoklar ve canlı adacığı besler; bitince durur.
   Bırakma: sayfanın tamamı .w-birak (main.rs bırakılan yolları elementFromPoint ile bu sınıfa bakarak wake.ekle'ye yollar). */
(() => {
  const AZ = matchMedia('(prefers-reduced-motion: reduce)');
  const ik = i => `<svg class="ic"><use href="#${i}"/></svg>`;
  const DUR_IK = '<svg class="ic" viewBox="0 0 24 24"><rect x="7" y="7" width="10" height="10" rx="2" fill="currentColor" stroke="none"/></svg>';
  const SAG_IK = '<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="4" width="11" height="15" rx="2"/><path d="M6.5 8h5M6.5 11h5M6.5 14h3"/><path d="M15 12l5.5 2.2-2.4 1 -1 2.4z" fill="currentColor"/></svg>';

  let kok, D = null, zam = 0, gor = false, adaId = '', cizildi = false;
  const api = () => Helm.api('wake');
  const esc = t => String(t ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
  const url = u => /^(https?:|data:image\/)/i.test(u || '') ? esc(u) : '';
  const LOC = () => window.dil === 'en' ? 'en-US' : 'tr-TR';
  const sayi = (x, k) => x.toLocaleString(LOC(), { minimumFractionDigits: k, maximumFractionDigits: k });
  const boyut = b => (b = +b || 0) < 1e3 ? `${b} B` : b < 1e6 ? `${sayi(b / 1e3, 0)} KB` : b < 1e9 ? `${sayi(b / 1e6, b < 1e7 ? 1 : 0)} MB` : `${sayi(b / 1e9, 2)} GB`;
  const once = (z, s) => { const d = s - z; return d < 60 ? t('wake.simdi') : d < 3600 ? t('wake.dk', { n: Math.floor(d / 60) }) : d < 86400 ? t('wake.sa', { n: Math.floor(d / 3600) }) : d < 172800 ? t('wake.dun') : new Date(z * 1000).toLocaleDateString(LOC(), { day: 'numeric', month: 'short' }); };
  const hz = h => `${h >= 100 ? Math.round(h) : sayi(+h || 0, 1)} MB/s`;
  const turIk = ad => { const u = ad.split('.').pop().toLowerCase(); return /^(heic|heif|jpe?g|png|gif|webp|dng|tiff?)$/.test(u) ? 'foto' : /^(mp4|mov|m4v|mkv|webm|avi)$/.test(u) ? 'play' : 'doc'; };
  const HALKA = `<span class="halka"><svg class="hr" viewBox="0 0 30 30"><circle cx="15" cy="15" r="12" stroke="var(--dolgu)"/><circle class="hp" cx="15" cy="15" r="12" stroke="var(--vurgu-z)" stroke-dasharray="75.4" stroke-dashoffset="75.4" stroke-linecap="round"/></svg><svg class="tk" viewBox="0 0 30 30"><path pathLength="1" d="M9 15.5l4 4 8-9"/></svg></span>`;
  // klasör: gerçek yolun son iki parçası (diskte hâlâ İndirilenler\Wake)
  const klasorKisa = () => { const p = String(D?.klasor || '').split(/[\\/]/).filter(Boolean).slice(-2); if (p[0] === 'Downloads') p[0] = t('wake.indirilenler'); return p.length ? p.join('\\') : `${t('wake.indirilenler')}\\Wake`; };
  const telAd = () => { const tl = Helm.tel || {}; return (tl.d === 'bagli' || tl.d === 'uzak') && tl.t ? tl.t.split('·')[0].trim() : 'iPhone'; };
  const yuzde = p => (window.dil === 'en' ? '' : '%') + Math.floor(p * 100) + (window.dil === 'en' ? '%' : '');
  const kalan = c => c.hiz > 0 ? t('wake.kalan', { n: Math.max(1, Math.ceil((c.boy - c.alinan) / (c.hiz * 1e6))) }) : '';

  // alt satır: başlık altında klasör; ağ kapalıysa turuncu nokta + "ağ kapalı"
  const durumYaz = () => {
    const sm = kok.querySelector('.sbas small'), ag = D && !D.acik;
    const h = ag ? `<i class="nokta o"></i><span class="w-ag">${t('wake.ag_kapali')}</span>` : `<span>${esc(klasorKisa())}</span>`;
    if (sm.innerHTML !== h) sm.innerHTML = h;
  };

  // satır simgesi: resimde gerçek küçük resim (127.0.0.1 jetonlu uç; HEIC PC'de çevrilir), yüklenmezse tür simgesi kalır
  const kk = o => `<span class="kk">${ik(turIk(o.ad))}${turIk(o.ad) === 'foto' && D?.onizle
    ? `<img class="kkr" src="${url(D.onizle)}${esc(o.id)}?j=${esc(D.jeton)}&k=1" alt="" loading="lazy" decoding="async" data-sil>` : ''}</span>`;
  const ONZ = (yon, c) => c ? '' : ` data-onz data-yon="${yon}" tabindex="0" role="button" aria-haspopup="dialog"`;
  // satırlar: aynı id ve aynı durumdaki satır yeniden kurulmaz, yalnız ilerleme/alt yazı değişir (geçişler oynasın)
  function gidenSatir(o, c, s) {
    const d = c ? 'iniyor' : o.durum === 'gitti' ? 'tamam' : o.durum;
    const alt = c ? `${boyut(c.alinan)} / ${boyut(c.boy)} · ${hz(c.hiz)}` : d === 'yok' || d === 'hata' ? `${boyut(o.boy)} · ${(o.neden === 'Yer yok' ? t('ortak.yer_yok') : o.neden) || t('wake.yok')}` : d === 'gidiyor' ? `${boyut(o.boy)} · ${hz(o.hiz)}` : boyut(o.boy);
    const sag = d === 'bekliyor' ? `<span class="bk">${ik('queue')}</span><button class="hapd yuv iptal" data-iptal="${esc(o.id)}" aria-label="${t('wake.vazgec')}">${ik('x')}</button>`
      : d === 'yok' || d === 'hata' ? `<button class="hapd" data-yeniden="${esc(o.id)}">${t('wake.yeniden_dene')}</button><button class="hapd yuv iptal" data-iptal="${esc(o.id)}" aria-label="${t('wake.vazgec')}">${ik('x')}</button>`
      : `<span class="w-zm"></span>${HALKA}`;
    return { d, alt, zm: d === 'tamam' ? once(o.zaman, s) : '', oran: c ? c.alinan / Math.max(1, c.boy) : d === 'tamam' || d === 'gidiyor' ? 1 : 0,
      html: `<div class="satir ak${c ? '' : ' w-ac'}" data-id="${esc(o.id)}"${ONZ('giden', c)}>${kk(o)}<div class="metin"><div class="m1" title="${esc(o.ad)}">${esc(o.ad)}</div><div class="m2"></div></div><span class="sag">${sag}</span><span class="ilr"><i></i></span></div>` };
  }
  function gelenSatir(o, c, s) {
    const alt = c ? `${boyut(c.alinan)} / ${boyut(c.boy)} · ${hz(c.hiz)}` : boyut(o.boy);
    const sag = c ? HALKA : `<span class="w-zm"></span><span class="eylem"><button class="hapd" data-ac="${esc(o.id)}">${t('wake.ac')}</button><button class="hapd yuv" data-goster="${esc(o.id)}" aria-label="${t('wake.klasorde_goster')}">${ik('folder')}</button></span>`;
    return { d: c ? 'iniyor' : 'tamam', alt, zm: c ? '' : once(o.zaman, s), oran: c ? c.alinan / Math.max(1, c.boy) : 1,
      html: `<div class="satir ak${c ? '' : ' ust w-ac'}" data-id="${esc(o.id)}"${ONZ('gelen', c)}>${kk(o)}<div class="metin"><div class="m1" title="${esc(o.ad)}">${esc(o.ad)}</div><div class="m2"></div></div><span class="sag">${sag}</span><span class="ilr"><i></i></span></div>` };
  }
  function listeCiz(kutu, ogeler, satir) {
    const g = kutu.querySelector('.w-grup'), s = D.simdi;
    kutu.querySelector('.grup-bas .mono').textContent = ogeler.length;
    kutu.classList.toggle('dolu', ogeler.length > 0);
    const eski = new Map([...g.children].map(e => [e.dataset.id, e]));
    const sira = [];
    for (const [o, c] of ogeler) {
      const r = satir(o, c, s);
      let e = eski.get(o.id);
      if (!e || e.dataset.d !== r.d) {
        const t = document.createElement('div'); t.innerHTML = r.html;
        const y = t.firstElementChild;
        if (e) {
          const bitti = r.d === 'tamam' && e.dataset.d === 'iniyor';
          e.replaceWith(y);
          if (bitti && !AZ.matches) { y.classList.add('parla'); requestAnimationFrame(() => requestAnimationFrame(() => y.classList.add('bitti'))); }
          else if (r.d === 'tamam') y.classList.add('bitti');
        } else {
          if (!D.ilk) y.classList.add('belir');
          if (r.d === 'tamam') y.classList.add('bitti');
        }
        e = y;
      }
      e.dataset.d = r.d;
      e.querySelector('.m2').textContent = r.alt;
      const zm = e.querySelector('.w-zm'); if (zm) zm.textContent = r.zm;
      e.querySelector('.ilr i').style.width = (r.oran * 100).toFixed(1) + '%';
      const hp = e.querySelector('.hp'); if (hp) hp.style.strokeDashoffset = (75.4 * (1 - r.oran)).toFixed(1);
      sira.push(e); eski.delete(o.id);
    }
    eski.forEach(e => e.remove());
    sira.forEach((e, i) => { if (g.children[i] !== e) g.insertBefore(e, g.children[i] || null); });
  }

  // süren aktarım kartı (maketteki xferCard): ilk canlı iş; kart iş değişince kurulur, sayılar her yoklamada yazılır
  function canliCiz() {
    const k = kok.querySelector('.w-canli'), c = D.canli[0];
    if (!c) { if (k.dataset.id) { k.dataset.id = ''; k.innerHTML = ''; k.hidden = true; } return; }
    const gelen = c.yon === 'gelen';
    if (k.dataset.id !== c.id) {
      const [A, B] = gelen ? [['iPhone', telAd()], ['PC', klasorKisa()]] : [['PC', ''], ['iPhone', telAd()]];
      const uc = (u, r) => `<div class="uc${r}"><b>${esc(u[0])}</b><span>${esc(u[1] === u[0] ? '' : u[1])}</span></div>`;
      k.dataset.id = c.id; k.hidden = false;
      k.innerHTML = `<div class="ust-bas">${Helm.sim('wake')}<span>${t('kabuk.wake')}</span><span class="cip mavi">${t(gelen ? 'wake.geliyor' : 'wake.gidiyor')}</span><span class="sagda num w-hz"></span></div>
        <div class="w-ad" title="${esc(c.ad)}">${esc(c.ad)}</div>
        <div class="rota">${uc(A, '')}<div class="hat"><i></i><em></em></div>${uc(B, ' r')}</div>
        <div class="w-buyuk"><b class="dev"></b><span class="num w-mb"></span><span class="num w-kalan"></span></div>
        <div class="w-eylem"><button class="hapd buyuk" data-iptal="${esc(c.id)}">${DUR_IK}${t('wake.durdur')}</button></div>`;
      if (!D.ilk && !AZ.matches) { k.classList.remove('giris'); void k.offsetWidth; k.classList.add('giris'); }
    }
    const p = Math.min(1, c.alinan / Math.max(1, c.boy));
    k.style.setProperty('--p', p.toFixed(4));
    k.querySelector('.w-hz').textContent = hz(c.hiz) + (D.canli.length > 1 ? ` · 1/${D.canli.length}` : '');
    k.querySelector('.dev').textContent = yuzde(p);
    k.querySelector('.w-mb').textContent = `${boyut(c.alinan)} / ${boyut(c.boy)}`;
    k.querySelector('.w-kalan').textContent = kalan(c);
  }

  // canlı adacık: kabuk Aktarım sayfası açıkken gizler; iş bitince kaldırılır (takılmaz), başarıyla bittiyse 2 sn'lik flaş
  function adaYaz() {
    const c = D.canli[0];
    if (c) {
      const p = Math.min(1, c.alinan / Math.max(1, c.boy)), id = c.id;
      adaId = id;
      Helm.ada('wake', { sayfa: 'wake', ikon: 'wake', deger: yuzde(p), p, baslik: c.ad, alt: `${boyut(c.alinan)} / ${boyut(c.boy)}`, alt2: kalan(c), hiz: hz(c.hiz),
        dugme: { ad: t('wake.durdur'), f: async () => yeni(await api()?.iptal(id)) } });
      return;
    }
    if (!adaId) return;
    const id = adaId; adaId = '';
    Helm.ada('wake', null);
    const g = D.gelen.find(o => o.id === id), o = g || D.giden.find(o => o.id === id && o.durum === 'gitti');
    if (o && !gor) Helm.adaFlas({ ikon: 'wake', baslik: o.ad, alt: t(g ? 'wk.geldi' : 'wk.gitti'), ton: 'g' });
  }

  function ciz() {
    if (!D) return;
    cizildi = true;
    // ilk canlı iş üstteki kartta; listede tekrar edilmez (bitince listeye düşer)
    const kart = D.canli[0]?.id, cg = new Map(D.canli.filter(c => c.yon === 'giden').map(c => [c.id, c])), cl = D.canli.filter(c => c.yon === 'gelen' && c.id !== kart);
    const [ek, gk] = kok.querySelectorAll('.w-liste');
    canliCiz();
    listeCiz(ek, [...cl.map(c => [{ ...c, zaman: D.simdi }, c]), ...D.gelen.map(o => [o, null])], gelenSatir);
    listeCiz(gk, D.giden.filter(o => o.id !== kart).map(o => [o, cg.get(o.id)]), gidenSatir);
    let partiler = gk.querySelector('.w-partiler');
    if (!partiler) { partiler = document.createElement('div'); partiler.className = 'w-partiler'; gk.querySelector('.w-grup').before(partiler); }
    const eskiParti = new Map([...partiler.children].map(e => [e.dataset.parti, e]));
    for (const p of (D.partiler || []).filter(p => p.toplam > 1)) {
      let e = eskiParti.get(p.id);
      if (!e) { e = document.createElement('div'); e.className = 'satir ak w-parti'; e.dataset.parti = p.id;
        e.innerHTML = `<span class="kk">${ik('queue')}</span><span class="mono"></span>${HALKA}`; partiler.append(e); }
      const oran = p.boy ? Math.min(1, p.giden_bayt / p.boy) : p.biten / p.toplam;
      e.querySelector('.mono').textContent = `${p.biten} / ${p.toplam} · ${boyut(p.giden_bayt)} / ${boyut(p.boy)}`;
      e.querySelector('.hp').style.strokeDashoffset = (75.4 * (1 - oran)).toFixed(1);
      e.classList.toggle('bitti', p.biten === p.toplam); e.classList.toggle('hata', p.hata > 0);
      e.setAttribute('aria-label', `${p.biten} / ${p.toplam}`); eskiParti.delete(p.id);
    }
    eskiParti.forEach(e => e.remove());
    gk.classList.toggle('dolu', gk.classList.contains('dolu') || partiler.children.length > 0);
    const sw = kok.querySelector('[data-sw="sagtik"]');
    sw.classList.toggle('on', D.sagtik); sw.setAttribute('aria-checked', D.sagtik);
    Helm.rz('wake', D.giden.filter(o => o.durum === 'bekliyor').length);
    durumYaz();
  }
  async function yokla() {
    clearTimeout(zam); zam = -1;  // -1: istek sürüyor (arka plan yoklaması üst üste binmesin)
    try { const d = await api()?.durum(); if (d) { d.ilk = !cizildi; D = d; if (gor) ciz(); adaYaz(); } } catch (e) { console.error(e); }
    // görünmezken yalnız süren aktarım varken (adacık için) ve pencere açıkken yoklanır
    zam = gor || D?.canli?.length && !document.hidden ? setTimeout(yokla, D?.canli?.length ? 400 : 1000) : 0;
  }
  // adacık: sayfa hiç açılmadıysa ya da başka sayfadaysa yeni başlayan aktarımı 2 sn'de bir yakalar; pencere gizliyken (tepside) çağrı yok
  setInterval(() => { if (!gor && !zam && !document.hidden) yokla(); }, 2000);
  const yeni = d => { if (d) { d.ilk = false; D = d; if (gor) ciz(); adaYaz(); yokla(); } };

  // ---- gelen önizleme: tıkla → pencere içi önizleme; sağ tık → aynı seçenekler (iOS Wake ile aynı dil) ----
  // [eylem, simge, ad]; giden: kaynak dosya silinmez, yalnız listeden kalkar
  const sec = yon => [['ac', 'dis', t('wake.ac')], ['goster', 'folder', t('wake.klasorde_goster')], ['kopyala', 'link', t('wake.kopyala')],
    yon === 'giden' ? ['kaldir', 'x', t('wake.listeden_kaldir')] : ['sil', 'trash', t('wake.sil')]];
  const SON = new Set(['sil', 'kaldir']);
  let ort = null, smenu = null, onceOdak = null;
  function silSilahla(b, bitir) {  // iki adım: "Evet, sil" 3,5 sn bekler
    if (b.classList.contains('onay')) return bitir();
    b.classList.add('onay'); b.querySelector('span').innerHTML = t('wake.evet_sil');
    setTimeout(() => { if (b.isConnected) { b.classList.remove('onay'); b.querySelector('span').textContent = t('wake.sil'); } }, 3500);
  }
  async function eylem(ne, id, b) {
    const a = api(); if (!a) return;
    if (ne === 'onizle') return onizleAc(id);
    if (ne === 'ac') { a.ac(id); return; }
    if (ne === 'goster') { a.goster(id); return; }
    if (ne === 'kopyala') {
      const ok = await a.kopyala(id);
      if (b) { const s = b.querySelector('span'), eski = s.textContent; b.classList.toggle('tamam', ok); s.textContent = ok ? t('wake.kopyalandi') : t('wake.kopyalanamadi');
        setTimeout(() => { if (b.isConnected) { b.classList.remove('tamam'); s.textContent = eski; } }, 1400); }
      return ok;
    }
    if (ne === 'sil' || ne === 'kaldir') { onizleKapat(); menuKapat(); yeni(await a[ne](id)); }
  }
  function medya(o) {
    const yedek = `<div class="w-oyok"><span class="kk">${ik(turIk(o.ad))}</span><b class="mono">${esc(o.ad)}</b><span class="mono">${o.tur === 'yok' ? t('wake.bulunamadi') : boyut(o.boy)}</span></div>`;
    if (o.tur === 'resim') return `<img src="${url(o.url)}" alt="${esc(o.ad)}" data-yedek>`;
    if (o.tur === 'video') return `<video src="${url(o.url)}" controls preload="metadata" data-yedek></video>`;
    if (o.tur === 'ses') return `<div class="w-oyok"><span class="kk">${ik('wave')}</span><b class="mono">${esc(o.ad)}</b><audio src="${url(o.url)}" controls preload="metadata"></audio></div>`;
    if (o.tur === 'pdf') return `<iframe src="${url(o.url)}" title="${esc(o.ad)}"></iframe>`;
    if (o.tur === 'metin') return `<pre class="mono">${esc(o.metin)}${o.kesik ? '\n…' : ''}</pre>`;
    return yedek;
  }
  async function onizleAc(id) {
    menuKapat();
    const o = await api()?.onizle(id); if (!o) return;
    onizleKapat(true);
    onceOdak = document.activeElement;
    ort = document.createElement('div');
    ort.className = 'w-ort';
    ort.innerHTML = `<div class="w-onz" role="dialog" aria-modal="true" aria-label="${esc(o.ad)}" data-tur="${esc(o.tur)}">
      <div class="w-ob"><span class="kk">${ik(turIk(o.ad))}</span><div class="metin"><div class="m1 mono" title="${esc(o.ad)}">${esc(o.ad)}</div>
        <div class="m2 mono">${boyut(o.boy)} · ${esc(once(o.zaman, Date.now() / 1000))} · ${esc(o.yer)}</div></div>
        <button class="hapd yuv" data-kapat aria-label="${t('wake.kapat')}">${ik('x')}</button></div>
      <div class="w-og">${medya(o)}</div>
      <div class="w-oa">${sec(o.yon).map(([n, s, ad]) => `<button class="hapd${n === 'ac' ? ' ana' : ''}${SON.has(n) ? ' w-sil' : ''}" data-o="${n}"${o.tur === 'yok' && !SON.has(n) ? ' disabled' : ''}>${ik(s)}<span>${ad}</span></button>`).join('')}</div>
    </div>`;
    ort.querySelectorAll('[data-yedek]').forEach(m => m.addEventListener('error', () => {
      m.replaceWith(Object.assign(document.createElement('div'), { innerHTML: medya({ ...o, tur: 'diger' }) }).firstElementChild);
    }));
    ort.addEventListener('click', e => {
      if (e.target === ort || e.target.closest('[data-kapat]')) return onizleKapat();
      const b = e.target.closest('[data-o]'); if (!b) return;
      if (b.dataset.o === 'sil') silSilahla(b, () => eylem('sil', o.id));
      else eylem(b.dataset.o, o.id, b);
    });
    document.body.append(ort);  // sayfa kaydırılmış/geçişteyken de pencereye ortalı
    ort.querySelector('[data-kapat]').focus();
  }
  function onizleKapat(hemen) {
    if (!ort) return;
    const o = ort; ort = null;
    o.querySelectorAll('video,audio').forEach(m => m.pause());
    if (hemen || AZ.matches) o.remove(); else { o.classList.add('cik'); setTimeout(() => o.remove(), 180); }
    if (onceOdak?.isConnected) onceOdak.focus({ preventScroll: true });
  }
  function menuAc(x, y, id, yon) {
    menuKapat();
    smenu = document.createElement('div');
    smenu.className = 'w-sm'; smenu.setAttribute('role', 'menu');
    smenu.innerHTML = [['onizle', 'eye2', t('wake.onizle')], ...sec(yon)].map(([n, s, ad]) =>
      (SON.has(n) ? '<div class="ay"></div>' : '') + `<button role="menuitem" class="mi${SON.has(n) ? ' w-sil' : ''}" data-o="${n}">${ik(s)}<span>${ad}</span></button>`).join('');
    smenu.addEventListener('click', e => {
      const b = e.target.closest('[data-o]'); if (!b) return;
      if (b.dataset.o === 'sil') return silSilahla(b, () => eylem('sil', id));
      if (b.dataset.o === 'kopyala') { eylem('kopyala', id, b); return setTimeout(menuKapat, 900); }
      menuKapat(); eylem(b.dataset.o, id);
    });
    document.body.append(smenu);
    const r = smenu.getBoundingClientRect();
    smenu.style.left = Math.min(x, innerWidth - r.width - 8) + 'px';
    smenu.style.top = Math.min(y, innerHeight - r.height - 8) + 'px';
    smenu.querySelector('.mi').focus();
  }
  function menuKapat() { smenu?.remove(); smenu = null; }
  document.addEventListener('pointerdown', e => { if (smenu && !smenu.contains(e.target)) menuKapat(); }, true);
  document.addEventListener('keydown', e => {
    if (e.key === 'Escape' && smenu) { menuKapat(); e.stopPropagation(); }
    else if (e.key === 'Escape' && ort) { onizleKapat(); e.stopPropagation(); }
    else if (e.key === 'Tab' && ort) {  // odak önizleme içinde döner
      const l = [...ort.querySelectorAll('button:not([disabled]),video,audio,iframe')]; const i = l.indexOf(document.activeElement);
      if (e.shiftKey ? i <= 0 : i === l.length - 1) { e.preventDefault(); l[e.shiftKey ? l.length - 1 : 0]?.focus(); }
    }
  }, true);
  addEventListener('blur', menuKapat);

  Helm.sayfa('wake', {
    baslat(k) {
      kok = k;
      k.querySelector('.sarac').innerHTML = `<button class="yd" data-klasor aria-label="${t('wake.klasor')}" title="${t('wake.klasor')}">${ik('folder')}</button><button class="hapd kir" data-sec>${ik('up')}${t('wake.wake_ile_gonder')}</button>`;
      const bas = (ad, cls) => `<section class="w-liste ${cls}"><h2 class="grup-bas">${t(ad)} <span class="mono num">0</span></h2><div class="w-grup"></div><div class="w-bos"><span class="kk">${ik(cls === 'w-gelen' ? 'phone' : 'up')}</span>${t(ad + '_yok')}</div></section>`;
      k.querySelector('.govde').innerHTML = `<div class="w-birak"><div class="w-sutun">
        <article class="kutu w-canli" hidden></article>
        ${bas('wake.gelen', 'w-gelen')}${bas('wake.giden', 'w-giden')}
        <div class="grup w-sagtik"><div class="satir"><span class="ikon">${SAG_IK}</span><div class="metin"><div class="m1">${t('wake.sag_tik_menu')}</div><div class="m2">${t('wake.gezgin')}</div></div><button class="anh" role="switch" aria-checked="false" data-sw="sagtik" aria-label="${t('wake.sag_tik_menu')}"></button></div></div>
      </div><div class="w-perde" aria-hidden="true"><span>${ik('up')}</span><b>${t('wake.birak')}</b></div></div>`;
      // sayfanın tamamı bırakma alanı; Göz'ün link bırakma katmanı bu sayfada tetiklenmez
      const bk = k.querySelector('.w-birak');
      k.addEventListener('dragover', e => { e.preventDefault(); e.stopPropagation(); const ic = bk.contains(e.target); e.dataTransfer.dropEffect = ic ? 'copy' : 'none'; bk.classList.toggle('ust', ic); });
      k.addEventListener('dragleave', e => { if (!k.contains(e.relatedTarget)) bk.classList.remove('ust'); });
      k.addEventListener('drop', e => { e.preventDefault(); bk.classList.remove('ust'); if (!bk.contains(e.target)) e.stopPropagation(); else setTimeout(yokla, 300); });
      k.addEventListener('click', async e => {
        if (e.target.closest('.w-ort')) return;
        const b = e.target.closest('button');
        if (!b) { const s = e.target.closest('[data-onz]'); if (s) onizleAc(s.dataset.id); return; }
        const a = api(); if (!a) return;
        if (b.hasAttribute('data-sec')) yeni(await a.sec());
        else if (b.hasAttribute('data-klasor')) a.klasor();
        else if (b.dataset.ac) a.ac(b.dataset.ac);
        else if (b.dataset.goster) a.goster(b.dataset.goster);
        else if (b.dataset.iptal) yeni(await a.iptal(b.dataset.iptal));
        else if (b.dataset.yeniden) yeni(await a.yeniden(b.dataset.yeniden));
        else if (b.dataset.sw === 'sagtik') { await a.sagtik(!b.classList.contains('on')); yokla(); }
      });
      k.addEventListener('contextmenu', e => {
        const s = e.target.closest('[data-onz]'); if (!s) return;
        e.preventDefault(); e.stopPropagation(); menuAc(e.clientX, e.clientY, s.dataset.id, s.dataset.yon);
      });
      k.addEventListener('keydown', e => {
        const s = e.target.closest?.('[data-onz]');
        if (!s || e.target !== s) return;
        if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); onizleAc(s.dataset.id); }
        else if (e.key === 'ContextMenu' || e.shiftKey && e.key === 'F10') { e.preventDefault(); const r = s.getBoundingClientRect(); menuAc(r.left + 70, r.bottom - 6, s.dataset.id, s.dataset.yon); }
      });
      api()?.bagla();
      durumYaz();
    },
    gorunur(acik) { gor = acik; if (acik) yokla(); else { menuKapat(); onizleKapat(true); if (!D?.canli?.length) { clearTimeout(zam); zam = 0; } } },
  });
})();
