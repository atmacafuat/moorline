/* Ayarlar sayfası: Cihazlar · Modüller · Bildirimler (sol) — Sen · Veri ve yedek · Hakkında (sağ). Dar pencerede tek sütun, Cihazlar en üstte.
   Her satır: simge + kısa ad + durum. Sen/Veri satırlarını goz.js bağlar (kisiCiz, durumCiz); bu dosya Cihazlar durumu, Modüller, Bildirimler, Hakkında.
   Göz yoklaması yok: sayfa görünür olunca goz.durum/canli, helm.ayarlar, modül durumları bir kez; görünürken yalnız Kumanda durumu 2 sn'de bir.
   Telefon durumu kabuktaki 'helm-telefon' olayından.
   Bildirim tercihleri ayar.json "bildirim"de (helm.bildirim): Telefon → PC toast'u ve PC → telefon kuyruğu buna bakar (masaustu/src/telefon.rs). */
(() => {
  const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const ic = i => `<svg class="ic"><use href="#${i}"/></svg>`;
  let zam = 0;
  const HAL = { canli: 'dinliyor', basliyor: 'başlıyor', kapali: 'kapalı', eksik: 'bulunamadı', hata: 'başlamadı' };
  const ASAMA = { canli: 'canlı', bekliyor: 'bekliyor', basliyor: 'başlıyor', kapali: 'kapalı', eksik: 'eksik', hata: 'hata', zaten: 'açık', acik: 'açık' };
  const AD = { goz: 'Göz', ses: 'Conch', wake: 'Wake', ekran: 'Ekran', kamera: 'Kamera', kumanda: 'PC' };
  const MODLAR = ['goz', 'ses', 'wake', 'ekran', 'kamera', 'kumanda'];
  const MOD = {};  // ad → {d: 'on'|'bekle'|'', t}

  // ---- Bildirimler: telefon → PC açık (tür tür), PC → telefon varsayılan kapalı ----
  const YON = {
    tel_pc: { ad: 'Telefon → PC', ik: 'phone', acik: true, tur: [['inceleme', 'goz', 'İnceleme'], ['pil', '#pil', 'Pil'], ['conch', 'ses', 'Conch'], ['dosya', 'wake', 'Dosya'], ['pano', '#pano', 'Pano']] },
    pc_tel: { ad: 'PC → telefon', ik: 'pc', acik: false, tur: [['inceleme', 'goz', 'İnceleme'], ['dosya', 'wake', 'Dosya']] },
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
    $('#a-bil').innerHTML = Object.entries(YON).map(([y, t]) => {
      const b = BIL[y], n = t.tur.filter(([k]) => b.tur[k]).length;
      return `<div class="grup a-yon${b.acik ? '' : ' kapali'}" data-yon="${y}">
        <div class="satir"><span class="ikon">${ic(t.ik)}</span><div class="metin"><div class="m1">${t.ad}</div><div class="m2 mono">${b.acik ? `${n}/${t.tur.length}` : 'kapalı'}</div></div>${sw(b.acik, `data-y="${y}" aria-label="${t.ad}"`)}</div>
        ${t.tur.map(([k, i, a]) => `<div class="satir a-tur"${b.acik ? '' : ' hidden'}><span class="ikon">${simge(i)}</span><div class="metin"><div class="m1">${a}</div></div>${sw(b.tur[k], `data-y="${y}" data-t="${k}" aria-label="${t.ad} · ${a}"`)}</div>`).join('')}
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

  // ---- Modüller ----
  const acikMod = () => MODLAR.filter(m => { const r = $(`.rd[data-s="${m}"]`); return r && !r.hidden; });
  function modKur() {
    $('#a-mod').innerHTML = acikMod().map(m => `<button class="satir a-m" data-m="${m}"><span class="ikon">${Helm.sim(m)}</span><div class="metin"><div class="m1">${AD[m]}</div><div class="m2 mono" data-d></div></div><i class="dur"></i>${ic('sag')}</button>`).join('');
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
  function telefon(t) {
    const r = $('#a-cihaz'); r.dataset.d = t.d;
    $('#a-tel').textContent = t.d === 'yok' ? 'Telefonu bağla' : t.d === 'bekliyor' ? 'Onay bekliyor' : (t.t || 'iPhone').split('·')[0].trim();
    r.querySelector('.dur').dataset.d = t.d === 'bagli' ? 'var' : t.d === 'bekliyor' ? 'nabiz' : t.d === 'uzak' ? 'bekle' : '';
    r.querySelector('.ikon').innerHTML = ic(t.d === 'yok' ? 'arti' : 'phone');
  }
  document.addEventListener('helm-telefon', e => { if (Helm.gorunur('ayarlar')) telefon(e.detail); });

  async function kumanda() {
    clearTimeout(zam);
    if (!Helm.gorunur('ayarlar') || !Helm.api('kumanda') || !acikMod().includes('kumanda')) return;
    try {
      const d = await Helm.api('kumanda').durum(), n = (d.cihazlar || []).length;
      koy('kumanda', d.hazir || (d.hal === 'basliyor' ? 'bekle' : ''), [HAL[d.hal] || d.hal, d.hazir && d.ip, d.hazir && (n ? `${n} cihaz` : 'cihaz yok')].filter(Boolean).join(' · '));
      modCiz();
    } catch (e) { console.error(e); }
    if (Helm.gorunur('ayarlar')) zam = setTimeout(kumanda, 2000);
  }

  const DURUM = {  // modül → durum() yorumu [durum, metin]
    ekran: d => [d.asama === 'canli' || (d.asama === 'bekliyor' && 'bekle'), ASAMA[d.asama] || d.asama],
    kamera: d => { const a = d.eksik && d.asama !== 'acik' ? 'eksik' : d.asama === 'acik' ? (d.bagli ? 'canli' : 'bekliyor') : d.asama; return [a === 'canli' || (a === 'bekliyor' && 'bekle'), ASAMA[a] || a]; },
    ses: d => { const s = d.s || {}, cal = s.bt?.asama === 'bagli' || !!s.yayin?.link; return [cal || (d.surec && 'bekle'), d.eksik ? 'eksik' : cal ? 'çalıyor' : d.surec ? 'açık' : 'kapalı']; },
    wake: d => [d.acik && ((d.canli || []).length ? true : 'bekle'), !d.acik ? 'kapalı' : (d.canli || []).length ? `${d.canli.length} aktarım` : 'hazır'],
  };
  async function bir_kez() {
    try {
      const g = Helm.api('goz');
      if (typeof durumCiz === 'function') durumCiz(await g.durum());
      const c = g.canli ? await g.canli() : {}, d = typeof durum === 'object' ? durum : {};
      koy('goz', d.acik && !d.api, !d.acik ? 'kapalı' : d.api ? 'API hatası' : c.yeni ? `${c.yeni} yeni` : 'dinliyor');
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
      const b = a.bagimlilik || [];
      $('#a-bag').hidden = !b.length;
      $('#a-bagl').innerHTML = b.map(x => `<span class="gk${x.var ? '' : ' yok'}" title="${esc(x.kim)}"><span class="tk-y">${ic(x.var ? 'check' : 'x')}</span>${esc(x.ad)}<span class="mono">${esc(x.kim)}</span></span>`).join('');
    } catch (e) { console.error(e); }
  }

  function kisayol() {
    const l = [...$$('.rd[data-s]')].filter(b => !b.hidden).map(b => b.dataset.s);
    const s = l.map((a, i) => [Helm.sim(a), AD[a] || 'Ayarlar', a === 'ayarlar' ? ['Ctrl', ','] : ['Ctrl', String(i + 1)]]);
    if (l.includes('goz')) s.splice(l.indexOf('goz') + 1, 0, [ic('link'), 'Link', ['Ctrl', 'V']], [ic('eye2'), 'Ara', ['Ctrl', 'F']]);
    $('#a-kisa').style.gridTemplateRows = `repeat(${Math.ceil(s.length / 2)},auto)`;  // iki sütun, yukarıdan aşağı okunur
    $('#a-kisa').innerHTML = s.map(([i, a, t]) => `<div class="ks">${i}${a}<span class="tus">${t.map(x => `<kbd>${x}</kbd>`).join('')}</span></div>`).join('');
  }

  Helm.sayfa('ayarlar', {
    baslat() { Helm.seg($('#temasec')); Helm.temaYenile(); bilCiz(); },
    gorunur(acik) {
      if (!acik) { clearTimeout(zam); return; }
      modKur(); kisayol(); telefon(Helm.tel); bilAl();
      bir_kez().then(kumanda);
    },
  });
})();
