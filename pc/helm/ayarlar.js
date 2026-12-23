/* Ayarlar sayfası (tasarım v3): tek sütun; Cihazlar · Bağlantı · Modüller · Dosyalar'da aç · Yakınlık · Bildirimler · Sen · Veri ve yedek · Hakkında.
   Her satır: simge + kısa ad + durum. Sen/Veri satırlarını goz.js bağlar (kisiCiz, durumCiz); bu dosya Cihazlar durumu, Modüller, Bildirimler, Hakkında.
   Göz yoklaması yok: sayfa görünür olunca goz.durum/canli, helm.ayarlar, modül durumları bir kez; görünürken yalnız Kumanda durumu 2 sn'de bir.
   Telefon durumu kabuktaki 'helm-telefon' olayından.
   Bildirim tercihleri ayar.json "bildirim"de (helm.bildirim): Telefon → PC toast'u ve PC → telefon kuyruğu buna bakar (masaustu/src/telefon.rs). */
(() => {
  const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const ic = i => `<svg class="ic"><use href="#${i}"/></svg>`;
  let zam = 0;
  const HAL = { canli: t('ayar.d_dinliyor'), basliyor: t('ayar.d_basliyor'), kapali: t('ayar.d_kapali'), eksik: t('ayar.d_bulunamadi'), hata: t('ayar.d_baslamadi') };
  const ASAMA = { canli: t('ayar.d_canli'), bekliyor: t('ayar.d_bekliyor'), basliyor: t('ayar.d_basliyor'), kapali: t('ayar.d_kapali'), eksik: t('ayar.d_eksik'), hata: t('ayar.d_hata'), zaten: t('ayar.d_acik'), acik: t('ayar.d_acik') };
  const AD = { goz: t('kabuk.goz'), ses: t('kabuk.ses'), wake: t('kabuk.wake'), ekran: t('kabuk.ekran'), kamera: t('kabuk.kamera'), kumanda: t('kabuk.pc') };
  const MODLAR = ['goz', 'ses', 'wake', 'ekran', 'kamera', 'kumanda'];
  const MOD = {};  // ad → {d: 'on'|'bekle'|'', t}

  // ---- Bildirimler: telefon → PC açık (tür tür), PC → telefon varsayılan kapalı ----
  const YON = {
    tel_pc: { ad: t('ayar.y_tel_pc'), ik: 'phone', acik: true, tur: [['pil', '#pil', t('ayar.t_pil')], ['dosya', 'wake', t('ayar.t_dosya')], ['pano', '#pano', t('ayar.t_pano')]] },
    pc_tel: { ad: t('ayar.y_pc_tel'), ik: 'pc', acik: false, tur: [['inceleme', 'goz', t('ayar.t_inceleme')], ['dosya', 'wake', t('ayar.t_dosya')]] },
  };
  function bilOku(s = {}) {
    const o = {};
    for (const [y, t] of Object.entries(YON)) {
      const v = s[y] || {};
      o[y] = { acik: typeof v.acik === 'boolean' ? v.acik : t.acik, tur: Object.fromEntries(t.tur.map(([k]) => [k, v.tur?.[k] !== false])) };
    }
    return o;
  }
  let BIL = bilOku();
  const bilYaz = () => Helm.api('helm')?.bildirim?.(BIL)?.catch(console.error);
  const bilAl = async () => { try { const s = await Helm.api('helm')?.bildirim?.(); if (s) { BIL = bilOku(s); bilCiz(); } } catch (e) { console.error(e); } };
  const sw = (on, a) => `<button class="anh${on ? ' on' : ''}" role="switch" aria-checked="${on}" ${a}></button>`;
  const simge = i => i[0] === '#' ? ic(i.slice(1)) : Helm.sim(i);
  function bilCiz() {
    $('#a-bil').innerHTML = Object.entries(YON).map(([y, yo]) => {
      const b = BIL[y], n = yo.tur.filter(([k]) => b.tur[k]).length;
      return `<div class="grup a-yon${b.acik ? '' : ' kapali'}" data-yon="${y}">
        <div class="satir"><span class="ikon">${ic(yo.ik)}</span><div class="metin"><div class="m1">${yo.ad}</div><div class="m2">${b.acik ? `${n}/${yo.tur.length}` : t('ayar.d_kapali')}</div></div>${sw(b.acik, `data-y="${y}" aria-label="${yo.ad}"`)}</div>
        ${yo.tur.map(([k, i, a]) => `<div class="satir a-tur"${b.acik ? '' : ' hidden'}><span class="ikon">${simge(i)}</span><div class="metin"><div class="m1">${a}</div></div>${sw(b.tur[k], `data-y="${y}" data-t="${k}" aria-label="${yo.ad} · ${a}"`)}</div>`).join('')}
      </div>`;
    }).join('');
  }
  document.addEventListener('click', e => {
    const b = e.target.closest('#a-bil .anh'); if (!b) return;
    const y = BIL[b.dataset.y];
    if (b.dataset.t) y.tur[b.dataset.t] = !y.tur[b.dataset.t]; else y.acik = !y.acik;
    bilYaz(); bilCiz();
    $(`#a-bil .anh[data-y="${b.dataset.y}"]${b.dataset.t ? `[data-t="${b.dataset.t}"]` : ':not([data-t])'}`)?.focus();
  });

  // ---- Dosyalar'da aç: smb://<ip> + Windows paylaşım ayarı ----
  let SMB = '';
  const smbAl = async () => { try { const a = await Helm.api('helm').smb_adres(); SMB = a?.url || ''; $('#a-smb-url').textContent = SMB || '—'; } catch (e) { console.error(e); } };
  $('#a-smb-kop').onclick = async () => {
    if (!SMB) return;
    const m = $('#a-smb-kop .m2');
    m.textContent = await Helm.api('goz').panoya(SMB) ? t('ayar.kopyalandi_k') : t('ayar.kopyalanamadi_k');
    setTimeout(() => m.textContent = t('ayar.kopyala_k'), 1400);
  };
  $('#a-smb-ayar').onclick = () => Helm.api('helm').smb_ayar()?.catch?.(console.error);
  $('#a-kilit').onclick = () => Helm.api('helm').kilit_ayar()?.catch?.(console.error);
  $('#a-caldir').onclick = () => Helm.api('helm').telefon_caldir()?.catch?.(console.error);

  // ---- Modüller ----
  const acikMod = () => MODLAR.filter(m => { const r = $(`.rd[data-s="${m}"]`); return r && !r.hidden; });
  function modKur() {
    $('#a-mod').innerHTML = acikMod().map(m => `<button class="satir a-m" data-m="${m}"><span class="ikon">${Helm.sim(m)}</span><div class="metin"><div class="m1">${AD[m]}</div><div class="m2" data-d></div></div><i class="dur"></i>${ic('sag')}</button>`).join('');
    $('#a-mods').hidden = !acikMod().length;
    modCiz();
  }
  function koy(m, d, t) { MOD[m] = { d: d === true ? 'on' : d || '', t: t || '' }; }
  function modCiz() {
    for (const b of $$('#a-mod .a-m')) {
      const d = MOD[b.dataset.m] || { d: '', t: '' };
      b.querySelector('[data-d]').textContent = d.t;
      b.querySelector('.dur').dataset.d = d.d === 'on' ? 'var' : d.d;
      b.querySelector('svg.s')?.classList.toggle('on', d.d === 'on');
    }
  }
  document.addEventListener('click', e => { const b = e.target.closest('#a-mod .a-m'); if (b) Helm.git(b.dataset.m); });

  // ---- Cihazlar: telefon satırı (eşleşme yoksa "Telefonu bağla") ----
  function telefon(tl) {
    const r = $('#a-cihaz'); r.dataset.d = tl.d;
    $('#a-tel').textContent = tl.d === 'yok' ? t('ayar.telefonu_bagla') : tl.d === 'bekliyor' ? t('ayar.onay_bekliyor') : (tl.t || 'iPhone').split('·')[0].trim();
    r.querySelector('.dur').dataset.d = tl.d === 'bagli' ? 'var' : tl.d === 'bekliyor' ? 'nabiz' : tl.d === 'uzak' ? 'bekle' : '';
    r.querySelector('.ikon').innerHTML = ic(tl.d === 'yok' ? 'arti' : 'phone');
    $('#a-ekle').hidden = tl.d === 'yok';
  }
  // "Telefon ekle · QR göster": eşleşme ekranı (cihaz.js); telefon yokken üstteki satır zaten "Telefonu bağla"
  $('#a-cih .grup').insertAdjacentHTML('beforeend', `<button class="satir" id="a-ekle" hidden><span class="ikon">${ic('arti')}</span><div class="metin"><div class="m1">${t('ayar.telefon_ekle')}</div></div><span class="a-lb">${t('ayar.qr_goster')}</span></button>`);
  $('#a-ekle').onclick = () => Helm.eslesAc?.();
  // Hakkında › güncelleme denetle: yalnız güncellemeli derlemede (köprüde metot varsa)
  function gunKur() {
    if (!Helm.api('helm')?.guncel_denetle) return;
    $('#a-hak .grup').insertAdjacentHTML('beforeend', `<button class="satir" id="a-gun"><span class="ikon">${ic('tekrar')}</span><div class="metin"><div class="m1">${t('ayar.gun_denetle')}</div><div class="m2" role="status"></div></div></button>`);
    const b = $('#a-gun'), m = b.querySelector('.m2');
    b.onclick = async () => {
      b.disabled = true; m.textContent = t('ayar.gun_bakiliyor');
      let r = null;
      try { r = await Helm.api('helm').guncel_denetle(); } catch (e) { console.error(e); }
      m.textContent = r?.d === 'yok' ? t('ayar.gun_yok') : r?.s ? t('kabuk.guncel', { s: r.s }) : t('ayar.gun_hata');
      b.disabled = false;
    };
  }
  document.addEventListener('helm-telefon', e => { if (Helm.gorunur('ayarlar')) telefon(e.detail); });

  // ---- Bağlantı kontrolü (masaustu/src/teshis.rs): üstte tek satır özet; sorunlu/bilinmeyen satırlar hep, kalanı özete basınca ----
  const KONTROL = {  // id → [simge, ad, kullanan sayfalar, düzeltme düğmesi]
    uc: ['phone', t('ayar.k_uc'), []],
    ag: ['link', t('ayar.k_ag'), [], t('ayar.k_degistir')],
    duvar: ['shield', t('ayar.k_duvar'), [], t('ayar.k_izin_ver')],
    net: ['set', '.NET 10', ['ses', 'ekran', 'kamera'], t('ekran.net_indir')],
    apple: ['phone', 'Apple Devices', ['ekran', 'kamera'], t('ekran.net_indir')],
    ffmpeg: ['play', 'ffmpeg', ['goz', 'ekran', 'kamera']],
    ytdlp: ['reel', 'yt-dlp', ['goz']],
    ekran: ['h-ekran', t('ayar.k_ekran'), []],
    kamera: ['h-kamera', t('kamera.sanal'), []],
  };
  const KD = { dinliyor: t('ayar.d_dinliyor'), kapali: t('ayar.d_kapali'), hazir: t('ayar.d_hazir'), izinli: t('ayar.k_izinli'), izin_yok: t('ayar.k_izin_yok'), engelli: t('ayar.k_engelli'),
    ozel: t('ayar.k_ozel'), ortak: t('ayar.k_ortak'), etki: t('ayar.k_etki'), yok: t('ayar.k_yok'), kurulu_degil: t('ayar.k_yok'), inecek: t('ayar.k_inecek'), iniyor: t('ayar.k_iniyor') };
  const KI = { tamam: 'check', sorun: 'uyari', bilinmiyor: 'soru' };
  let KON = [], konAcik = false;
  function kontrolCiz(l) {
    KON = l.filter(x => KONTROL[x.id]);
    $('#a-bag').hidden = !KON.length;
    const say = h => KON.filter(x => x.hal === h).length, s = say('sorun'), b = say('bilinmiyor');
    const hal = s ? 'sorun' : b ? 'bilinmiyor' : 'tamam';
    const oz = s ? t(s === 1 ? 'ayar.k_sorun_1' : 'ayar.k_sorun_n', { n: s }) : b ? t('ayar.k_bilinmiyor_n', { n: b }) : t('ayar.k_hazir');
    $('#a-bagl').innerHTML = `<button class="satir a-oz" data-h="${hal}" aria-expanded="${konAcik}"><span class="ikon">${ic(KI[hal])}</span><div class="metin"><div class="m1" role="status">${oz}</div></div>${ic('sag')}</button>`
      + KON.map(x => {
        const [i, ad, kim, dugme] = KONTROL[x.id];
        return `<div class="satir a-k" data-k="${x.id}" data-h="${x.hal}"${konAcik || x.hal === 'sorun' || x.hal === 'bilinmiyor' ? '' : ' hidden'}><span class="ikon">${ic(x.hal === 'sorun' || x.hal === 'bilinmiyor' ? KI[x.hal] : i)}</span><div class="metin"><div class="m1">${ad}</div><div class="m2"><span class="a-kd">${KD[x.d] || t('ayar.k_bilinmiyor')}</span>${kim.length ? ' · ' + kim.map(m => AD[m]).join(' · ') : ''}</div></div>${x.duzelt && dugme ? `<button class="btn kucuk" data-duzelt="${x.id}" aria-label="${ad}: ${dugme}">${dugme}</button>` : x.hal === 'tamam' ? ic('check') : ''}</div>`;
      }).join('');
  }
  const kontrolAl = async () => { try { kontrolCiz((await Helm.api('helm').ayarlar()).bagimlilik || []); } catch (e) { console.error(e); } };
  $('#a-bagl').addEventListener('click', async e => {
    if (e.target.closest('.a-oz')) { konAcik = !konAcik; kontrolCiz(KON); $('.a-oz').focus(); return; }
    const b = e.target.closest('[data-duzelt]'); if (!b) return;
    b.disabled = true;
    // Ayar/mağaza penceresinden dönünce bir kez daha bakılır; güvenlik duvarı bitince döner
    if (b.dataset.duzelt !== 'duvar') window.addEventListener('focus', kontrolAl, { once: true });
    try { await Helm.api('helm').teshis_duzelt(b.dataset.duzelt); } catch (e) { console.error(e); }
    await kontrolAl();
  });

  async function kumanda() {
    clearTimeout(zam);
    if (!Helm.gorunur('ayarlar') || !Helm.api('kumanda') || !acikMod().includes('kumanda')) return;
    try {
      const d = await Helm.api('kumanda').durum(), n = (d.cihazlar || []).length;
      koy('kumanda', d.hazir || (d.hal === 'basliyor' ? 'bekle' : ''), [HAL[d.hal] || d.hal, d.hazir && d.ip, d.hazir && (n ? t(n === 1 ? 'ayar.cihaz_1' : 'ayar.cihaz_n', { n }) : t('ayar.cihaz_yok'))].filter(Boolean).join(' · '));
      modCiz();
    } catch (e) { console.error(e); }
    if (Helm.gorunur('ayarlar')) zam = setTimeout(kumanda, 2000);
  }

  const DURUM = {  // modül → durum() yorumu [durum, metin]
    ekran: d => [d.asama === 'canli' || (d.asama === 'bekliyor' && 'bekle'), ASAMA[d.asama] || d.asama],
    kamera: d => { const a = d.eksik && d.asama !== 'acik' ? 'eksik' : d.asama === 'acik' ? (d.bagli ? 'canli' : 'bekliyor') : d.asama; return [a === 'canli' || (a === 'bekliyor' && 'bekle'), ASAMA[a] || a]; },
    ses: d => { const s = d.s || {}, cal = s.bt?.asama === 'bagli' || !!s.yayin?.link; return [cal || (d.surec && 'bekle'), d.eksik ? t('ayar.d_eksik') : cal ? t('ayar.d_caliyor') : d.surec ? t('ayar.d_acik') : t('ayar.d_kapali')]; },
    wake: d => [d.acik && ((d.canli || []).length ? true : 'bekle'), !d.acik ? t('ayar.d_kapali') : (d.canli || []).length ? t(d.canli.length === 1 ? 'ayar.d_aktarim_1' : 'ayar.d_aktarim', { n: d.canli.length }) : t('ayar.d_hazir')],
  };
  async function bir_kez() {
    try {
      const g = Helm.api('goz');
      if (typeof durumCiz === 'function') durumCiz(await g.durum());
      const c = g.canli ? await g.canli() : {}, d = typeof durum === 'object' ? durum : {};
      koy('goz', d.acik && !d.api, !d.acik ? t('ayar.d_kapali') : d.api ? t('ayar.d_api_hatasi') : c.yeni ? t('ayar.d_yeni', { n: c.yeni }) : t('ayar.d_dinliyor'));
    } catch (e) { console.error(e); }
    telefon(Helm.tel); modCiz();
    await Promise.all(Object.entries(DURUM).filter(([m]) => acikMod().includes(m) && Helm.api(m)).map(async ([m, f]) => {
      try { const [d, t] = f(await Helm.api(m).durum()); koy(m, d, t); } catch (e) { console.error(e); }
    }));
    modCiz();
    if (typeof kisiCiz === 'function') kisiCiz().catch(console.error);
    try {
      const a = await Helm.api('helm').ayarlar();
      $('#a-surum').textContent = a.surum ? 'Moorline ' + a.surum : '';
      $('#a-ver').textContent = a.surum || '';
      kontrolCiz(a.bagimlilik || []);
    } catch (e) { console.error(e); }
  }

  function kisayol() {
    const l = [...$$('.rd[data-s]')].filter(b => !b.hidden).map(b => b.dataset.s);
    const s = l.map((a, i) => [Helm.sim(a), AD[a] || t('kabuk.ayarlar'), a === 'ayarlar' ? ['Ctrl', ','] : ['Ctrl', String(i + 1)]]);
    if (l.includes('goz')) s.splice(l.indexOf('goz') + 1, 0, [ic('link'), 'Link', ['Ctrl', 'V']], [ic('eye2'), t('ayar.ara'), ['Ctrl', 'F']]);
    $('#a-kisa').style.gridTemplateRows = `repeat(${Math.ceil(s.length / 2)},auto)`;  // iki sütun, yukarıdan aşağı okunur
    $('#a-kisa').innerHTML = s.map(([i, a, t]) => `<div class="ks">${i}${a}<span class="tus">${t.map(x => `<kbd>${x}</kbd>`).join('')}</span></div>`).join('');
  }

  Helm.sayfa('ayarlar', {
    baslat() { Helm.seg($('#temasec')); Helm.temaYenile(); bilCiz(); gunKur(); },
    gorunur(acik) {
      if (!acik) { clearTimeout(zam); return; }
      modKur(); kisayol(); telefon(Helm.tel); bilAl(); smbAl();
      bir_kez().then(kumanda);
    },
  });
})();
