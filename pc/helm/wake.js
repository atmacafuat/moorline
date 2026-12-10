/* Wake sayfası: telefon ↔ PC dosya aktarımı (arka uç masaustu/src/wake.rs, köprü Helm.api('wake')).
   Görünürken saniyede bir durum() (aktarım sürerken 400 ms); görünmezken çağrı yok.
   Bırak kartı: sürükle-bırak (tam yol pywebview DOM olayıyla Python'a gider, bagla()) ya da Dosya seç → giden kuyruğu.
   Telefon kartı bağlantıyı Helm.tel / 'helm-telefon' olayından, sayı ve hızı Wake durumundan alır. */
(() => {
  const AZ = matchMedia('(prefers-reduced-motion: reduce)');
  const ik = i => `<svg class="ic"><use href="#${i}"/></svg>`;
  const TEL_SVG = (w, h, r, s) => `<svg viewBox="0 0 ${w} ${h}" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><rect x="1" y="1" width="${w - 2}" height="${h - 2}" rx="${r}"/><rect x="${w / 2 - w * .16}" y="${h * .05}" width="${w * .32}" height="${h * .047}" rx="${h * .023}" fill="currentColor" stroke="none"/>
    <g transform="translate(${w / 2} ${h / 2}) scale(${s}) translate(-12 -12)"><path d="M13 9.6L3.4 5M13 14.4L3.4 19"/><path class="w-oz" d="M21 12C19.3 14.2 16.6 14.8 12.8 14.7V9.3C16.6 9.2 19.3 9.8 21 12Z"/></g></svg>`;

  // bırakma kartı: tekne + V izi tek yatay eksende (taslak çizimi)
  const kq = 404, cy = 78, uc = 140;
  const kol = (dy, yay, c) => `<path class="kol ${c}" d="M${kq} ${cy - 14}Q${(kq + uc) / 2} ${cy - 14 - dy * .42 - yay} ${uc} ${cy - 14 - dy}M${kq} ${cy + 14}Q${(kq + uc) / 2} ${cy + 14 + dy * .42 + yay} ${uc} ${cy + 14 + dy}"/>`;
  const TEKNE = `<defs><linearGradient id="wz-g" gradientUnits="userSpaceOnUse" x1="${uc}" y1="0" x2="${kq}" y2="0"><stop offset="0" stop-color="var(--kart-yazi)" stop-opacity="0"/><stop offset=".55" stop-color="var(--kart-yazi)" stop-opacity=".45"/><stop offset="1" stop-color="var(--kart-yazi)" stop-opacity=".95"/></linearGradient></defs>
    <g class="iz-g">${kol(46, 0, 'k')}${kol(58, 8, 'd')}${kol(30, -4, 'd')}<path class="kopuk" d="M${kq - 6} ${cy}L${uc + 60} ${cy}"/><path class="kopuk" d="M${kq - 10} ${cy - 5}L${uc + 110} ${cy - 9}M${kq - 10} ${cy + 5}L${uc + 110} ${cy + 9}"/></g>
    <g class="govdeg"><path class="tekne" d="M${kq} ${cy - 20}H${kq + 58}C${kq + 80} ${cy - 20} ${kq + 94} ${cy - 9} ${kq + 100} ${cy}C${kq + 94} ${cy + 9} ${kq + 80} ${cy + 20} ${kq + 58} ${cy + 20}H${kq}Q${kq - 4} ${cy} ${kq} ${cy - 20}Z"/>
      <path class="guverte" d="M${kq + 8} ${cy - 12}H${kq + 56}C${kq + 70} ${cy - 12} ${kq + 80} ${cy - 6} ${kq + 84} ${cy}C${kq + 80} ${cy + 6} ${kq + 70} ${cy + 12} ${kq + 56} ${cy + 12}H${kq + 8}"/>
      <rect class="kamara" x="${kq + 18}" y="${cy - 8}" width="30" height="16" rx="5"/><path class="pruva" d="M${kq + 88} ${cy}h4"/></g>`;

  // boş durum çizimleri (taslak dili: ince çizgi, tek kırmızı öz)
  const DOSYA = (x, y) => `<path d="M${x} ${y}h22l10 10v32a3 3 0 0 1-3 3H${x}a3 3 0 0 1-3-3V${y + 3}a3 3 0 0 1 3-3z"/><path d="M${x + 22} ${y}v10h10"/>`;
  const TELK = (x, y) => `<rect x="${x}" y="${y}" width="34" height="64" rx="8"/><path d="M${x + 13} ${y + 6}h8"/>`;
  const GIDEN_C = `<svg class="ciz" viewBox="0 0 190 120">${DOSYA(22, 38)}<path d="M62 60L138 34M62 60L138 86"/><path d="M62 60L118 48M62 60L118 72" stroke-dasharray="2 5"/>${TELK(144, 28)}<path d="M168 60c-4 5-10 6-17 6V54c7 0 13 1 17 6z" fill="var(--kir)" stroke="var(--kir)"/></svg>`;
  const GELEN_C = `<svg class="ciz" viewBox="0 0 190 120"><path d="M150 60L30 22M150 60L30 98"/><path d="M150 60L70 44M150 60L70 76" stroke-dasharray="2 5"/><path d="M174 60c-6 8-16 10-28 10V50c12 0 22 2 28 10z" fill="var(--ikincil)"/></svg>`;

  // sağ tık sahnesi: Gezgin'de dosya, açık menü, "Wake ile gönder" vurgulu, iz telefona
  const DSY = (r, ic) => `<svg viewBox="0 0 34 40"><path d="M4 2h18l8 8v26a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2z" fill="var(--yuzey)" stroke="${r}" stroke-width="1.2"/><path d="M22 2v8h8" fill="none" stroke="${r}" stroke-width="1.2"/>${ic(r)}</svg>`;
  const IC = {
    video: r => `<rect x="8" y="20" width="18" height="11" rx="2" fill="${r}" opacity=".35"/><path d="M15 23v5l4-2.5z" fill="${r}"/>`,
    metin: r => `<path d="M8 18h18M8 23h14M8 28h17" stroke="${r}" stroke-width="1.4" stroke-linecap="round"/>`,
    resim: r => `<rect x="8" y="18" width="18" height="13" rx="2" fill="none" stroke="${r}" stroke-width="1.2"/><path d="M9 30l6-6 4 4 3-3 4 4" fill="none" stroke="${r}" stroke-width="1.2"/>`,
  };
  const SAHNE = `<div class="dsy">${DSY('var(--gumus)', IC.metin)}</div><div class="dsy">${DSY('var(--gumus)', IC.resim)}</div><div class="dsy sec">${DSY('var(--kir)', IC.video)}</div>
    <div class="menu"><div class="mi"><i></i></div><div class="ay"></div><div class="mi ust">${Helm.sim('wake', 'on')}${t('wake.wake_ile_gonder')}</div><div class="mi"><i style="width:44%"></i></div><div class="ay"></div><div class="mi"><i style="width:28%"></i></div></div>
    <div class="mt-tel">${TEL_SVG(44, 84, 10, .9)}</div><svg class="iz-m" aria-hidden="true"></svg>
    <svg class="imlec" viewBox="0 0 18 22"><path d="M2 1.5v16l4.2-3.8 2.7 6 2.6-1.2-2.7-5.8H15z" fill="#fff" stroke="#000" stroke-width="1.1" stroke-linejoin="round"/></svg>`;

  let kok, mt, D = null, zam = 0, gor = false;
  const api = () => Helm.api('wake');
  const esc = t => String(t ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
  const url = u => /^(https?:|data:image\/)/i.test(u || '') ? esc(u) : '';
  const boyut = b => (b = +b || 0) < 1e3 ? `${b} B` : b < 1e6 ? `${(b / 1e3).toFixed(0)} KB` : b < 1e9 ? `${(b / 1e6).toFixed(b < 1e7 ? 1 : 0)} MB` : `${(b / 1e9).toFixed(2)} GB`;
  const once = (z, s) => { const d = s - z; return d < 60 ? t('wake.simdi') : d < 3600 ? t('wake.dk', { n: Math.floor(d / 60) }) : d < 86400 ? t('wake.sa', { n: Math.floor(d / 3600) }) : d < 172800 ? t('wake.dun') : new Date(z * 1000).toLocaleDateString(window.dil === 'en' ? 'en-US' : 'tr-TR', { day: 'numeric', month: 'short' }); };
  const hz = h => `${h >= 100 ? Math.round(h) : h} MB/s`;
  const turIk = ad => { const u = ad.split('.').pop().toLowerCase(); return /^(heic|heif|jpe?g|png|gif|webp|dng|tiff?)$/.test(u) ? 'foto' : /^(mp4|mov|m4v|mkv|webm|avi)$/.test(u) ? 'play' : 'doc'; };
  const HALKA = `<span class="halka"><svg class="hr" viewBox="0 0 30 30"><circle cx="15" cy="15" r="12" stroke="var(--yuzey3)"/><circle class="hp" cx="15" cy="15" r="12" stroke="var(--murekkep)" stroke-dasharray="75.4" stroke-dashoffset="75.4" stroke-linecap="round"/></svg><svg class="tk" viewBox="0 0 30 30"><path pathLength="1" d="M9 15.5l4 4 8-9"/></svg></span>`;

  const durumYaz = () => {
    const tl = Helm.tel, d = tl.d;
    kok.querySelector('.w-izgara').dataset.d = d;
    const c = D?.canli?.[0], hiz = c ? c.hiz : [...(D?.gelen || []), ...(D?.giden || [])].sort((a, b) => b.zaman - a.zaman).find(x => x.hiz)?.hiz;
    const bag = d === 'bagli' ? t('wake.bagli') : d === 'uzak' ? t('wake.uzakta') + (tl.t.includes('·') ? ' ·' + tl.t.split('·').pop() : '') : t('wake.esleme_yok');
    kok.querySelector('.w-tdurum').textContent = D && !D.acik ? t('wake.ag_kapali') : hiz && d !== 'yok' ? `${bag} · ${hz(hiz)}` : bag;
  };

  // satır simgesi: resimde gerçek küçük resim (127.0.0.1 jetonlu uç; HEIC PC'de çevrilir), yüklenmezse tür simgesi kalır
  const kk = o => `<span class="kk">${ik(turIk(o.ad))}${turIk(o.ad) === 'foto' && D?.onizle
    ? `<img class="kkr" src="${url(D.onizle)}${esc(o.id)}?j=${esc(D.jeton)}&k=1" alt="" loading="lazy" decoding="async" data-sil>` : ''}</span>`;
  const ONZ = (yon, c) => c ? '' : ` data-onz data-yon="${yon}" tabindex="0" role="button" aria-haspopup="dialog"`;
  // satırlar: aynı id ve aynı durumdaki satır yeniden kurulmaz, yalnız ilerleme/alt yazı değişir (geçişler oynasın)
  function gidenSatir(o, c, s) {
    const d = c ? 'iniyor' : o.durum === 'gitti' ? 'tamam' : o.durum;
    const alt = c ? `${hz(c.hiz)} · ${boyut(c.alinan)} / ${boyut(c.boy)}` : d === 'tamam' ? `${boyut(o.boy)} · ${o.hiz ? hz(o.hiz) : once(o.zaman, s)}` : d === 'yok' || d === 'hata' ? `${boyut(o.boy)} · ${(o.neden === 'Yer yok' ? t('ortak.yer_yok') : o.neden) || t('wake.yok')}` : d === 'gidiyor' ? `${boyut(o.boy)} · ${hz(o.hiz)}` : boyut(o.boy);
    const sag = d === 'bekliyor' ? `<span class="bk">${ik('queue')}</span><button class="hapd yuv iptal" data-iptal="${esc(o.id)}" aria-label="${t('wake.vazgec')}">${ik('x')}</button>` : d === 'yok' || d === 'hata' ? `<span class="bk">${ik('uyari')}</span><button class="hapd yuv" data-yeniden="${esc(o.id)}" aria-label="${t('wake.yeniden_dene')}">${ik('tekrar')}</button><button class="hapd yuv iptal" data-iptal="${esc(o.id)}" aria-label="${t('wake.vazgec')}">${ik('x')}</button>` : HALKA;
    return { d, alt, oran: c ? c.alinan / Math.max(1, c.boy) : d === 'tamam' || d === 'gidiyor' ? 1 : 0,
      html: `<div class="satir ak${c ? '' : ' w-ac'}" data-id="${esc(o.id)}"${ONZ('giden', c)}>${kk(o)}<div class="metin"><div class="m1 mono" title="${esc(o.ad)}">${esc(o.ad)}</div><div class="m2 mono"></div></div><span class="sag">${sag}</span><span class="ilr"><i></i></span></div>` };
  }
  function gelenSatir(o, c, s) {
    const alt = c ? `${hz(c.hiz)} · ${boyut(c.alinan)} / ${boyut(c.boy)}` : `${boyut(o.boy)} · ${once(o.zaman, s)}${o.hiz ? ' · ' + hz(o.hiz) : ''}`;
    const sag = c ? HALKA : `<span class="eylem"><button class="hapd" data-ac="${esc(o.id)}">${t('wake.ac')}</button><button class="hapd yuv" data-goster="${esc(o.id)}" aria-label="${t('wake.klasorde_goster')}">${ik('folder')}</button></span>`;
    return { d: c ? 'iniyor' : 'tamam', alt, oran: c ? c.alinan / Math.max(1, c.boy) : 1,
      html: `<div class="satir ak${c ? '' : ' ust w-ac'}" data-id="${esc(o.id)}"${ONZ('gelen', c)}>${kk(o)}<div class="metin"><div class="m1 mono" title="${esc(o.ad)}">${esc(o.ad)}</div><div class="m2 mono"></div></div><span class="sag">${sag}</span><span class="ilr"><i></i></span></div>` };
  }
  function listeCiz(kutu, ogeler, satir) {
    const g = kutu.querySelector('.w-grup'), s = D.simdi;
    kutu.querySelector('.kb .mono').textContent = ogeler.length;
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
      e.querySelector('.ilr i').style.width = (r.oran * 100).toFixed(1) + '%';
      const hp = e.querySelector('.hp'); if (hp) hp.style.strokeDashoffset = (75.4 * (1 - r.oran)).toFixed(1);
      sira.push(e); eski.delete(o.id);
    }
    eski.forEach(e => e.remove());
    sira.forEach((e, i) => { if (g.children[i] !== e) g.insertBefore(e, g.children[i] || null); });
  }
  function ciz() {
    if (!D) return;
    const cg = new Map(D.canli.filter(c => c.yon === 'giden').map(c => [c.id, c])), cl = D.canli.filter(c => c.yon === 'gelen');
    const [gk, ek] = kok.querySelectorAll('.w-liste');
    listeCiz(gk, D.giden.map(o => [o, cg.get(o.id)]), gidenSatir);
    let partiler = gk.querySelector('.w-partiler');
    if (!partiler) { partiler = document.createElement('div'); partiler.className = 'w-partiler'; gk.querySelector('.w-grup').before(partiler); }
    const eskiParti = new Map([...partiler.children].map(e => [e.dataset.parti, e]));
    for (const p of (D.partiler || []).filter(p => p.toplam > 1)) {
      let e = eskiParti.get(p.id);
      if (!e) { e = document.createElement('div'); e.className = 'satir ak w-parti'; e.dataset.parti = p.id;
        e.innerHTML = `${ik('queue')}<span class="mono"></span>${HALKA}`; partiler.append(e); }
      const oran = p.boy ? Math.min(1, p.giden_bayt / p.boy) : p.biten / p.toplam;
      e.querySelector('.mono').textContent = `${p.biten} / ${p.toplam} · ${boyut(p.giden_bayt)} / ${boyut(p.boy)}`;
      e.querySelector('.hp').style.strokeDashoffset = (75.4 * (1 - oran)).toFixed(1);
      e.classList.toggle('bitti', p.biten === p.toplam); e.classList.toggle('hata', p.hata > 0);
      e.setAttribute('aria-label', `${p.biten} / ${p.toplam}`); eskiParti.delete(p.id);
    }
    eskiParti.forEach(e => e.remove());
    listeCiz(ek, [...cl.map(c => [{ ...c, zaman: D.simdi }, c]), ...D.gelen.map(o => [o, null])], gelenSatir);
    const say = kok.querySelectorAll('.w-say b');
    say[0].textContent = D.gelen.length; say[1].textContent = D.giden.length;
    const sw = kok.querySelector('[data-sw="sagtik"]');
    sw.classList.toggle('on', D.sagtik); sw.setAttribute('aria-checked', D.sagtik);
    kok.querySelector('.w-sagtik').classList.toggle('kapali', !D.sagtik);
    Helm.rz('wake', D.giden.filter(o => o.durum === 'bekliyor').length);
    durumYaz();
  }
  async function yokla() {
    clearTimeout(zam);
    if (!gor) return;
    try { const d = await api()?.durum(); if (d) { d.ilk = !D; D = d; ciz(); } } catch (e) { console.error(e); }
    if (gor) zam = setTimeout(yokla, D?.canli?.length ? 400 : 1000);
  }
  const yeni = d => { if (d) { d.ilk = false; D = d; ciz(); yokla(); } };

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

  // iz: menüdeki "Wake ile gönder" satırından telefona (sahne boyutu değişince yeniden çizilir)
  function izCiz() {
    const iz = mt.querySelector('.iz-m'), m = mt.querySelector('.mi.ust'), tel = mt.querySelector('.mt-tel'), f = mt.querySelector('.dsy.sec');
    if (!mt.offsetWidth) return;
    const k = mt.getBoundingClientRect(), a = m.getBoundingClientRect(), b = tel.getBoundingClientRect(), c = f.getBoundingClientRect();
    // V izi: kollar seçili dosyada açılır, tepe telefonda
    const x0 = c.right - k.left + 4, y0 = c.top + c.height / 2 - k.top, x1 = b.left - k.left - 6, y1 = b.top + b.height / 2 - k.top;
    const yol = (dy, s, w, cl = '') => `<path pathLength="1" class="${cl}" d="M${x0} ${y0 + dy}Q${x1 - 14} ${y0 + dy * .4} ${x1} ${y1}" stroke="${s}" stroke-width="${w}"/>`;
    iz.innerHTML = yol(0, 'var(--gumus)', 1.5) + yol(-12, 'var(--ikincil)', 1.2, 'k') + yol(12, 'var(--ikincil)', 1.2, 'k');
    const im = mt.querySelector('.imlec');
    im.style.transform = `translate(${a.left - k.left + Math.min(150, a.width * .78)}px,${a.top - k.top + a.height * .55}px)`;
  }
  // girişte bir kez: tekne kayar, iz açılır, sahnedeki iz çizilir (sürekli hareket yok)
  function giris() {
    if (AZ.matches) return;
    const o = { easing: 'cubic-bezier(.2,.9,.2,1)', fill: 'backwards' };
    kok.querySelector('.iz-g').animate([{ transform: 'scaleX(0)', opacity: 0 }, { transform: 'none', opacity: 1 }], { ...o, duration: 900, delay: 260 });
    kok.querySelector('.govdeg').animate([{ transform: 'translateX(-60px)', opacity: 0 }, { transform: 'translateX(6px)', opacity: 1, offset: .7 }, { transform: 'none' }], { ...o, duration: 800, delay: 120 });
    mt.querySelectorAll('.iz-m path').forEach((p, i) => p.animate([{ strokeDashoffset: 1 }, { strokeDashoffset: 0 }], { ...o, duration: 700, delay: 520 + i * 70 }));
  }

  Helm.sayfa('wake', {
    baslat(k) {
      kok = k;
      k.querySelector('.sbas small').innerHTML = `<span>${t('wake.indirilenler')}\\Wake</span>`;
      k.querySelector('.govde').innerHTML = `<div class="w-izgara">
        <div class="w-birak kahraman" data-g><svg class="w-ciz" viewBox="0 0 640 156" preserveAspectRatio="xMidYMid meet" aria-hidden="true">${TEKNE}</svg>
          <div class="w-alt"><span class="serif">${t('wake.birak')}</span><button class="hapd" data-sec>${ik('folder')}${t('wake.dosya_sec')}</button></div></div>
        <div class="kutu w-tel" data-g><div class="w-tciz">${TEL_SVG(76, 150, 16, 1.6)}</div>
          <div class="w-tbilgi"><div class="w-tad serif">iPhone</div><div class="w-tdurum mono"></div>
            <div class="w-say"><div><b>0</b><span>${t('wake.gelen')}</span></div><div><b>0</b><span>${t('wake.giden')}</span></div></div></div></div>
        <div class="kutu w-liste" data-g><div class="kb">${t('wake.giden')} <span class="mono">0</span></div><div class="grup w-grup"></div><div class="bosd">${GIDEN_C}<b>${t('wake.giden_yok')}</b></div></div>
        <div class="kutu w-liste" data-g><div class="kb">${t('wake.gelen')} <span class="mono">0</span><div class="sagda"><button class="hapd" data-klasor>${ik('folder')}${t('wake.klasor')}</button></div></div><div class="grup w-grup"></div><div class="bosd">${GELEN_C}<b>${t('wake.gelen_yok')}</b></div></div>
        <div class="kutu w-sagtik" data-g><div class="kb">${t('wake.sag_tik')} <span class="mono">${t('wake.gezgin')}</span><div class="sagda"><button class="anh" role="switch" aria-checked="false" data-sw="sagtik" aria-label="${t('wake.sag_tik_menu')}"></button></div></div><div class="mt">${SAHNE}</div></div>
      </div>`;
      mt = k.querySelector('.mt');
      // yalnız Bırak kartı kabul eder; Göz'ün link bırakma katmanı bu sayfada tetiklenmez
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
      document.addEventListener('helm-telefon', durumYaz);
      new ResizeObserver(izCiz).observe(mt);
      durumYaz(); izCiz();
    },
    gorunur(acik) { gor = acik; if (acik) { izCiz(); giris(); yokla(); } else { clearTimeout(zam); menuKapat(); onizleKapat(true); } },
  });
})();
