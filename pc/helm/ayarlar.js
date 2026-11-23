/* Ayarlar sayfası: dümen kartı (modüller dümenin kollarında; tıklayınca o sayfa, durum gerçek) · Görünüm · Göz · PC · Gereksinimler · Kısayollar.
   Satırlar arayuz.html'de. Göz yoklaması yok: sayfa görünür olunca goz.durum/canli, helm.ayarlar, ekran/kamera durum bir kez;
   görünürken yalnız Kumanda durumu 2 sn'de bir (yerel HTTP). Telefon durumu kabuktaki 'helm-telefon' olayından (köprü çağrısı yok). */
(() => {
  const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const ic = i => `<svg class="ic"><use href="#${i}"/></svg>`;
  const AZ = matchMedia('(prefers-reduced-motion: reduce)');
  let zam = 0, aci = 0, ilk = true;
  const HAL = { canli: 'dinliyor', basliyor: 'başlıyor', kapali: 'kapalı', eksik: 'bulunamadı', hata: 'başlamadı' };
  const ASAMA = { canli: 'canlı', bekliyor: 'bekliyor', basliyor: 'başlıyor', kapali: 'kapalı', eksik: 'eksik', hata: 'hata', zaten: 'açık', acik: 'açık' };
  const AD = { goz: 'Göz', kumanda: 'PC', ekran: 'Ekran', kamera: 'Kamera', wake: 'Wake', telefon: 'iPhone' };
  // kol açıları (tepe 0°, saat yönü): sol sütun üstten alta, sağ sütun üstten alta; tepe ve dip kolu boş (tepe = işaret)
  const ACI = { goz: 315, kumanda: 270, ekran: 225, kamera: 45, wake: 90, telefon: 135 };
  const MOD = {};  // ad → {on, t}

  const kip = svg => { if (!svg || AZ.matches) return; svg.classList.remove('kip'); void svg.getBoundingClientRect(); svg.classList.add('kip'); setTimeout(() => svg.classList.remove('kip'), 420); };
  const moduller = () => [...$$('.rd[data-s]')].filter(b => !b.hidden && b.dataset.s !== 'ayarlar').map(b => b.dataset.s).concat('telefon');

  function teker() {
    const R = a => [Math.sin(a * Math.PI / 180), -Math.cos(a * Math.PI / 180)], ac = Object.fromEntries(moduller().map(m => [ACI[m], m]));
    let h = '';
    for (let a = 0; a < 360; a += 45) {
      const [x, y] = R(a), m = ac[a];
      h += `<path class="kol" d="M${x * 24} ${y * 24}L${x * 74} ${y * 74}"/><path class="tut${m ? ' mod' : ''}${m && MOD[m]?.on ? ' on' : ''}"${m ? ` data-m="${m}"` : ''} d="M${x * 80} ${y * 80}L${x * 93} ${y * 93}"/>`;
    }
    $('#dk-don').innerHTML = h + '<circle class="jant" r="62"/><circle class="gbk" r="22"/><circle class="orta" r="8"/>';
  }
  function cevir(a, ms = 1100) {
    aci = a; const d = $('#dk-don');
    d.style.transition = AZ.matches ? 'none' : `transform ${ms}ms cubic-bezier(.25,1.45,.4,1)`;
    d.style.transform = `rotate(${a}deg)`;
  }
  // etiket konumu (dümen merkezine göre px): kolun ucundan kısa radyal çizgi, sonra yatay olarak etikete
  const CY = 99, OL = .85, sn = a => Math.sin(a * Math.PI / 180), cs = a => Math.cos(a * Math.PI / 180);
  function yer(m) {
    const a = ACI[m], orta = a === 90 || a === 270, X = orta ? 170 : 150, y = CY - cs(a) * 100 * OL, sag = a < 180;
    const p0 = [sn(a) * 82 * OL, CY - cs(a) * 82 * OL], p1 = [sn(a) * 100 * OL, y], p2 = [(sag ? 1 : -1) * (X - 6), y];
    return { X, y, sag, d: `M${p0[0].toFixed(1)} ${p0[1].toFixed(1)}L${p1[0].toFixed(1)} ${p1[1].toFixed(1)}L${p2[0]} ${p2[1].toFixed(1)}`, uc: p2 };
  }
  function etiket(m) {
    const s = m === 'telefon' ? ic('phone') : Helm.sim(m, 'on'), y = yer(m);
    return `<button class="ad-m ${y.sag ? 'sag' : 'sol'}" data-m="${m}" style="--x:${y.X}px;--y:${y.y.toFixed(1)}px"><span class="ad-ik">${s}</span><div><b>${AD[m]}</b><span class="mono" data-d></span></div></button>`;
  }
  function kur() {
    const l = moduller();
    $$('#ad-sahne .ad-m').forEach(b => b.remove());
    $('#ad-sahne').insertAdjacentHTML('beforeend', l.map(etiket).join(''));
    $('#ad-iz').innerHTML = l.map(m => { const y = yer(m); return `<path data-m="${m}" d="${y.d}"/><circle data-m="${m}" cx="${y.uc[0]}" cy="${y.uc[1].toFixed(1)}" r="2"/>`; }).join('');
    const vurgu = (m, on) => $$(`#ad-iz [data-m="${m}"],#dk-don .tut[data-m="${m}"]`).forEach(x => x.classList.toggle('hov', on));
    $$('.ad-m').forEach(b => {
      b.onpointerenter = b.onfocus = () => { kip(b.querySelector('svg.s')); vurgu(b.dataset.m, true); };
      b.onpointerleave = b.onblur = () => vurgu(b.dataset.m, false);
      b.onclick = () => {
        if (b.dataset.m !== 'telefon') return Helm.git(b.dataset.m);
        const r = $('#a-tel')?.closest('.satir'); r?.scrollIntoView({ block: 'center', behavior: AZ.matches ? 'auto' : 'smooth' });
        r?.animate([{ background: 'var(--yuzey3)' }, { background: 'transparent' }], { duration: 1200 });
      };
    });
    $('#dk-teker').onclick = () => { cevir(aci + 360, 1400); $$('.ad-m svg.s').forEach((s, i) => setTimeout(() => kip(s), 200 + i * 90)); };
    $('#dk-teker').onkeydown = e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); $('#dk-teker').click(); } };
    teker(); ciz();
  }
  function koy(m, on, t) { MOD[m] = { on: !!on, t: t || '' }; }
  function ciz() {
    const l = moduller();
    for (const m of l) {
      const b = $(`.ad-m[data-m="${m}"]`); if (!b) continue;
      const d = MOD[m] || { on: false, t: '' };
      b.classList.toggle('on', d.on); b.querySelector('[data-d]').textContent = d.t;
      b.querySelector('svg.s')?.classList.toggle('on', d.on);
      $$(`#dk-don .tut[data-m="${m}"],#ad-iz [data-m="${m}"]`).forEach(x => x.classList.toggle('on', d.on));
    }
    $('#dk-n').textContent = l.filter(m => MOD[m]?.on).length; $('#dk-t').textContent = l.length;
  }
  function telefon(t) { koy('telefon', t.d === 'bagli', t.d === 'yok' ? 'yok' : t.t.replace(/^iPhone\s*·\s*/, '')); ciz(); }
  document.addEventListener('helm-telefon', e => { if (Helm.gorunur('ayarlar')) telefon(e.detail); });

  async function kumanda() {
    clearTimeout(zam);
    if (!Helm.gorunur('ayarlar') || !Helm.api('kumanda')) return;
    try {
      const d = await Helm.api('kumanda').durum();
      const n = (d.cihazlar || []).length;
      $('#a-km2').textContent = [HAL[d.hal] || d.hal, d.hazir && d.ip, d.hazir && (n ? `${n} cihaz` : 'cihaz yok')].filter(Boolean).join(' · ');
      $('#a-kmd').dataset.d = d.hazir ? 'var' : d.hal === 'basliyor' ? 'bekle' : 'yok';
      koy('kumanda', d.hazir, [HAL[d.hal] || d.hal, d.hazir && n ? `${n} cihaz` : ''].filter(Boolean).join(' · ')); ciz();
    } catch (e) { console.error(e); }
    if (Helm.gorunur('ayarlar')) zam = setTimeout(kumanda, 2000);
  }

  async function bir_kez() {
    $('#a-km').hidden = !Helm.api('kumanda');
    try {
      const g = Helm.api('goz');
      if (typeof durumCiz === 'function') durumCiz(await g.durum());
      const c = g.canli ? await g.canli() : {}, d = typeof durum === 'object' ? durum : {};
      koy('goz', d.acik && !d.api, !d.acik ? 'kapalı' : d.api ? 'API hatası' : c.yeni ? `${c.yeni} yeni` : 'dinliyor');
    } catch (e) { console.error(e); }
    for (const [m, f] of [['ekran', d => d.asama], ['kamera', d => d.eksik && d.asama !== 'acik' ? 'eksik' : d.asama === 'acik' ? (d.bagli ? 'canli' : 'bekliyor') : d.asama]]) {
      if (!moduller().includes(m)) continue;
      try { const a = Helm.api(m) ? f(await Helm.api(m).durum()) : ''; koy(m, a === 'canli', ASAMA[a] || a || ''); } catch (e) { console.error(e); }
    }
    telefon(Helm.tel);
    ciz();
    if (typeof kisiCiz === 'function') kisiCiz().catch(console.error);
    try {
      const a = await Helm.api('helm').ayarlar();
      $('#a-surum').textContent = a.surum ? 'Moorline ' + a.surum : '';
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

  document.addEventListener('click', e => { const b = e.target.closest('.sayfa[data-sayfa=ayarlar] [data-git]'); if (b) Helm.git(b.dataset.git); });

  Helm.sayfa('ayarlar', {
    baslat() { Helm.seg($('#temasec')); Helm.temaYenile(); },
    gorunur(acik) {
      if (!acik) { clearTimeout(zam); return; }
      kur(); kisayol();
      // giriş: dümen geri sarılıp yaylanarak yerine gelir (sürekli dönme yok)
      if (!AZ.matches) { const d = $('#dk-don'); d.style.transition = 'none'; d.style.transform = `rotate(${aci - 200}deg)`; void d.getBoundingClientRect(); }
      requestAnimationFrame(() => cevir(aci, ilk ? 1500 : 1100)); ilk = false;
      bir_kez().then(kumanda);
    },
  });
})();
