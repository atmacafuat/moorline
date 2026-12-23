/* Kamera sayfası (B4, Odak). Arka uç: masaustu/src/sayfalar.rs → Helm.api('kamera').<metot>(). Kabuk sözleşmesi: helm/kabuk.js başı.
   Görünürken saniyede 2 durum() yoklaması; görünmezken hiç çağrı yok, önizleme img'si bırakılır ve Odak'ta kapatılır.
   Denetimler telefonun caps'inden kurulur: caps'te olmayan denetim hiç çizilmez.
   Düzen (pc-taslak): solda diyaframlı vizör kartı + alt şerit (sanal kamera, Kes), sağda Mercek · Renk · Ön ayar · ince ayar kartları. */
(() => {
  const SVG = `<svg width="0" height="0" style="position:absolute" aria-hidden="true">
    <symbol id="k-ok" viewBox="0 0 24 24"><path d="M9 6l6 6-6 6"/></symbol>
    <symbol id="k-usb" viewBox="0 0 24 24"><path d="M12 3v14M12 3l-2.5 3h5zM12 13l-4-2.5V8M12 15l4-2.5V9.5"/><rect x="15" y="7.5" width="2" height="2" rx=".4"/><circle cx="8" cy="7.4" r="1"/><circle cx="12" cy="19" r="2"/></symbol>
    <symbol id="k-wifi" viewBox="0 0 24 24"><path d="M4 9.5a12 12 0 0 1 16 0M7 13a7.5 7.5 0 0 1 10 0M10 16.4a3 3 0 0 1 4 0"/><circle cx="12" cy="19" r=".6"/></symbol>
    <symbol id="k-fener" viewBox="0 0 24 24"><path d="M8 3h8v3l-2 4v10a1 1 0 0 1-1 1h-2a1 1 0 0 1-1-1V10L8 6z"/><path d="M8 6h8M12 13v2"/></symbol>
    <symbol id="k-ayna" viewBox="0 0 24 24"><path d="M12 3v18" stroke-dasharray="2 2.5"/><path d="M9 7L4 17h5zM15 7l5 10h-5z"/></symbol>
    <symbol id="k-arti" viewBox="0 0 24 24"><path d="M12 6v12M6 12h12"/></symbol>
    <symbol id="k-kaydet" viewBox="0 0 24 24"><path d="M7 4h10v16l-5-3.6L7 20z"/></symbol>
    <symbol id="k-tik" viewBox="0 0 24 24"><path d="M5 12.5l4.2 4.2L19 7"/></symbol>
    <symbol id="k-kam" viewBox="0 0 24 24"><rect x="3" y="6.5" width="13" height="11" rx="2.5"/><path d="M16 10.5l5-3v9l-5-3"/></symbol>
    <symbol id="k-guc" viewBox="0 0 24 24"><path d="M12 3.5v7.5"/><path d="M7.2 6.6a7 7 0 1 0 9.6 0"/></symbol>
    <symbol id="k-coz" viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="M7 9v3M7 9h3M17 15v-3M17 15h-3"/></symbol>
    <symbol id="k-kare" viewBox="0 0 24 24"><path d="M3 12h4l2.5-6 5 12 2.5-6h4"/></symbol>
    <symbol id="k-cevir" viewBox="0 0 24 24"><path d="M4 8h14l-3-3M20 16H6l3 3"/></symbol>
  </svg>`;
  const C = '<svg class="ciz" viewBox="0 0 176 140" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">';
  const CIZ = {  // çarpılı çerçeve (hata), üst üste iki kamera (zaten açık), soru işaretli kutu (araç eksik)
    hata: `${C}<rect x="44" y="30" width="88" height="62" rx="9" stroke-dasharray="5 5" opacity=".7"/><path d="M78 51l20 20M98 51L78 71"/></svg>`,
    zaten: `${C}<rect x="62" y="24" width="76" height="52" rx="8" stroke-dasharray="4 5" opacity=".55"/><rect x="40" y="40" width="80" height="56" rx="9" fill="var(--film)"/><circle cx="80" cy="68" r="10"/><circle cx="80" cy="68" r="3.5"/></svg>`,
    eksik: `${C}<path d="M58 44l30-14 30 14v38l-30 14-30-14z" opacity=".7"/><path d="M58 44l30 14 30-14M88 58v38" opacity=".45"/><path d="M82 70a6 6 0 1 1 8 5.6c-1.4.6-2 1.6-2 3v1" transform="translate(0 -6)"/><circle cx="88" cy="81" r=".8"/></svg>`,
  };

  const api = () => Helm.api('kamera');
  const acikMi = d => d.asama === 'acik' || d.asama === 'basliyor';  // ffmpeg inerken de Durdur
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const ik = i => `<svg class="ic"><use href="#${i}"/></svg>`;
  const yaz = (el, t) => { if (el.textContent !== t) el.textContent = t; };
  const AZ = matchMedia('(prefers-reduced-motion: reduce)');
  let K, D = {}, zaman = 0, sorguda = false, acik = false, gorulen = 0, capsAnah = '', setAnah = '', lutAnah = null, ilkCaps = true, canliT0 = 0;
  const ACIK = new Set(), DOKUNMA = new Map();  // açık bölümler; elle değişen denetim (yoklama üstüne yazmasın)

  // ---------- sayılar kayarak değişir ----------
  function yuvarla(el, t) {
    if (el.dataset.t === t) return;
    const eski = el.dataset.t || '';
    el.dataset.t = t;
    if (eski.length !== t.length || eski.replace(/\d/g, '0') !== t.replace(/\d/g, '0')) {
      el.innerHTML = [...t].map(c => /\d/.test(c) ? `<span class="r"><span>${'0123456789'.split('').map(x => `<i>${x}</i>`).join('')}</span></span>` : `<span>${esc(c)}</span>`).join('');
    }
    [...el.children].forEach((s, i) => { if (s.classList.contains('r')) s.firstChild.style.transform = `translateY(${-t[i] * 10}%)`; });
  }

  // ---------- iskelet ----------
  function baslat(kok) {
    K = kok;
    document.body.insertAdjacentHTML('beforeend', SVG);
    kok.querySelector('.sarac').innerHTML = '<button class="btn acb"></button>';
    kok.querySelector('.govde').innerHTML = `<div class="kam" data-a="kapali" data-mod="usb">
      <section class="sol">
        <div class="vizor">
          <div class="cerceve"><img class="kare" alt="" draggable="false"><span class="halka"></span></div>
          <span class="bdg b1"><i class="rec"></i><span class="hd"></span><span class="sure"></span></span>
          <span class="bdg b2"><span class="hs"><span class="hf"></span><em>fps</em></span><span class="hs"><span class="hm"></span><em>Mbps</em></span></span>
          <span class="bdg b3"><span class="ln"></span><span class="cz-c"></span></span>
          <div class="bekle"><div class="cz"></div><b></b><small></small><button class="btn kucuk net" data-url="https://dotnet.microsoft.com/download/dotnet/10.0" hidden>${t('ekran.net_indir')}</button></div>
        </div>
      </section>
      <aside class="panel">
        <div class="kutu mercek" data-g></div>
        <div class="kutu renk" data-g></div>
        <div class="kutu setler" data-g></div>
        <div class="kutu bolumler" data-g></div>
        <div class="kutu bag" data-g><ul class="opts">
          <li>${ik('k-kam')}<span>${t('kamera.sanal')}</span><i class="nokta vk"></i></li>
          <!-- Wi-Fi v1'de kapalı (Odak Engine.WifiEnabled): tek seçenek USB, satır gizli -->
          <li hidden>${ik('k-usb')}<span>${t('kamera.baglanti')}</span><div class="seg kucuk mod"><button data-v="usb" data-m="usb">USB</button><button data-v="wifi" data-m="wifi">Wi-Fi</button></div></li>
          <li class="wf">${ik('k-wifi')}<label class="kalan ip"><input class="alan" inputmode="decimal" spellcheck="false" placeholder="192.168.1.20" aria-label="IP"></label><label class="kalan kod"><input class="alan" inputmode="numeric" maxlength="6" spellcheck="false" placeholder="${t('kamera.kod')}" aria-label="${t('kamera.kod_a')}"></label></li>
        </ul></div>
      </aside>
    </div>`;
    const $ = s => kok.querySelector(s);
    const bas = async b => {
      if (b.disabled || b._bas) return;
      b._bas = true; b.setAttribute('aria-busy', 'true');
      try { ciz(await (acikMi(D) ? api().kapat() : api().ac())); } finally { b._bas = false; ciz(D); }
    };
    $('.acb').onclick = e => { if (e.detail < 2) bas(e.currentTarget); };  // çift tıkın ikincisi yeni başlayanı durdurmasın
    Helm.seg($('.mod'), v => gonder({ komut: 'baglanti', mode: v }));
    for (const [s, k] of [['.ip input', 'ip'], ['.kod input', 'code']]) {
      const i = $(s);
      i.onfocus = () => DOKUNMA.set('bag', 1e15);
      i.onblur = () => { DOKUNMA.set('bag', Date.now() + 800); if (i.value.trim() !== (D.ayar?.[k] || '')) gonder({ komut: 'baglanti', [k]: i.value.trim() }); };
      i.onkeydown = e => { if (e.key === 'Enter') i.blur(); };
    }
    const img = $('.kare'), viz = $('.vizor');
    img.onload = () => {
      if (img.naturalWidth && img.naturalHeight) $('.cerceve').style.setProperty('--ar', (img.naturalWidth / img.naturalHeight).toFixed(4));
      if (!viz.classList.contains('kareli') && !AZ.matches) { img.classList.remove('banyo'); void img.offsetWidth; img.classList.add('banyo'); }
      viz.classList.add('kareli');
    };
    img.onerror = () => { viz.classList.remove('kareli'); img.removeAttribute('src'); };  // akış koptu: sonraki yoklama yeniden bağlar
    viz.onclick = e => {  // tıkla: odak + pozlama noktası (caps destekliyorsa)
      if (!D.bagli || !D.caps?.focus_point || !viz.classList.contains('kareli')) return;
      const r = img.getBoundingClientRect(), x = (e.clientX - r.left) / r.width, y = (e.clientY - r.top) / r.height;
      if (x < 0 || x > 1 || y < 0 || y > 1) return;
      const h = $('.halka');
      h.style.left = `${x * 100}%`; h.style.top = `${y * 100}%`;
      h.classList.remove('vur'); void h.offsetWidth; h.classList.add('vur');
      set('focus_point', { x: +(D.ayar?.ayna ? 1 - x : x).toFixed(3), y: +y.toFixed(3) });
    };
    ciz({ asama: 'kapali' });
  }

  // ---------- köprü ----------
  async function sor() {
    if (sorguda || !acik) return;
    sorguda = true;
    try { ciz(await api().durum()); } catch (e) { console.error(e); } finally { sorguda = false; }
  }
  function gonder(d) { return api()?.komut(d); }
  const kis = {};  // sürüklerken ~50 ms'de bir gönder (son değer her zaman gider)
  function set(key, value, hemen) {
    if (D.state) D.state[key] = value;
    const k = kis[key] || (kis[key] = { t: 0, z: 0, v: null });
    k.v = value;
    const git = () => { k.t = Date.now(); k.z = 0; gonder({ komut: 'set', key, value: k.v }); };
    clearTimeout(k.z);
    if (hemen || Date.now() - k.t >= 50) git(); else k.z = setTimeout(git, 50 - (Date.now() - k.t));
  }
  function onizle() {
    // kısa kopmalarda (Odak boru hattını yeniden kurarken) akış tutulur; yalnız sayfa görünmezse ya da Odak kapanınca bırakılır
    const img = K.querySelector('.kare'), ist = acik && D.asama === 'acik' && D.onizleme && (D.bagli || img.hasAttribute('src'));
    if (ist && img.getAttribute('src') !== D.onizleme) { gonder({ komut: 'onizleme', acik: true }); img.src = D.onizleme; }
    if (!ist && img.hasAttribute('src')) {
      img.removeAttribute('src'); K.querySelector('.vizor').classList.remove('kareli');
      if (D.asama === 'acik') gonder({ komut: 'onizleme', acik: false });
    }
  }

  // ---------- çizim ----------
  const LENS = c => c.position === 'front' ? t('kamera.on') : /UltraWide/.test(c.device_type) ? '0.5×' : /Telephoto/.test(c.device_type) ? 'Tele' : '1×';
  const SIRA = c => c.position === 'front' ? 9 : /UltraWide/.test(c.device_type) ? 0 : /Telephoto/.test(c.device_type) ? 2 : 1;
  // canlı adacık: Odak açıkken (başka sayfadayken) simge + Canlı/Bekliyor; açınca tek düğme Durdur. Kapanınca kalkar.
  function adaYaz(d) {
    if (!d?.asama) return;
    if (d.asama !== 'acik') return Helm.ada('kamera', null);
    Helm.ada('kamera', { sayfa: 'kamera', ikon: 'kamera', deger: t(d.bagli ? 'kamera.canli' : 'kamera.bekliyor'), baslik: t('kabuk.kamera'),
      alt: d.ayar?.mode === 'wifi' ? `Wi-Fi · ${d.ayar?.ip || '—'}` : 'USB',
      dugme: { ad: t('kamera.durdur'), f: async () => { const r = await api()?.kapat(); if (r) { if (K) ciz(r); else { D = r; adaYaz(r); } } } } });
  }
  function ciz(d) {
    if (!d) return;
    D = d;
    adaYaz(d);
    const $ = s => K.querySelector(s), kam = $('.kam'), s = d.state || {};
    const a = d.eksik && d.asama !== 'acik' ? 'eksik' : d.asama === 'acik' ? (d.bagli ? 'canli' : 'bekliyor') : d.asama;
    kam.dataset.a = a; kam.dataset.sanal = d.sanal ? 1 : 0;
    const mod = d.ayar?.mode || 'usb', yer = mod === 'wifi' ? `Wi-Fi · ${d.ayar?.ip || '—'}` : 'USB';
    kam.dataset.mod = mod;
    if (s.w && s.h && !$('.vizor').classList.contains('kareli')) $('.cerceve').style.setProperty('--ar', (s.w / s.h).toFixed(4));
    const cz = $('.bekle .cz'), cizim = CIZ[a] || `<svg class="kz-ic" viewBox="0 0 24 24"><use href="#k-kam"/></svg>`;
    if (cz.dataset.c !== a) { cz.dataset.c = a; cz.innerHTML = cizim; }
    $('.ip').classList.toggle('istek', d.durum === 'ip_gir' && mod === 'wifi');
    $('.bekle .net').hidden = !(a === 'eksik' && d.net_yok);
    const [bas, alt] = {
      kapali: ['', ''],
      basliyor: [kod(d.durum) || t('kamera.basliyor'), ''],
      bekliyor: [kod(d.durum) || t('kamera.iphone_bekleniyor'), mod === 'wifi' ? d.ayar?.ip || '' : ''],  // USB zaten şeritte
      canli: [t('kamera.goruntu_geliyor'), yer],
      hata: [t('kamera.durdu'), kod(d.hata)],
      zaten: [t('kamera.zaten_acik'), ''],
      eksik: [d.net_yok ? t('ekran.net_gerek') : t('kamera.arac_yok'), ''],
    }[a];
    yaz($('.bekle b'), bas); yaz($('.bekle small'), alt);
    // başlık altı: kısa durum (+ mercek)
    const cam = (d.caps?.cameras || []).find(x => x.id === s.camera);
    // maket: "● USB · Canlı · 1920×1080 · 30 fps"; kapalıyken turuncu nokta
    const M = mod === 'wifi' ? 'Wi-Fi' : 'USB', ust = K.querySelector('.sbas small');
    const um = a === 'canli' ? `${M} · ${t('kamera.canli')}${s.w ? ` · ${s.w}×${s.h}` : ''}${s.fps ? ` · ${Math.round(s.fps)} fps` : ''}`
      : { kapali: t('kamera.kapali'), basliyor: t('kamera.basliyor'), bekliyor: t('kamera.u_bekliyor', { m: M }), hata: t('kamera.u_hata'), zaten: t('kamera.u_zaten'), eksik: t('kamera.u_eksik') }[a] || '';
    const ui = `${a === 'canli' || a === 'basliyor' ? '' : 'o'}|${um}`;
    if (ust.dataset.i !== ui) { ust.dataset.i = ui; ust.innerHTML = `<i class="nokta ${ui.split('|')[0]}"></i><span>${esc(um)}</span>`; }
    // vizör üstü: Canlı + süre (bu oturumda canlı geçen), çözünürlük · fps · Mbps
    if (a === 'canli') canliT0 ||= Date.now(); else if (a !== 'bekliyor') canliT0 = 0;
    yaz($('.hd'), a === 'canli' ? t('kamera.canli') : a === 'bekliyor' ? t('kamera.bekliyor') : '');
    const sn = canliT0 && a === 'canli' ? Math.floor((Date.now() - canliT0) / 1000) : -1;
    yaz($('.sure'), sn < 0 ? '' : `${String(Math.floor(sn / 60)).padStart(2, '0')}:${String(sn % 60).padStart(2, '0')}`);
    yaz($('.cz-c'), s.w ? `${s.w}×${s.h}` : '');
    if (a === 'canli') { yuvarla($('.hf'), String(Math.round(d.fps || 0))); yuvarla($('.hm'), (+d.mbps || 0).toFixed(1)); }
    yaz($('.ln'), cam ? LENS(cam) : '');
    // başlıkta tek düğme: kapalıyken Başlat (mavi), açıkken Durdur
    const b = $('.acb'), kapat = acikMi(d);
    const ne = kapat ? 'kapat' : a === 'hata' || a === 'zaten' ? 'yeniden' : 'ac';
    if (b.dataset.n !== ne) {
      b.dataset.n = ne;
      b.innerHTML = kapat ? `${ik('k-guc')}${t('kamera.durdur')}` : `${ik('k-kam')}${ne === 'yeniden' ? t('kamera.yeniden_ac') : t('kamera.baslat')}`;
      b.classList.toggle('ana', !kapat);
    }
    b.disabled = a === 'eksik';
    b.toggleAttribute('aria-busy', !!b._bas || a === 'basliyor' && d.durum !== 'indiriliyor');  // çift tık yeni açılanı durdurmasın
    // bağlantı
    const ms = $('.mod');
    if (ms.querySelector('.on')?.dataset.v !== mod) ms._sec(mod, false);
    if (!((DOKUNMA.get('bag') || 0) > Date.now())) { $('.ip input').value = d.ayar?.ip || ''; $('.kod input').value = d.ayar?.code || ''; }
    // iletiler (set hatası vb.) bir kez
    for (const [no, m_] of d.olay || []) if (no > gorulen) { gorulen = no; const k = m_.split(':')[0]; window.tost?.(TR[k] || t('kamera.e_genel'), { tur: 'hata', alt: AYRINTI.has(k) ? m_.slice(k.length + 2) : '' }); }
    if (!d.olay?.length) gorulen = Math.min(gorulen, d.no || 0);
    panel(d);
    onizle();
  }
  // Odak durum kodları (Engine.Status) → metin; bilinmeyen kodun ham metni ekrana çıkmaz
  const DURUM = { iphone_yok: t('kamera.iphone_bekleniyor'), kablo_cikti: t('kamera.kablo_cikti'), uygulama_kapali: t('kamera.uygulama_kapali'), uygulama_kapandi: t('kamera.uygulama_kapali'),
    koptu: t('ekran.koptu'), ip_gir: t('kamera.ip_yok'), indiriliyor: t('ekran.indiriliyor'), indirilemedi: t('ekran.indirilemedi'), hata: t('kamera.e_cozucu') };
  const kod = x => DURUM[x] || /^(kod|code) -?\d+|^(başlamadı|failed to start): .+/.exec(x || '')?.[0] || '';
  const AYRINTI = new Set(['sanal_kamera', 'cozucu', 'donanim', 'telefon']);  // iki noktadan sonrası Windows/ffmpeg/telefon iletisi: alt satırda
  const TR = { set_kaydet: t('kamera.e_set_kaydet'), set_yukle: t('kamera.e_set_yukle'), set_sil: t('kamera.e_set_sil'), goruntu: t('kamera.e_lut'), set: t('kamera.e_set'),
    sanal_kamera: t('kamera.e_sanal'), cozucu: t('kamera.e_cozucu'), donanim: t('kamera.e_donanim'), telefon: t('kamera.e_telefon') };

  // ---------- denetim parçaları ----------
  const sw = (ad, acikmi, etiket = '') => `<button class="anh${acikmi ? ' on' : ''}" role="switch" aria-checked="${!!acikmi}" data-sw="${ad}" aria-label="${esc(etiket || ad)}"></button>`;
  // kaydırıcı: oran (0..1000) <-> değer; log: üstel ölçek (ISO, enstantane)
  function kay(ad, etiket, lo, hi, v, bic, { log = false, adim = 0, var: vars } = {}) {
    const ora = x => log ? Math.log(x / lo) / Math.log(hi / lo) : (x - lo) / (hi - lo);
    const o = Math.round(Math.min(1, Math.max(0, ora(v))) * 1000), bas = vars !== undefined ? ora(vars) * 100 : 0;
    return `<div class="ks${bas > 0 ? ' iki' : ''}" data-k="${ad}" data-lo="${esc(lo)}" data-hi="${esc(hi)}" data-log="${log ? 1 : ''}" data-adim="${adim}"${vars !== undefined ? ` data-var="${esc(vars)}"` : ''} data-b="${bic}">
      <div class="ke"><span>${etiket}</span><b>${esc(BIC[bic](v))}</b></div>
      <input type="range" min="0" max="1000" value="${o}" style="--p:${o / 10}%;--a:${bas}%" aria-label="${esc(etiket)}"></div>`;
  }
  const BIC = {
    tam: v => String(Math.round(v)),
    isa: v => (v > 0 ? '+' : '') + Math.round(v),
    ev: v => (v > 0 ? '+' : v < 0 ? '−' : '') + Math.abs(v).toFixed(1),
    enst: v => v >= 1e9 ? `${(v / 1e9).toFixed(1)}s` : `1/${Math.round(1e9 / v)}`,
    kel: v => `${Math.round(v / 50) * 50} K`,
    zoom: v => `${v.toFixed(1)}×`,
    yuz: v => `${Math.round(v * 100)}%`,
    lens: v => v.toFixed(2),
    mbps: v => `${Math.round(v / 1e6)} Mbps`,
  };
  function degerOf(ks, o) {
    const lo = +ks.dataset.lo, hi = +ks.dataset.hi, f = o / 1000;
    let v = ks.dataset.log ? lo * Math.pow(hi / lo, f) : lo + (hi - lo) * f;
    const adim = +ks.dataset.adim;
    if (adim) v = Math.round(v / adim) * adim;
    return +v.toFixed(4);
  }
  const bol = (id, baslik, ic, sag = '') => `<details class="bol" data-b="${id}"${ACIK.has(id) ? ' open' : ''}>
    <summary><span class="bb">${baslik}</span><span class="oz mono"></span>${sag ? `<span class="oto mono">${t('kamera.oto')}</span>${sag}` : ''}${ik('k-ok')}</summary><div class="bi">${ic}</div></details>`;
  const sat = (ikon, ad, anah) => `<li class="satir-a">${ikon ? ik(ikon) : ''}<span>${ad}</span>${anah}</li>`;

  function bicimler(c) {  // Oturum.Formats ile aynı kural: 4K'ya kadar, 60 ve 30
    const l = [];
    for (const f of c.formats || []) for (const fps of [60, 30]) if (f.w <= 3840 && f.max_fps >= fps) l.push({ w: f.w, h: f.h, fps });
    return l;
  }
  const BAD = f => `${f.w >= 3840 ? '4K' : f.h + 'p'} ${f.fps}`;

  // ---------- panel ----------
  function panel(d) {
    const p = K.querySelector('.panel'), c = d.caps, s = d.state || {}, g = d.ayar || {};
    if (d.asama !== 'acik') {
      capsAnah = setAnah = ''; lutAnah = null;
      p.querySelectorAll('.kutu:not(.bag)').forEach(k => { k.innerHTML = ''; });
      return;
    }
    const ca = JSON.stringify(c || null) + '|' + (c ? [s.ae, s.af, s.awb, s.codec, s.portrait_blur].join() : '');
    if (ca !== capsAnah) {
      if (!ACIK.size) ACIK.add('gor');
      if (c && ilkCaps) { ilkCaps = false; ACIK.clear(); ACIK.add('poz'); }  // en sık kullanılan bölüm açık
      capsAnah = ca;
      p.querySelector('.mercek').innerHTML = mercek(c, s, g);
      p.querySelector('.bolumler').innerHTML = bolumler(c, s, g);
      bagla(p);
    }
    if (lutAnah !== (g.lut || '')) { lutAnah = g.lut || ''; renk(p.querySelector('.renk'), lutAnah); }
    guncelle(p, s, g);
    const sa = JSON.stringify([d.setler, g.set, !!d.state]);
    if (sa !== setAnah) { setAnah = sa; setlerCiz(p.querySelector('.setler'), d.setler || [], g.set, !!d.state); }
  }

  // maket "Kamera" kartı: Mercek · Çözünürlük · Kare · Zoom · Ayna · Fener (caps'te olmayan satır çizilmez)
  const RES_AD = f => f.w >= 3840 ? '4K' : `${f.h}p`;
  function mercek(c, s, g) {
    let h = '<ul class="opts">';
    if (c) {
      const kam = (c.cameras || []).slice().sort((a, b) => SIRA(a) - SIRA(b));
      if (kam.length > 1) h += `<li>${ik('k-cevir')}<span>${t('kamera.mercek')}</span><div class="seg kucuk lens">${kam.map(x => `<button data-v="${esc(x.id)}" data-cam="${esc(x.id)}" title="${esc(x.name)}">${esc(LENS(x))}</button>`).join('')}</div></li>`;
      const fl = bicimler(c), rl = [...new Map(fl.map(f => [`${f.w}x${f.h}`, f])).values()].sort((a, b) => a.w - b.w);
      if (rl.length) {
        h += `<li>${ik('k-coz')}<span>${t('kamera.cozunurluk')}</span><div class="seg kucuk bic-r">${rl.map(f => `<button data-v="${f.w}x${f.h}"${f.w > 1920 && s.codec !== 'hevc' ? ' disabled' : ''}>${RES_AD(f)}</button>`).join('')}</div></li>`;
        const fpsl = [...new Set(fl.map(f => f.fps))].sort((a, b) => a - b);
        h += `<li>${ik('k-kare')}<span>${t('kamera.kare')}</span><div class="seg kucuk bic-f">${fpsl.map(x => `<button data-v="${x}">${x}</button>`).join('')}</div></li>`;
      }
      if (c.zoom_max > c.zoom_min) h += `<li class="ks-li">${kay('zoom', 'Zoom', c.zoom_min, c.zoom_max, s.zoom ?? c.zoom_min, 'zoom', { log: true })}</li>`;
    }
    h += sat('k-ayna', t('kamera.ayna'), sw('ayna', g.ayna, t('kamera.ayna')));
    if (c?.torch) h += sat('k-fener', t('kamera.fener'), sw('torch', s.torch, t('kamera.fener')));
    return h + '</ul>';
  }
  // biçim: çözünürlük değişince kare hızı o çözünürlükte yoksa en yakın alttaki seçilir
  function bicimSec(w, h, fps) {
    const fl = bicimler(D.caps || {}), var_ = x => fl.some(f => f.w === w && f.h === h && f.fps === x);
    if (!var_(fps)) fps = fl.filter(f => f.w === w && f.h === h).map(f => f.fps).sort((a, b) => b - a)[0];
    if (!fps) return;
    Object.assign(D.state, { w, h, fps });
    set('format', { w, h, fps }, true);
    guncelle(K.querySelector('.panel'), D.state, D.ayar);
  }
  // Renk: LUT dosyası (Odak süzgeci). Yok = kaldır, ad = seçili LUT, + = .cube seç
  function renk(el, lut) {
    const ad = lut ? lut.split(/[\\/]/).pop().replace(/\.cube$/i, '') : '';
    el.innerHTML = `<div class="kb">${t('kamera.renk')}</div><div class="cipler">
      <button class="cip${lut ? '' : ' on'}" data-lut="yok">${t('kamera.yok')}</button>${lut ? `<button class="cip on lutad" title="${esc(lut)}">${esc(ad)}</button>` : ''}
      <button class="cip lutb" aria-label="${t('kamera.lut_sec')}">${ik('k-arti')}LUT</button></div>`;
    const yeni = y => { D.ayar.lut = y; gonder({ komut: 'goruntu', lut: y }); lutAnah = y; renk(el, y); };
    el.querySelector('[data-lut]').onclick = () => { if (lut) yeni(''); };
    el.querySelector('.lutb').onclick = async () => { const y = await api().lut_sec(); if (y) yeni(y); };
  }

  function bolumler(c, s, g) {
    let h = '';
    if (c) {
      const man = s.ae === 'manual';
      const pz = man && c.ae_custom
        ? kay('iso', 'ISO', c.iso_min, c.iso_max, s.iso ?? c.iso_min, 'tam', { log: true }) + kay('exposure_ns', t('kamera.enstantane'), Math.max(c.exp_min_ns, 1e5 / 10), c.exp_max_ns, s.exposure_ns ?? 16666666, 'enst', { log: true })
        : kay('ev', 'EV', c.ev_min ?? -2, c.ev_max ?? 2, s.ev ?? 0, 'ev', { adim: .1, var: 0 });
      h += bol('poz', t('kamera.pozlama'), pz, c.ae_custom ? sw('ae', !man, t('kamera.oto_pozlama')) : '');
      if (c.af_lens_position || c.af_lock) {
        const m = s.af === 'manual';
        h += bol('odak', t('kamera.odak'), m && c.af_lens_position ? kay('lens_position', t('kamera.konum'), 0, 1, s.lens_position ?? .5, 'lens') : `<div class="not mono">${t('kamera.oto')}</div>`, sw('af', !m, t('kamera.oto_odak')));
      }
      if (c.wb_gains) {
        const m = s.awb === 'manual';
        h += bol('bd', t('kamera.beyaz_dengesi'), m ? kay('kelvin', t('kamera.sicaklik'), 2500, 8000, s.kelvin ?? 5000, 'kel') + kay('tint', t('kamera.ton'), -150, 150, s.tint ?? 0, 'isa', { var: 0 }) : `<div class="not mono">${t('kamera.oto')}</div>`, sw('awb', !m, t('kamera.oto_beyaz')));
      }
    }
    // görüntü (PC tarafı, Odak süzgeçleri)
    const gor = kay('g:netlik', t('kamera.netlik'), 0, 100, g.netlik ?? 0, 'tam', { adim: 1, var: 0 })
      + [['kontrast', t('kamera.kontrast')], ['parlaklik', t('kamera.parlaklik')], ['doygunluk', t('kamera.doygunluk')], ['sicaklik', t('kamera.sicaklik')]].map(([k, e]) => { return kay('g:' + k, e, -100, 100, g[k] ?? 0, 'isa', { adim: 1, var: 0 }); }).join('');
    h += bol('gor', t('kamera.goruntu'), gor);
    if (c) {  // ileri: biçim, kodek, bit hızı, telefon efektleri
      let il = '';
      if ((c.codecs || []).length > 1) il += `<div class="alt-b">${t('kamera.kodek')}</div><div class="seg kucuk kodek">${c.codecs.map(x => `<button data-v="${esc(x)}" data-codec="${esc(x)}">${x === 'hevc' ? 'HEVC' : 'H.264'}</button>`).join('')}</div>`;
      if (s.bitrate) il += kay('bitrate', t('kamera.bit_hizi'), 5e6, 100e6, s.bitrate, 'mbps', { log: true, adim: 1e6 });
      if (c.portrait_blur) il += sat('', t('kamera.arka_blur'), sw('portrait_blur', s.portrait_blur, t('kamera.arka_blur'))) + (s.portrait_blur ? kay('blur_strength', t('kamera.guc'), 0, 1, s.blur_strength ?? .5, 'yuz') : '');
      if (c.auto_frame) il += sat('', t('kamera.oto_kadraj'), sw('auto_frame', s.auto_frame, t('kamera.oto_kadraj')));
      if (il) h += bol('ileri', t('kamera.ileri'), il);
    }
    return h;
  }

  function bagla(p) {
    p.querySelectorAll('details.bol').forEach(x => x.ontoggle = () => { x.open ? ACIK.add(x.dataset.b) : ACIK.delete(x.dataset.b); });
    p.querySelectorAll('.ks').forEach(ks => {
      const r = ks.querySelector('input'), b = ks.querySelector('b'), k = ks.dataset.k;
      const uygula = son => {
        const v = degerOf(ks, +r.value);
        r.style.setProperty('--p', `${r.value / 10}%`);
        b.textContent = BIC[ks.dataset.b](v);
        DOKUNMA.set(k, Date.now() + (son ? 900 : 1e15));
        if (k.startsWith('g:')) { const gk = k.slice(2); D.ayar[gk] = v; gonderKis('g' + gk, son, () => gonder({ komut: 'goruntu', [gk]: v })); }
        else set(k, v, son);
      };
      r.oninput = () => uygula(false);
      r.onchange = () => uygula(true);
      if (ks.dataset.var !== undefined) ks.querySelector('.ke').ondblclick = () => {  // çift tık: sıfırla
        const v = +ks.dataset.var, lo = +ks.dataset.lo, hi = +ks.dataset.hi;
        r.value = Math.round((v - lo) / (hi - lo) * 1000); uygula(true);
      };
    });
    p.querySelectorAll('[data-sw]').forEach(x => x.onclick = e => {
      e.preventDefault(); e.stopPropagation();
      const on = !x.classList.contains('on'), k = x.dataset.sw;
      x.classList.toggle('on', on); x.setAttribute('aria-checked', on); DOKUNMA.set('sw' + k, Date.now() + 1500);
      if (k === 'ayna') { D.ayar.ayna = on; gonder({ komut: 'ayna', acik: on }); return; }
      const v = { ae: on ? 'auto' : 'manual', af: on ? 'auto' : 'manual', awb: on ? 'auto' : 'manual' }[k] ?? on;
      set(k, v, true);
      if (['ae', 'af', 'awb', 'portrait_blur'].includes(k)) {  // bölümün içeriği değişir: hemen yeniden kur
        const det = x.closest('details'); if (det) ACIK.add(det.dataset.b);
        capsAnah = ''; panel(D);
      }
    });
    const lens = p.querySelector('.seg.lens');
    if (lens) Helm.seg(lens, v => { kirp(); set('camera', v, true); });
    const kod = p.querySelector('.seg.kodek');
    if (kod) Helm.seg(kod, v => { set('codec', v, true); capsAnah = ''; panel(D); });
    const br = p.querySelector('.seg.bic-r'), bf = p.querySelector('.seg.bic-f');
    if (br) Helm.seg(br, v => { const [w, h] = v.split('x').map(Number); bicimSec(w, h, Math.round(D.state?.fps || 30)); });
    if (bf) Helm.seg(bf, v => { const s = D.state || {}; if (s.w) bicimSec(s.w, s.h, +v); });
  }
  // mercek değişince diyafram kısa bir an kapanıp açılır (telefon akışı yeniden kurulur)
  function kirp() {
    const v = K.querySelector('.vizor');
    if (AZ.matches) return;
    v.classList.add('kirp'); clearTimeout(v._k); v._k = setTimeout(() => v.classList.remove('kirp'), 260);
  }
  const kisG = {};
  function gonderKis(ad, hemen, f) {
    const k = kisG[ad] || (kisG[ad] = { t: 0, z: 0 });
    clearTimeout(k.z);
    const git = () => { k.t = Date.now(); f(); };
    if (hemen || Date.now() - k.t >= 50) git(); else k.z = setTimeout(git, 50);
  }

  // yoklamadan gelen değerleri denetimlere yaz (elle dokunulanlar hariç)
  function guncelle(p, s, g) {
    const simdi = Date.now();
    p.querySelectorAll('.ks').forEach(ks => {
      const k = ks.dataset.k;
      if ((DOKUNMA.get(k) || 0) > simdi) return;
      const v = k.startsWith('g:') ? g[k.slice(2)] : s[k];
      if (v === undefined || v === null) return;
      const lo = +ks.dataset.lo, hi = +ks.dataset.hi;
      const o = Math.round(Math.min(1, Math.max(0, ks.dataset.log ? Math.log(v / lo) / Math.log(hi / lo) : (v - lo) / (hi - lo))) * 1000);
      const r = ks.querySelector('input');
      if (+r.value !== o) { r.value = o; r.style.setProperty('--p', `${o / 10}%`); }
      yaz(ks.querySelector('b'), BIC[ks.dataset.b](v));
    });
    p.querySelectorAll('[data-sw]').forEach(x => {
      const k = x.dataset.sw;
      const on = k === 'ayna' ? !!g.ayna : ['ae', 'af', 'awb'].includes(k) ? s[k] !== 'manual' : !!s[k];
      if ((DOKUNMA.get('sw' + k) || 0) > simdi) return;
      x.classList.toggle('on', on); x.setAttribute('aria-checked', on);
    });
    for (const [q, v] of [['.seg.lens', s.camera], ['.seg.kodek', s.codec], ['.seg.bic-r', s.w ? `${s.w}x${s.h}` : ''], ['.seg.bic-f', String(Math.round(s.fps || 0))]]) {
      const e = p.querySelector(q);
      if (e?._sec && e.querySelector('.on')?.dataset.v !== v) e._sec(v, false);
    }
    const fl = bicimler(D.caps || {});
    p.querySelectorAll('.seg.bic-f>button').forEach(x => { x.disabled = !!s.w && !fl.some(f => f.w === s.w && f.h === s.h && f.fps === +x.dataset.v); });
    // bölüm özetleri (kapalıyken görünür)
    const oz = (id, t) => { const e = p.querySelector(`[data-b="${id}"] .oz`); if (e) yaz(e, t); };
    oz('poz', s.ae === 'manual' ? `ISO ${Math.round(s.iso)} · ${BIC.enst(s.exposure_ns)}` : s.ev ? `EV ${BIC.ev(s.ev)}` : '');
    oz('odak', s.af === 'manual' ? BIC.lens(s.lens_position ?? 0) : '');
    oz('bd', s.awb === 'manual' ? BIC.kel(s.kelvin) : '');
    const degisen = ['netlik', 'kontrast', 'parlaklik', 'doygunluk', 'sicaklik'].filter(k => g[k]).length;
    oz('gor', degisen ? t('kamera.n_ayar', { n: degisen }) : '');
    oz('ileri', s.w ? BAD({ w: s.w, h: s.h, fps: Math.round(s.fps) }) : '');
  }

  // ---------- ön ayar (Odak setleri): satır = yükle, × = sil (iki tık), Kaydet = yeni ---------
  function setlerCiz(el, l, aktif, durumVar) {
    el.hidden = !l.length && !durumVar;  // ne yüklenecek set ne kaydedilecek durum var: kart hiç görünmez
    el.innerHTML = `<div class="kb">${t('kamera.on_ayar')}<div class="sagda"><button class="hapd cip yeni"${durumVar ? '' : ' disabled'}>${ik('k-kaydet')}${t('kamera.kaydet')}</button></div></div>
      <div class="liste">${l.map(a => `<div class="satir set${a === aktif ? ' sel' : ''}"><button class="ya" data-ad="${esc(a)}">${esc(a)}</button><span class="tik">${ik('k-tik')}</span><button class="sil" data-ad="${esc(a)}" aria-label="${t('kamera.sil')}">${ik('x')}</button></div>`).join('')}
      <label class="satir giris" hidden><input maxlength="24" spellcheck="false" placeholder="${t('kamera.ad')}"></label></div>`;
    el.querySelectorAll('.ya').forEach(b => b.onclick = () => { gonder({ komut: 'set_yukle', ad: b.dataset.ad }); el.querySelectorAll('.set').forEach(x => x.classList.toggle('sel', x.contains(b))); });
    el.querySelectorAll('.sil').forEach(b => b.onclick = () => {
      const c = b.closest('.set');
      if (!c.classList.contains('sor')) { c.classList.add('sor'); setTimeout(() => c.isConnected && c.classList.remove('sor'), 3000); return; }
      gonder({ komut: 'set_sil', ad: b.dataset.ad }); c.classList.add('gidiyor');
    });
    const y = el.querySelector('.yeni'), g = el.querySelector('.giris'), i = g.querySelector('input');
    y.onclick = () => { if (y.disabled) return; g.hidden = false; i.value = ''; i.focus(); };
    // önce değer boşaltılır: gizlemenin tetiklediği blur ikinci kez kaydetmesin, Esc kaydetmesin
    const bit = kaydet => { if (g.hidden) return; const ad = i.value.trim(); i.value = ''; g.hidden = true; if (kaydet && ad) gonder({ komut: 'set_kaydet', ad }); };
    i.onkeydown = e => { if (e.key === 'Enter') bit(true); if (e.key === 'Escape') bit(false); };
    i.onblur = () => bit(true);
  }

  // adacık için arka plan yoklaması: sayfa görünmezken 4 sn'de bir, yalnız ilk yanıt gelene dek ve Odak açıkken
  let arka = false;
  setInterval(async () => {
    if (acik || arka || document.hidden || !api() || (D.asama && D.asama !== 'acik')) return;
    arka = true;
    try { const x = await api().durum(); if (x && !acik) { D = x; adaYaz(x); } } catch (e) { console.error(e); } finally { arka = false; }
  }, 4000);

  Helm.sayfa('kamera', {
    baslat,
    gorunur(b) {
      acik = b;
      clearInterval(zaman); zaman = 0;
      if (b) { sor(); zaman = setInterval(sor, 500); }
      if (K) onizle();
    },
  });
})();
