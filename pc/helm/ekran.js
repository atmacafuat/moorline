/* Ekran sayfası (B3, Flux headless ikinci ekran). Arka uç: masaustu/src/sayfalar.rs → Helm.api('ekran').<metot>(). Kabuk sözleşmesi: helm/kabuk.js başı.
   Solda önizleme: gerçek kare yok; stilize telefon durum göstergesidir, üstündeki ms/fps/Mbps Flux'un gerçek ölçüleri.
   Sağda Kalite (çözünürlük + bit hızı) ve Yerleşim (1 = PC, 2 = iPhone; telefon sürüklenir/tıklanır = konum, Döndür/R = yön).
   Görünmezken hiçbir çağrı yok; görünürken Flux açıksa saniyede 1 yoklama. */
(() => {
  const AD = 'ekran';
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const MON = { x: 100, y: 76, w: 200, h: 112 }, BOSLUK = 14, TW = 58, TH = 27;  // SVG birimleri (monitör 16:9, telefon boyu ≈ monitörün yarısı)
  const ASAMA = { kapali: t('ekran.kapali'), basliyor: t('ekran.basliyor'), bekliyor: t('ekran.bekleniyor'), canli: t('ekran.canli'), hata: t('ekran.hata'), eksik: t('ekran.eksik'), zaten: t('ekran.zaten') };
  const KOSAN = new Set(['basliyor', 'bekliyor', 'canli', 'hata']);
  const kosuyor = x => !!x && (x.surec ?? KOSAN.has(x.asama));  // Flux süreci açık: Durdur + yoklama (ölü süreç hatası → Aç)
  const RES = ['Retina', t('ekran.dengeli'), t('ekran.buyuk')], KONUM = [t('ekran.sol'), t('ekran.ust'), t('ekran.sag')];
  // Kalite satırı: canlıyken gerçek çözünürlük; değilken son canlı görüntüden (Flux ölçeği 1 · 2/3 · 1/2) hesaplanır, hiç yoksa ölçek
  const OLCEK = [1, 2 / 3, .5], OLCEK_AD = ['1×', '⅔×', '½×'];
  function kaliteYaz(canli, cz, res) {
    res = +res || 0;
    const m = /^(\d+)x(\d+)$/.exec(cz || '');
    if (canli && m) {
      try { localStorage.setItem('helm-ekran-son', JSON.stringify([+m[1], +m[2], res])); } catch {}
      return cz.replace('x', '×');
    }
    let s = null;
    try { s = JSON.parse(localStorage.getItem('helm-ekran-son')); } catch {}
    if (!Array.isArray(s) || s.length !== 3) return OLCEK_AD[res] || '';
    const k = OLCEK[res] / (OLCEK[s[2]] || 1), cift = v => Math.round(v * k / 2) * 2;
    return `${cift(s[0])}×${cift(s[1])}`;
  }
  const AZ = matchMedia('(prefers-reduced-motion: reduce)');
  const ic = id => `<svg class="ic"><use href="#${id}"/></svg>`;
  const SV = d => `<svg class="ic" viewBox="0 0 24 24">${d}</svg>`;
  const I = {
    usb: SV('<path d="M9 3.5h6v5H9zM7.5 8.5h9v4a4.5 4.5 0 0 1-9 0zM12 17v4"/>'),
    wifi: SV('<path d="M4 9.5a11.5 11.5 0 0 1 16 0M7 12.8a7.2 7.2 0 0 1 10 0M10 16a2.9 2.9 0 0 1 4 0"/><circle cx="12" cy="19" r=".6"/>'),
    ayir: SV('<path d="M12 5.5l6.5 7.5h-13z"/><path d="M5.5 18h13"/>'),
  };
  let kok, $, $$, gor = false, zam = null, d = null, bekle = {}, surukle = null, mesgul = false, onceki = null;
  const api = () => Helm.api(AD);

  // ---------- geometri ----------
  const boyut = rot => rot ? [TH, TW] : [TW, TH];  // rot 1 = dikey
  function yuva(pos, rot) {
    const [w, h] = boyut(rot), cy = MON.y + MON.h / 2;
    if (pos === 0) return { x: MON.x - BOSLUK - w / 2, y: cy };
    if (pos === 2) return { x: MON.x + MON.w + BOSLUK + w / 2, y: cy };
    return { x: MON.x + MON.w / 2, y: MON.y - BOSLUK - h / 2 };
  }
  const BOLGE = [[-600, -600, 596 + MON.x, 1600], [MON.x, -600, MON.w, 596 + MON.y], [MON.x + MON.w + 4, -600, 1000, 1600]];

  const mx = MON.x + MON.w / 2, alt = MON.y + MON.h;
  const CIZIM = `<svg class="yerc" viewBox="0 0 400 240" aria-label="${t('ekran.yerlesim')}">
    <defs><radialGradient id="ek-mon" cx=".75" cy=".1" r="1.1"><stop offset="0" stop-color="#2c3138"/><stop offset=".7" stop-color="#121418"/></radialGradient>
      <linearGradient id="ek-masa" x1="0" y1="0" x2="0" y2="1"><stop offset="0" class="ms1"/><stop offset=".12" class="ms2"/></linearGradient></defs>
    <rect class="masa" x="-1000" y="${alt + 17}" width="3000" height="400" fill="url(#ek-masa)"/><path class="masa-k" d="M-1000 ${alt + 17.5}H2000"/>
    <g class="bolge">${BOLGE.map((b, p) => `<rect data-p="${p}" x="${b[0]}" y="${b[1]}" width="${b[2]}" height="${b[3]}"/>`).join('')}</g>
    <g class="ekpc"><rect class="ayak" x="${mx - 8}" y="${alt}" width="16" height="13"/><rect class="ayak" x="${mx - 32}" y="${alt + 12}" width="64" height="5" rx="2.5"/>
      <rect class="cerc" x="${MON.x}" y="${MON.y}" width="${MON.w}" height="${MON.h}" rx="9"/>
      <rect x="${MON.x + 4}" y="${MON.y + 4}" width="${MON.w - 8}" height="${MON.h - 8}" rx="5" fill="url(#ek-mon)"/>
      <rect class="pen" x="${MON.x + 18}" y="${MON.y + 15}" width="88" height="54" rx="3"/><rect class="pen" x="${MON.x + 84}" y="${MON.y + 34}" width="92" height="52" rx="3"/>
      <text x="${mx}" y="${MON.y + MON.h / 2}">1</text></g>
    <g class="hayal">${[0, 1, 2].map(p => `<rect data-p="${p}" rx="7"/>`).join('')}</g>
    <g class="tel" tabindex="0" role="button" aria-label="${t('ekran.iphone_konum')}">
      <rect class="kasa" x="${-TW / 2}" y="${-TH / 2}" width="${TW}" height="${TH}" rx="7"/><text>2</text></g>
  </svg>`;
  const ONIZ = `<svg class="ciz" viewBox="0 0 200 110" aria-hidden="true"><rect x="20" y="14" width="110" height="70" rx="8"/><path d="M60 98h30M75 84v14"/>
    <rect class="ct" x="146" y="30" width="34" height="62" rx="7"/><path class="cb" d="M134 50h6M134 60h6" stroke-dasharray="2 4"/></svg>`;

  function kur(k) {
    kok = k; $ = s => kok.querySelector(s); $$ = s => [...kok.querySelectorAll(s)];
    kok.querySelector('.govde').innerHTML = `<div class="ek" data-asama="kapali">
      <section class="kutu onz" data-g>
        <div class="ekr">
          <div class="tel-y"><div class="ekr-ic"><i class="ada-y"></i><div class="masa">
            <div class="pen" style="left:6%;top:9%;width:52%;height:62%"><div class="satirlar"><i style="width:60%"></i><i style="width:82%"></i><i style="width:44%"></i><i style="width:70%"></i><i class="k" style="width:30%"></i><i style="width:76%"></i></div></div>
            <div class="pen" style="left:47%;top:22%;width:46%;height:60%"></div>
            <div class="gc"><i></i><i></i><i></i><i></i><i></i></div></div></div></div>
          <div class="ekr-ust"><span class="canli-r"><i class="nokta"></i>${t('ekran.canli')}<span class="tad"></span>${ic('shield')}</span><span class="olc mono"></span></div>
          <div class="ekr-bos">${ONIZ}
            <div class="dk"><i class="nok">${ic('x')}</i><b class="dad">${t('ekran.kapali')}</b></div>
            <span class="dmet"></span><ul class="eks"></ul>
            <button class="acd" data-e="ac"><span class="yz">${t('ekran.ac')}</span><svg class="yh" viewBox="0 0 32 32"><circle cx="16" cy="16" r="14"/></svg></button>
          </div>
        </div>
        <div class="alt-s">
          <div class="seg kucuk segm" data-a="mode"><button data-v="usb">${I.usb}USB</button><button data-v="wifi">${I.wifi}Wi-Fi</button></div>
          <div class="wifi"><input class="ip mono" placeholder="${t('ekran.otomatik')}" spellcheck="false" aria-label="${t('ekran.telefon_ip')}"><input class="kod mono" inputmode="numeric" maxlength="6" placeholder="${t('ekran.kod')}" spellcheck="false" aria-label="${t('ekran.esleme_kodu')}"></div>
          <button class="hapd ayirb" data-e="ayir" hidden>${I.ayir}${t('ekran.ayir')}</button>
          <button class="hapd durb" data-e="dur" disabled>${ic('x')}${t('ekran.durdur')}</button>
        </div>
      </section>
      <div class="sut">
        <section class="kutu" data-g>
          <div class="kb">${t('ekran.kalite')}</div>
          <div class="seg segm tam" data-a="res">${RES.map((r, i) => `<button data-v="${i}">${r}</button>`).join('')}</div>
          <div class="kalite-d mono"></div>
          <div class="hiz"><input type="range" min="10" max="150" step="5" aria-label="${t('ekran.bit_hizi')}"><span class="mono mbv"></span></div>
        </section>
        <section class="kutu yerk" data-g>
          <div class="kb">${t('ekran.yerlesim')}</div>
          <div class="yer">${CIZIM}</div>
          <div class="yer-alt"><span class="mono yerd"></span><button class="hapd donb" aria-label="${t('ekran.dondur')}"><kbd>R</kbd>${t('ekran.dondur')}</button></div>
        </section>
      </div></div>`;
    $$('.segm').forEach(s => Helm.seg(s, v => {
      const k = s.dataset.a, x = k === 'mode' ? v : +v;
      if (simdi()[k] !== x) ayarla({ [k]: x });
    }));
    olaylar();
    ciz({ asama: 'kapali', ayar: { mode: 'usb', ip: '', code: '', res: 0, mbps: 60, rot: 0, pos: 2 }, eksik: [] });
  }

  // ---------- çizim ----------
  function telKoy(x, y, rot, anlik, egim = 0) {
    const t = $('.tel');
    t.classList.toggle('anlik', !!anlik);
    t.style.transform = `translate(${x}px,${y}px) rotate(${(rot ? 90 : 0) + egim}deg)`;
    t.querySelector('text').style.transform = rot ? 'rotate(-90deg)' : '';
  }
  function yerlesim(a) {
    const { pos, rot } = a, [w, h] = boyut(rot);
    $$('.hayal rect').forEach(r => {
      const c = yuva(+r.dataset.p, rot);
      r.setAttribute('x', c.x - w / 2); r.setAttribute('y', c.y - h / 2); r.setAttribute('width', w); r.setAttribute('height', h);
    });
    $('.yerd').textContent = `${KONUM[pos] ?? ''} · ${rot ? t('ekran.dikey') : t('ekran.yatay')}`;
    $('.ek').dataset.rot = rot ? 1 : 0;
    if (!surukle) { const c = yuva(pos, rot); telKoy(c.x, c.y, rot); }
  }
  function hedef(p) { $$('.hayal rect').forEach(r => r.classList.toggle('hedef', p !== null && +r.dataset.p === p && p !== simdi().pos)); }

  function metinOf(x) {
    if (x.asama === 'bekliyor') return x.metin === 'iPhone bekleniyor' ? t('ekran.iphone_tak') : x.metin === 'Wi-Fi: telefon aranıyor' ? t('ekran.telefon_araniyor') : x.metin;
    if (x.asama === 'canli') return x.telefon || 'iPhone';
    if (x.asama === 'zaten') return t('ekran.flux_ayri');
    if (x.asama === 'hata') return x.metin;
    return '';
  }
  const kisa = n => String(Math.round(+n || 0));
  function ustYaz(x) {  // sayfa başlığı altı
    const l = (x.link || x.ayar?.mode) === 'wifi' ? 'Wi-Fi' : 'USB';
    if (x.asama === 'canli') return `<i class="nokta"></i>${x.cozunurluk ? esc(x.cozunurluk.replace('x', '×')) + ' · ' : ''}${l}`;
    return { kapali: l, basliyor: t('ekran.u_basliyor', { l }), bekliyor: t('ekran.u_bekliyor', { l }), hata: t('ekran.u_hata', { l }), zaten: t('ekran.u_zaten'), eksik: t('ekran.u_eksik') }[x.asama] || l;
  }
  const an = (el, kf, o) => { if (!AZ.matches && el) el.animate(kf, o); };

  function ciz(yeni) {
    d = yeni;
    const a = { ...d.ayar, ...bekle }, ek = $('.ek'), as = d.asama, canli = as === 'canli', acik = kosuyor(d);
    ek.dataset.asama = as; ek.dataset.mode = a.mode; ek.dataset.surec = acik ? 1 : 0;
    $('.dad').textContent = ASAMA[as] || as;
    $('.dmet').textContent = metinOf(d);
    $('.dmet').title = d.metin || '';
    $('.eks').innerHTML = as === 'eksik' ? (d.eksik || []).map(e => `<li>${ic('x')}<span>${esc(e)}</span></li>`).join('') : '';
    // önizleme üstü: yalnız gerçek ölçüler
    $('.tad').textContent = canli && d.telefon ? ` · ${d.telefon}` : '';
    $('.canli-r .ic').style.display = canli && d.guvenli ? '' : 'none';
    $('.olc').textContent = canli ? [d.ms ? `${kisa(d.ms)} ms` : '', `${kisa(d.fps)} fps`, `${kisa(d.mbps)} Mbps`].filter(Boolean).join(' · ') : '';
    // düğmeler
    const b = $('[data-e=ac]');
    b.querySelector('.yz').textContent = acik ? t('ekran.kapat') : t('ekran.ac');
    b.disabled = as === 'eksik';
    b.classList.toggle('yukle', (mesgul && !acik) || as === 'basliyor');
    b.setAttribute('aria-busy', mesgul || as === 'basliyor' ? 'true' : 'false');
    $('[data-e=dur]').disabled = !acik || mesgul;
    $('[data-e=ayir]').hidden = !canli;
    // ayarlar
    $$('.segm').forEach(s => { const v = String(a[s.dataset.a]); if (s.querySelector('button.on')?.dataset.v !== v) s._sec?.(v); });
    const r = $('.hiz input');
    if (document.activeElement !== r) { r.value = a.mbps; mbYaz(); }
    $('.kalite-d').textContent = kaliteYaz(canli, d.cozunurluk, a.res);
    if (document.activeElement !== $('.kod')) $('.kod').value = a.code || '';
    if (document.activeElement !== $('.ip')) $('.ip').value = a.ip || '';
    const ust = kok.querySelector('.sbas small'); if (ust) ust.innerHTML = ustYaz(d);
    yerlesim(a);
    // geçiş hareketleri (tek atım)
    if (gor && onceki && onceki !== as) {
      if (canli) {
        an($('.ekr-ic'), [{ transform: 'scale(.3,.008)', filter: 'brightness(4)' }, { transform: 'scale(1,.008)', filter: 'brightness(3)', offset: .3 },
          { transform: 'none', filter: 'brightness(1.5)', offset: .65 }, { transform: 'none', filter: 'none' }], { duration: 760, easing: 'cubic-bezier(.2,.9,.2,1)' });
        an($('.ekr-ust'), [{ opacity: 0, transform: 'translateY(-8px)' }, { opacity: 1, transform: 'none' }], { duration: 420, delay: 500, easing: 'cubic-bezier(.2,.9,.2,1)', fill: 'backwards' });
      } else if (onceki === 'canli') {
        an($('.ekr-bos'), [{ opacity: 0, transform: 'scale(.96)' }, { opacity: 1, transform: 'none' }], { duration: 400, easing: 'cubic-bezier(.2,.9,.2,1)' });
      }
    }
    onceki = as;
  }
  function mbYaz() {
    const r = $('.hiz input');
    r.style.setProperty('--p', ((r.value - r.min) / (r.max - r.min) * 100).toFixed(1));
    $('.mbv').textContent = `${r.value} Mbps`;
  }

  // ---------- köprü ----------
  function sonraki() {
    clearTimeout(zam); zam = null;
    if (gor && kosuyor(d)) zam = setTimeout(yokla, d.asama === 'basliyor' ? 500 : 1000);
  }
  async function yokla() {
    zam = null;
    if (!gor || !api()) return;
    try { ciz(await api().durum()); } catch (e) { console.error(e); }
    sonraki();
  }
  async function eylem(ad) {
    if (!gor || !api() || mesgul) return;
    mesgul = true; ciz(d);
    try { const r = await (ad === 'ac' ? (kosuyor(d) ? api().durdur() : api().ac()) : api().ayir()); mesgul = false; if (r && typeof r === 'object') ciz(r); }
    catch (e) { console.error(e); }
    mesgul = false; ciz(d); sonraki();
  }
  async function ayarla(o) {
    if (!api()) return;
    Object.assign(bekle, o); ciz(d);
    const ilk = 'res' in o;
    try {
      const r = await api().ayar(o);
      for (const k in o) if (bekle[k] === o[k]) delete bekle[k];
      if (r?.hata) { window.tost?.(r.hata, { tur: 'hata' }); }
      if (r) ciz(r);
      if (ilk && d.asama === 'canli') an($('.ekr-ic'), [{ filter: 'blur(6px) brightness(.8)' }, { filter: 'none' }], { duration: 500, easing: 'cubic-bezier(.16,1,.3,1)' });
    } catch (e) { console.error(e); bekle = {}; }
    sonraki();
  }

  // ---------- etkileşim ----------
  function svgNokta(e) {
    const s = $('.yerc'), p = s.createSVGPoint(); p.x = e.clientX; p.y = e.clientY;
    return p.matrixTransform(s.getScreenCTM().inverse());
  }
  const yakin = (x, y) => y < MON.y && x > MON.x - 10 && x < MON.x + MON.w + 10 ? 1 : x < MON.x + MON.w / 2 ? 0 : 2;  // taslak: üst bant, yoksa yarım
  const simdi = () => ({ ...d.ayar, ...bekle });
  const don = () => ayarla({ rot: simdi().rot ? 0 : 1 });
  function olaylar() {
    const t = $('.tel');
    t.addEventListener('pointerdown', e => {
      const a = simdi(), c = yuva(a.pos, a.rot), p = svgNokta(e);
      surukle = { dx: p.x - c.x, dy: p.y - c.y, cx: c.x, x0: e.clientX, y0: e.clientY, oynadi: false };
      try { t.setPointerCapture(e.pointerId); } catch { }
    });
    t.addEventListener('pointermove', e => {
      if (!surukle) return;
      if (Math.hypot(e.clientX - surukle.x0, e.clientY - surukle.y0) > 4) surukle.oynadi = true;
      if (!surukle.oynadi) return;
      const p = svgNokta(e), a = simdi(), x = p.x - surukle.dx, y = p.y - surukle.dy;
      telKoy(x, y, a.rot, true, Math.max(-8, Math.min(8, (x - surukle.cx) / 6)));
      hedef(yakin(p.x, p.y));
      $('.ek').classList.add('suruk');
    });
    const birak = e => {
      if (!surukle) return;
      const s = surukle; surukle = null;
      $('.ek').classList.remove('suruk'); hedef(null);
      const a = simdi();
      if (s.oynadi) {
        const p = svgNokta(e), yak = yakin(p.x, p.y);
        if (yak !== a.pos) { ayarla({ pos: yak }); return oturt(); }
      }
      yerlesim(a);
    };
    const oturt = () => an(t.querySelector('.kasa'), [{ transform: 'scale(1)' }, { transform: 'scale(1.12)', offset: .35 }, { transform: 'scale(.96)', offset: .7 }, { transform: 'scale(1)' }],
      { duration: 520, delay: 260, easing: 'ease-out' });
    t.addEventListener('pointerup', birak);
    t.addEventListener('pointercancel', birak);
    t.addEventListener('keydown', e => {
      const p = { ArrowLeft: 0, ArrowUp: 1, ArrowRight: 2 }[e.key];
      if (p !== undefined) { e.preventDefault(); if (p !== simdi().pos) ayarla({ pos: p }); }
    });
    t.addEventListener('dblclick', don);
    $$('.hayal rect, .bolge rect').forEach(r => {
      r.addEventListener('click', () => { if (+r.dataset.p !== simdi().pos) { ayarla({ pos: +r.dataset.p }); oturt(); } });
      r.addEventListener('pointerenter', () => { if (!surukle) hedef(+r.dataset.p); });
      r.addEventListener('pointerleave', () => { if (!surukle) hedef(null); });
    });
    $('.donb').addEventListener('click', don);
    document.addEventListener('keydown', e => {
      if (!gor || (e.key !== 'r' && e.key !== 'R') || e.ctrlKey || e.altKey || e.metaKey || e.target.closest?.('input,textarea,[contenteditable]')) return;
      don();
    });

    $('[data-e=ac]').addEventListener('click', () => eylem('ac'));
    $('[data-e=dur]').addEventListener('click', () => { if (kosuyor(d)) eylem('ac'); });
    $('[data-e=ayir]').addEventListener('click', () => eylem('ayir'));
    const r = $('.hiz input');
    r.addEventListener('input', mbYaz);
    r.addEventListener('change', () => { ayarla({ mbps: +r.value }); r.blur(); });
    const kod = $('.kod');
    kod.addEventListener('input', () => {
      kod.value = kod.value.replace(/\D/g, '').slice(0, 6);
      if (kod.value.length === 6 && kod.value !== simdi().code) { ayarla({ code: kod.value }); kod.blur(); }
    });
    const ip = $('.ip');
    ip.addEventListener('change', () => {
      const v = ip.value.trim();
      const ok = v === '' || /^(25[0-5]|2[0-4]\d|1?\d?\d)(\.(25[0-5]|2[0-4]\d|1?\d?\d)){3}$/.test(v);
      ip.classList.toggle('yanlis', !ok);
      if (ok && v !== (simdi().ip || '')) ayarla({ ip: v });
    });
    [ip, kod].forEach(x => x.addEventListener('keydown', e => { if (e.key === 'Enter') x.blur(); }));
  }

  Helm.sayfa(AD, {
    baslat: kur,
    gorunur(acik) {
      gor = acik;
      if (acik) yokla();
      else { clearTimeout(zam); zam = null; }
    },
  });
})();
