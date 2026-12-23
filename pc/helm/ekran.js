/* Ekran sayfası (B3, Flux headless ikinci ekran). Arka uç: masaustu/src/sayfalar.rs → Helm.api('ekran').<metot>(). Kabuk sözleşmesi: helm/kabuk.js başı.
   Solda önizleme: gerçek kare yok; stilize telefon durum göstergesidir, üstündeki ms/fps/Mbps Flux'un gerçek ölçüleri.
   Sağda Kalite (çözünürlük + bit hızı) ve Yerleşim (1 = PC, 2 = iPhone; telefon sürüklenir/tıklanır = konum, Döndür/R = yön).
   Görünmezken hiçbir çağrı yok; görünürken Flux açıksa saniyede 1 yoklama. */
(() => {
  const AD = 'ekran', MBSN = window.dil === 'en' ? 'Mb/s' : 'Mb/sn';
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const MON = { x: 100, y: 76, w: 200, h: 112 }, BOSLUK = 14, TW = 58, TH = 27;  // SVG birimleri (monitör 16:9, telefon boyu ≈ monitörün yarısı)
  const ASAMA = { kapali: t('ekran.kapali'), basliyor: t('ekran.basliyor'), bekliyor: t('ekran.bekleniyor'), canli: t('ekran.canli'), hata: t('ekran.hata'), eksik: t('ekran.eksik'), zaten: t('ekran.zaten') };
  // Flux durum kodları (Link.Status) → metin; bilinmeyen kodun ham metni ekrana çıkmaz
  const KOD = { bekliyor: t('ekran.bekleniyor'), baglaniyor: t('ekran.baglaniyor'), ayrildi: t('ekran.ayrildi'), koptu: t('ekran.koptu'), iphone_yok: t('ekran.iphone_tak'),
    uygulama_kapali: t('ekran.uygulama_kapali'), telefon_araniyor: t('ekran.telefon_araniyor'), telefon_yanitsiz: t('ekran.telefon_yanitsiz'),
    indiriliyor: t('ekran.indiriliyor'), indirilemedi: t('ekran.indirilemedi'), hata_usbmuxd: t('ekran.h_apple'), hata_sanal_ekran: t('ekran.h_sanal_ekran'),
    hata_nvidia: t('ekran.h_nvidia'), hata_surucu: t('ekran.h_surucu'), hata_yakalama: t('ekran.h_yakalama'), hata_baglanti: t('ekran.h_baglanti') };
  const kod = m => KOD[m] || /^(kod|code) -?\d+|^(başlamadı|failed to start): .+/.exec(m || '')?.[0] || '';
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
  // maket "Yerleşim": çizgi monitör (1) + mavi telefon (2); telefon sürüklenir/tıklanır = konum, çift tık/R = yön
  const CIZIM = `<svg class="yerc" viewBox="0 30 400 180" aria-label="${t('ekran.yerlesim')}">
    <g class="bolge">${BOLGE.map((b, p) => `<rect data-p="${p}" x="${b[0]}" y="${b[1]}" width="${b[2]}" height="${b[3]}"/>`).join('')}</g>
    <g class="ekpc"><rect class="cerc" x="${MON.x}" y="${MON.y}" width="${MON.w}" height="${MON.h}" rx="8"/>
      <path class="ayak" d="M${mx - 10} ${alt}l-5 14h30l-5-14M${mx - 30} ${alt + 14}h60"/>
      <text x="${mx}" y="${MON.y + MON.h / 2}">1</text></g>
    <g class="hayal">${[0, 1, 2].map(p => `<rect data-p="${p}" rx="6"/>`).join('')}</g>
    <g class="tel" tabindex="0" role="button" aria-label="${t('ekran.iphone_konum')}">
      <rect class="kasa" x="${-TW / 2}" y="${-TH / 2}" width="${TW}" height="${TH}" rx="6"/><text>2</text></g>
  </svg>`;
  const EKRAN = SV('<rect x="2.5" y="5" width="13" height="10" rx="1.6"/><path d="M6.5 19h5M9 15v4"/><rect x="17.5" y="8" width="4" height="8" rx="1.2"/>');
  const COZ = SV('<rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="M7 9v3M7 9h3M17 15v-3M17 15h-3"/>');
  const HIZ = SV('<path d="M3 12h4l2.5-6 5 12 2.5-6h4"/>');
  const GUC = SV('<path d="M12 3.5v7.5"/><path d="M7.2 6.6a7 7 0 1 0 9.6 0"/>');
  const stat = (k, ad, b) => `<div class="stat" data-o="${k}"><span>${ad}</span><b><i></i><small>${b}</small></b></div>`;

  function kur(k) {
    kok = k; $ = s => kok.querySelector(s); $$ = s => [...kok.querySelectorAll(s)];
    kok.querySelector('.sarac').innerHTML = `<button class="hapd ayirb" data-e="ayir" hidden>${I.ayir}${t('ekran.ayir')}</button>
      <button class="btn acb-e" data-e="ac"><span class="bi"></span><span class="yz">${t('ekran.baslat')}</span></button>`;
    kok.querySelector('.govde').innerHTML = `<div class="ek" data-asama="kapali">
      <div class="uyari ek-uy" hidden><div><b class="dad"></b><span class="dmet"></span><ul class="eks"></ul></div></div>
      <div class="ek-g">
        <section class="kutu ek-yer" data-g>
          <div class="ust-bas">${EKRAN}${t('ekran.yerlesim')}</div>
          <div class="yer">${CIZIM}</div>
          <div class="ek-segs">
            <div class="seg kucuk segm ek-pos" data-a="pos">${KONUM.map((r, i) => `<button data-v="${i}">${r}</button>`).join('')}</div>
            <div class="seg kucuk segm ek-rot" data-a="rot"><button data-v="0">${t('ekran.yatay')}</button><button data-v="1">${t('ekran.dikey')}</button></div>
          </div>
        </section>
        <div class="sut">
          <section class="kutu ek-op" data-g><ul class="opts">
            <li>${COZ}<span>${t('ekran.cozunurluk')}</span><em class="kalite-d"></em><div class="seg kucuk segm" data-a="res">${RES.map((r, i) => `<button data-v="${i}">${r}</button>`).join('')}</div></li>
            <li class="hiz">${HIZ}<span>${t('ekran.bit_hizi')}</span><input type="range" min="10" max="150" step="5" aria-label="${t('ekran.bit_hizi')}"><em class="mbv"></em></li>
            <!-- Wi-Fi v1'de kapalı (Flux Link.WifiEnabled): tek seçenek USB, satır gizli -->
            <li hidden>${I.usb}<span>${t('ekran.baglanti')}</span><div class="seg kucuk segm" data-a="mode"><button data-v="usb">USB</button><button data-v="wifi">Wi-Fi</button></div></li>
            <li class="wifi">${I.wifi}<input class="alan ip" placeholder="${t('ekran.otomatik')}" spellcheck="false" aria-label="${t('ekran.telefon_ip')}"><input class="alan kod" inputmode="numeric" maxlength="6" placeholder="${t('ekran.kod')}" spellcheck="false" aria-label="${t('ekran.esleme_kodu')}"></li>
          </ul></section>
          <div class="stats ek-ol">${stat('ms', t('ekran.gecikme'), 'ms')}${stat('fps', t('ekran.kare'), 'fps')}${stat('mbps', t('ekran.bit_hizi'), MBSN)}</div>
        </div>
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
    $('.ek').dataset.rot = rot ? 1 : 0;
    if (!surukle) { const c = yuva(pos, rot); telKoy(c.x, c.y, rot); }
  }
  function hedef(p) { $$('.hayal rect').forEach(r => r.classList.toggle('hedef', p !== null && +r.dataset.p === p && p !== simdi().pos)); }

  function metinOf(x) {
    if (x.asama === 'canli') return x.telefon || 'iPhone';
    if (x.asama === 'zaten') return t('ekran.ayri_pencere');
    return kod(x.metin);
  }
  const kisa = n => String(Math.round(+n || 0));
  function ustYaz(x) {  // sayfa başlığı altı
    const l = (x.link || x.ayar?.mode) === 'wifi' ? 'Wi-Fi' : 'USB';
    if (x.asama === 'canli') return `<i class="nokta"></i>${x.cozunurluk ? esc(x.cozunurluk.replace('x', '×')) + ' · ' : ''}${l} · ${t('ekran.canli')}`;
    return `<i class="nokta ${x.asama === 'basliyor' ? '' : 'o'}"></i>` + ({ kapali: `${t('ekran.kapali')} · ${l}`, basliyor: t('ekran.u_basliyor', { l }), bekliyor: t('ekran.u_bekliyor', { l }), hata: t('ekran.u_hata', { l }), zaten: t('ekran.u_zaten'), eksik: t('ekran.u_eksik') }[x.asama] || l);
  }
  const an = (el, kf, o) => { if (!AZ.matches && el) el.animate(kf, o); };

  // canlı adacık: Flux süreci açıkken (başka sayfadayken) simge + aşama; açınca tek düğme Durdur. Süreç kapanınca kalkar.
  function adaYaz(x) {
    if (!x) return;
    if (!kosuyor(x)) return Helm.ada(AD, null);
    const as = ASAMA[x.asama] || x.asama, alt = x.asama === 'canli' && x.cozunurluk ? x.cozunurluk.replace('x', '×') + (x.fps ? ` · ${Math.round(x.fps)} fps` : '') : as;
    Helm.ada(AD, { sayfa: AD, ikon: 'ekran', deger: as, baslik: t('kabuk.ekran'), alt,
      dugme: { ad: t('ekran.durdur'), f: async () => { const r = await api()?.durdur(); if (r && typeof r === 'object') { if (kok) ciz(r); else { d = r; adaYaz(r); } } } } });
  }
  function ciz(yeni) {
    d = yeni;
    adaYaz(yeni);
    const a = { ...d.ayar, ...bekle }, ek = $('.ek'), as = d.asama, canli = as === 'canli', acik = kosuyor(d);
    ek.dataset.asama = as; ek.dataset.mode = a.mode; ek.dataset.surec = acik ? 1 : 0;
    // turuncu blok yalnız dikkat isteyen durumda (iniyor / bekliyor / hata / zaten / araç eksik)
    const uy = $('.ek-uy'), uyVar = ['bekliyor', 'hata', 'zaten', 'eksik'].includes(as) || d.metin === 'indiriliyor';
    if (uy.hidden === uyVar) uy.hidden = !uyVar;
    $('.dad').textContent = ASAMA[as] || as;
    $('.dmet').textContent = uyVar ? metinOf(d) || '' : '';
    $('.eks').innerHTML = as === 'eksik' ? (d.eksik || []).map(e => `<li>${ic('x')}<span>${esc(e.endsWith('.exe') ? t('ekran.arac') : e)}</span>${e === '.NET 10' ? `<button class="btn kucuk" data-url="https://dotnet.microsoft.com/download/dotnet/10.0">${t('ekran.net_indir')}</button>` : ''}</li>`).join('') : '';
    // ölçüler: yalnız canlıyken gerçek değer
    for (const [k, v] of [['ms', d.ms], ['fps', d.fps], ['mbps', d.mbps]]) {
      const el = $(`.stat[data-o=${k}] i`), x = canli && v ? kisa(v) : '–';
      if (el.textContent !== x) el.textContent = x;
    }
    // düğmeler: başlıkta tek Başlat/Durdur (+ canlıyken Ayır)
    const b = $('[data-e=ac]');
    if (b.dataset.n !== String(acik)) {
      b.dataset.n = acik;
      b.querySelector('.bi').innerHTML = acik ? GUC : EKRAN;
      b.querySelector('.yz').textContent = acik ? t('ekran.durdur') : t('ekran.baslat');
      b.classList.toggle('ana', !acik);
    }
    b.disabled = as === 'eksik';
    b.classList.toggle('yukle', (mesgul && !acik) || as === 'basliyor');
    b.setAttribute('aria-busy', mesgul || as === 'basliyor' && d.metin !== 'indiriliyor' ? 'true' : 'false');  // ffmpeg inerken Durdur tıklanabilir kalır
    $('[data-e=ayir]').hidden = !canli;
    // ayarlar
    $$('.segm').forEach(s => { const v = String(a[s.dataset.a]); if (s.querySelector('button.on')?.dataset.v !== v) s._sec?.(v); });
    const r = $('.hiz input');
    if (document.activeElement !== r) { r.value = a.mbps; mbYaz(); }
    const kd = kaliteYaz(canli, d.cozunurluk, a.res); $('.kalite-d').textContent = canli ? '' : kd;  // canlıyken başlık altında
    if (document.activeElement !== $('.kod')) $('.kod').value = a.code || '';
    if (document.activeElement !== $('.ip')) $('.ip').value = a.ip || '';
    const ust = kok.querySelector('.sbas small'); if (ust) ust.innerHTML = ustYaz(d);
    yerlesim(a);
    // geçiş: canlıya girince ölçüler bir kez yukarı süzülür
    if (gor && onceki && onceki !== as && canli) an($('.ek-ol'), [{ opacity: .4, transform: 'translateY(6px)' }, { opacity: 1, transform: 'none' }], { duration: 420, easing: 'cubic-bezier(.2,.9,.2,1)' });
    onceki = as;
  }
  function mbYaz() {
    const r = $('.hiz input');
    r.style.setProperty('--p', ((r.value - r.min) / (r.max - r.min) * 100).toFixed(1));
    $(".mbv").textContent = `${r.value} ${MBSN}`;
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

    try {
      const r = await api().ayar(o);
      for (const k in o) if (bekle[k] === o[k]) delete bekle[k];
      if (r?.hata) { window.tost?.(r.hata, { tur: 'hata' }); }
      if (r) ciz(r);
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
    document.addEventListener('keydown', e => {
      if (!gor || (e.key !== 'r' && e.key !== 'R') || e.ctrlKey || e.altKey || e.metaKey || e.target.closest?.('input,textarea,[contenteditable]')) return;
      don();
    });

    $('[data-e=ac]').addEventListener('click', e => { if (e.detail < 2) eylem('ac'); });  // çift tıkın ikincisi yeni başlayanı durdurmasın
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

  // adacık için arka plan yoklaması: sayfa görünmezken 4 sn'de bir, yalnız ilk yanıt gelene dek ve Flux açıkken
  let arka = false;
  setInterval(async () => {
    if (gor || arka || document.hidden || !api() || (d && !kosuyor(d))) return;
    arka = true;
    try { const x = await api().durum(); if (x && !gor) { d = x; adaYaz(x); } } catch (e) { console.error(e); } finally { arka = false; }
  }, 4000);

  Helm.sayfa(AD, {
    baslat: kur,
    gorunur(acik) {
      gor = acik;
      if (acik) yokla();
      else { clearTimeout(zam); zam = null; }
    },
  });
})();
