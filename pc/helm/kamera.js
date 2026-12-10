/* Kamera sayfası (B4, Odak). Arka uç: masaustu/src/sayfalar.rs → Helm.api('kamera').<metot>(). Kabuk sözleşmesi: helm/kabuk.js başı.
   Görünürken saniyede 2 durum() yoklaması; görünmezken hiç çağrı yok, önizleme img'si bırakılır ve Odak'ta kapatılır.
   Denetimler telefonun caps'inden kurulur: caps'te olmayan denetim hiç çizilmez.
   Düzen (pc-taslak): solda diyaframlı vizör kartı + alt şerit (USB/Wi-Fi, sanal kamera, Kes), sağda Mercek · Renk · Ön ayar · ince ayar kartları. */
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
  </svg>`;
  // kapalıyken diyafram arkasında, beklerken sönük: taslağın derinlikli masa sahnesi (üç katman imleçle kayar)
  const SAHNE = `<svg viewBox="0 0 160 120" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><defs><linearGradient id="k-sd1" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3d4744"/><stop offset="1" stop-color="#1c2321"/></linearGradient><radialGradient id="k-sd2" cx=".75" cy=".2" r=".6"><stop offset="0" stop-color="#fff" stop-opacity=".18"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient></defs>
    <g class="kz kz-a"><rect x="-10" y="-10" width="180" height="140" fill="url(#k-sd1)"/><rect width="160" height="120" fill="url(#k-sd2)"/><rect x="104" y="10" width="40" height="52" rx="2" fill="#56635f" opacity=".5"/><path d="M124 10v52M104 36h40" stroke="#2a3230" stroke-width="1.5"/>
    <rect x="-10" y="84" width="180" height="46" fill="#141a18"/><path d="M-10 84h180" stroke="#2f3835"/></g>
    <g class="kz kz-o"><rect x="86" y="72" width="44" height="12" rx="2" fill="#262d2b"/><rect x="90" y="40" width="2" height="32" fill="#2a3230"/><path d="M84 40h16l-4-8h-8z" fill="#c9a46a" opacity=".8"/><rect x="58" y="62" width="16" height="22" rx="3" fill="#7c9e8b"/><ellipse cx="66" cy="62" rx="8" ry="2.4" fill="#cfe0d4"/></g>
    <g class="kz kz-n"><path d="M28 84V58M28 58c-8-6-10-14-4-20M28 60c6-8 14-8 18-4M28 66c-6-2-12 0-14 4" stroke="#4e6b5c" stroke-width="3" stroke-linecap="round" fill="none"/><rect x="20" y="76" width="16" height="10" rx="2" fill="#2a3230"/></g></svg>`;
  const IRIS = `<svg class="iris" viewBox="-50 -50 100 100" preserveAspectRatio="xMidYMid slice" aria-hidden="true">${[0, 1, 2, 3, 4, 5].map(i => `<path class="bl" style="--a:${i * 60}deg" d="M-110 0H110V110H-110Z"/>`).join('')}</svg>`;
  const C = '<svg class="ciz" viewBox="0 0 176 140" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">';
  const CIZ = {  // çarpılı çerçeve (hata), üst üste iki kamera (zaten açık), soru işaretli kutu (araç eksik)
    hata: `${C}<rect x="44" y="30" width="88" height="62" rx="9" stroke-dasharray="5 5" opacity=".7"/><path d="M78 51l20 20M98 51L78 71"/></svg>`,
    zaten: `${C}<rect x="62" y="24" width="76" height="52" rx="8" stroke-dasharray="4 5" opacity=".55"/><rect x="40" y="40" width="80" height="56" rx="9" fill="var(--film)"/><circle cx="80" cy="68" r="10"/><circle cx="80" cy="68" r="3.5"/></svg>`,
    eksik: `${C}<path d="M58 44l30-14 30 14v38l-30 14-30-14z" opacity=".7"/><path d="M58 44l30 14 30-14M88 58v38" opacity=".45"/><path d="M82 70a6 6 0 1 1 8 5.6c-1.4.6-2 1.6-2 3v1" transform="translate(0 -6)"/><circle cx="88" cy="81" r=".8"/></svg>`,
  };

  const api = () => Helm.api('kamera');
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
    kok.querySelector('.govde').innerHTML = `<div class="kam" data-a="kapali" data-mod="usb">
      <section class="sol"><div class="kutu onizle" data-g>
        <div class="vizor">
          <div class="cerceve">
            <div class="sah">${SAHNE}</div>
            <img class="kare" alt="" draggable="false">
            <div class="ucte"></div>
            <div class="kose"><i></i><i></i><i></i><i></i></div>
            <span class="halka"></span>
          </div>
          ${IRIS}
          <div class="vz-ust"><span class="canli-r"><i class="nokta"></i><span class="hd"></span><span class="mono sure"></span></span><span class="olc mono"><span class="cz-c"></span><span class="hs"><span class="hf"></span><em>fps</em></span><span class="hs"><span class="hm"></span><em>Mbps</em></span></span></div>
          <div class="bekle"><div class="cz"></div><b></b><small class="mono"></small><button class="acd"><span class="yz"></span><svg class="yh" viewBox="0 0 32 32"><circle cx="16" cy="16" r="14"/></svg></button></div>
        </div>
        <div class="eylem">
          <div class="seg kucuk mod"><button data-v="usb" data-m="usb">${ik('k-usb')}USB</button><button data-v="wifi" data-m="wifi">${ik('k-wifi')}Wi-Fi</button></div>
          <label class="kalan ip"><input class="mono" inputmode="decimal" spellcheck="false" placeholder="192.168.1.20" aria-label="IP"></label>
          <label class="kalan kod"><input class="mono" inputmode="numeric" maxlength="6" spellcheck="false" placeholder="${t('kamera.kod')}" aria-label="${t('kamera.kod_a')}"></label>
          <span class="vk mono"><i class="nokta"></i>${t('kamera.sanal')}</span>
          <button class="hapd acb"></button>
        </div>
      </div></section>
      <aside class="panel">
        <div class="kutu mercek" data-g></div>
        <div class="kutu renk" data-g></div>
        <div class="kutu setler" data-g></div>
        <div class="kutu bolumler" data-g></div>
      </aside>
    </div>`;
    const $ = s => kok.querySelector(s);
    const bas = async b => {
      if (b.disabled || b._bas) return;
      b._bas = true; b.setAttribute('aria-busy', 'true');
      if (D.asama !== 'acik') $('.acd').classList.add('yukle');
      try { ciz(await (D.asama === 'acik' ? api().kapat() : api().ac())); } finally { b._bas = false; ciz(D); }
    };
    $('.acb').onclick = e => bas(e.currentTarget);
    $('.acd').onclick = e => bas(e.currentTarget);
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
    // derinlik: görüntü yokken sahnenin üç katmanı imleçle farklı hızda kayar
    viz.onpointermove = e => {
      if (AZ.matches || viz.classList.contains('kareli') || $('.kam').dataset.a !== 'bekliyor') return;
      const r = viz.getBoundingClientRect(), x = (e.clientX - r.left) / r.width - .5, y = (e.clientY - r.top) / r.height - .5;
      [['.kz-a', -1.2], ['.kz-o', 2.2], ['.kz-n', 4.2]].forEach(([q, k]) => { viz.querySelector(q).style.transform = `translate(${(x * k * 2).toFixed(2)}px,${(y * k * 1.4).toFixed(2)}px)`; });
    };
    viz.onpointerleave = () => viz.querySelectorAll('.kz').forEach(g => g.style.transform = '');
    const p = $('.panel');
    p.addEventListener('scroll', () => tasar(p), { passive: true });
    new ResizeObserver(() => tasar(p)).observe(p);
    ciz({ asama: 'kapali' });
  }
  const tasar = p => p.classList.toggle('tasar', p.scrollHeight - p.scrollTop - p.clientHeight > 2);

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
  function ciz(d) {
    if (!d) return;
    D = d;
    const $ = s => K.querySelector(s), kam = $('.kam'), s = d.state || {};
    const a = d.eksik && d.asama !== 'acik' ? 'eksik' : d.asama === 'acik' ? (d.bagli ? 'canli' : 'bekliyor') : d.asama;
    kam.dataset.a = a;
    const mod = d.ayar?.mode || 'usb', yer = mod === 'wifi' ? `Wi-Fi · ${d.ayar?.ip || '—'}` : 'USB';
    kam.dataset.mod = mod;
    if (s.w && s.h && !$('.vizor').classList.contains('kareli')) $('.cerceve').style.setProperty('--ar', (s.w / s.h).toFixed(4));
    const cz = $('.bekle .cz'), cizim = CIZ[a] || '';
    if (cz.dataset.c !== a) { cz.dataset.c = a; cz.innerHTML = cizim; }
    // Odak'ın "Wi-Fi: telefonun IP adresini girin" gibi cümleleri yazılmaz: IP alanı kırmızı halkayla işaretlenir, kısa etiket kalır
    const ipYok = [d.durum, d.hata, ...(d.olay || []).map(o => o[1])].some(x => IPYOK.test(x || ''));
    $('.ip').classList.toggle('istek', ipYok && mod === 'wifi');
    const kisa = x => IPYOK.test(x || '') ? t('kamera.ip_yok') : x;
    const [bas, alt] = {
      kapali: ['', ''],
      basliyor: [t('kamera.basliyor'), ''],
      bekliyor: [kisa(d.durum) || t('kamera.iphone_bekleniyor'), mod === 'wifi' ? d.ayar?.ip || '' : ''],  // USB zaten şeritte
      canli: [t('kamera.goruntu_geliyor'), yer],
      hata: [t('kamera.odak_kapandi'), kisa(d.hata) || ''],
      zaten: [t('kamera.odak_zaten'), ''],
      eksik: [t('kamera.odak_yok'), 'Odak.exe'],
    }[a];
    yaz($('.bekle b'), bas); yaz($('.bekle small'), alt);
    // başlık altı: kısa durum (+ mercek)
    const cam = (d.caps?.cameras || []).find(x => x.id === s.camera), m = mod === 'wifi' ? 'wi-fi' : 'usb';
    yaz(K.querySelector('.sbas small'), { kapali: '', basliyor: t('kamera.u_basliyor'), bekliyor: t('kamera.u_bekliyor', { m }), canli: `${t('kamera.u_canli', { m })}${s.w ? ` · ${s.w}×${s.h}` : ''}${cam ? ` · ${LENS(cam)}` : ''}`, hata: t('kamera.u_hata'), zaten: t('kamera.u_zaten'), eksik: t('kamera.u_eksik') }[a]);
    // vizör üstü: Canlı + süre (bu oturumda canlı geçen), çözünürlük · fps · Mbps
    if (a === 'canli') canliT0 ||= Date.now(); else if (a !== 'bekliyor') canliT0 = 0;
    yaz($('.hd'), a === 'canli' ? t('kamera.canli') : a === 'bekliyor' ? t('kamera.bekliyor') : '');
    const sn = canliT0 && a === 'canli' ? Math.floor((Date.now() - canliT0) / 1000) : -1;
    yaz($('.sure'), sn < 0 ? '' : `${String(Math.floor(sn / 60)).padStart(2, '0')}:${String(sn % 60).padStart(2, '0')}`);
    yaz($('.cz-c'), s.w ? `${s.w}×${s.h}` : '');
    if (a === 'canli') { yuvarla($('.hf'), String(Math.round(d.fps || 0))); yuvarla($('.hm'), (+d.mbps || 0).toFixed(1)); }
    // eylemler: ortada Aç (kapalı durumlar), şeritte Kes (açıkken)
    const b = $('.acb'), acd = $('.acd'), kapat = d.asama === 'acik';
    const ne = kapat ? 'kapat' : a === 'basliyor' ? 'bekle' : 'ac';
    if (b.dataset.n !== ne) {
      b.dataset.n = ne;
      const ac = a === 'hata' || a === 'zaten' ? t('kamera.yeniden_ac') : t('kamera.ac');
      b.innerHTML = kapat ? `${ik('x')}${t('kamera.kes')}` : ac;
      yaz(acd.querySelector('.yz'), ac);
    }
    b.disabled = acd.disabled = a === 'eksik';
    const mesgul = a === 'basliyor' || !!b._bas || !!acd._bas;
    b.toggleAttribute('aria-busy', mesgul); acd.toggleAttribute('aria-busy', mesgul);
    acd.classList.toggle('yukle', mesgul && !kapat);
    // bağlantı
    const ms = $('.mod');
    if (ms.querySelector('.on')?.dataset.v !== mod) ms._sec(mod, false);
    if (!((DOKUNMA.get('bag') || 0) > Date.now())) { $('.ip input').value = d.ayar?.ip || ''; $('.kod input').value = d.ayar?.code || ''; }
    // iletiler (set hatası vb.) bir kez
    for (const [no, m_] of d.olay || []) if (no > gorulen) { gorulen = no; if (!IPYOK.test(m_)) window.tost?.(TR[m_.split(':')[0]] || m_, { tur: 'hata', alt: m_ }); }
    if (!d.olay?.length) gorulen = Math.min(gorulen, d.no || 0);
    panel(d);
    onizle();
  }
  const IPYOK = /IP adres/i;
  const TR = { set_kaydet: t('kamera.e_set_kaydet'), set_yukle: t('kamera.e_set_yukle'), set_sil: t('kamera.e_set_sil'), goruntu: t('kamera.e_lut'), set: t('kamera.e_set') };

  // ---------- denetim parçaları ----------
  const sw = (ad, acikmi, etiket = '') => `<button class="anh${acikmi ? ' on' : ''}" role="switch" aria-checked="${!!acikmi}" data-sw="${ad}" aria-label="${esc(etiket || ad)}"></button>`;
  // kaydırıcı: oran (0..1000) <-> değer; log: üstel ölçek (ISO, enstantane)
  function kay(ad, etiket, lo, hi, v, bic, { log = false, adim = 0, var: vars } = {}) {
    const ora = x => log ? Math.log(x / lo) / Math.log(hi / lo) : (x - lo) / (hi - lo);
    const o = Math.round(Math.min(1, Math.max(0, ora(v))) * 1000), bas = vars !== undefined ? ora(vars) * 100 : 0;
    return `<div class="ks${bas > 0 ? ' iki' : ''}" data-k="${ad}" data-lo="${esc(lo)}" data-hi="${esc(hi)}" data-log="${log ? 1 : ''}" data-adim="${adim}"${vars !== undefined ? ` data-var="${esc(vars)}"` : ''} data-b="${bic}">
      <div class="ke"><span>${etiket}</span><b class="mono">${esc(BIC[bic](v))}</b></div>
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
  const sat = (ikon, ad, anah) => `<div class="satir-a">${ikon ? ik(ikon) : ''}<span>${ad}</span>${anah}</div>`;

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
      p.querySelectorAll('.kutu').forEach(k => { k.innerHTML = ''; });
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
    tasar(p);
  }

  function mercek(c, s, g) {
    let h = `<div class="kb">${t('kamera.mercek')}</div>`;
    if (c) {
      const kam = (c.cameras || []).slice().sort((a, b) => SIRA(a) - SIRA(b));
      if (kam.length > 1) h += `<div class="seg lens">${kam.map(x => `<button class="${x.position === 'front' ? '' : 'mono'}" data-v="${esc(x.id)}" data-cam="${esc(x.id)}" title="${esc(x.name)}">${esc(LENS(x))}</button>`).join('')}</div>`;
      if (c.zoom_max > c.zoom_min) h += kay('zoom', 'Zoom', c.zoom_min, c.zoom_max, s.zoom ?? c.zoom_min, 'zoom', { log: true });
    }
    h += '<div class="satirlar">';
    if (c?.torch) h += sat('k-fener', t('kamera.fener'), sw('torch', s.torch, t('kamera.fener')));
    h += sat('k-ayna', t('kamera.ayna'), sw('ayna', g.ayna, t('kamera.ayna')));
    return h + '</div>';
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
      const fl = bicimler(c);
      if (fl.length > 1) il += `<div class="alt-b">${t('kamera.bicim')}</div><div class="cipler bic">${fl.map(f => `<button class="cip mono" data-f="${esc(f.w)}x${esc(f.h)}x${esc(f.fps)}"${f.w > 1920 && s.codec !== 'hevc' ? ' disabled' : ''}>${BAD(f)}</button>`).join('')}</div>`;
      if ((c.codecs || []).length > 1) il += `<div class="alt-b">${t('kamera.kodek')}</div><div class="seg kucuk kodek">${c.codecs.map(x => `<button data-v="${esc(x)}" data-codec="${esc(x)}">${x === 'hevc' ? 'HEVC' : 'H.264'}</button>`).join('')}</div>`;
      if (s.bitrate) il += kay('bitrate', t('kamera.bit_hizi'), 5e6, 100e6, s.bitrate, 'mbps', { log: true, adim: 1e6 });
      if (c.portrait_blur) il += sat('', t('kamera.arka_blur'), sw('portrait_blur', s.portrait_blur, t('kamera.arka_blur'))) + (s.portrait_blur ? kay('blur_strength', t('kamera.guc'), 0, 1, s.blur_strength ?? .5, 'yuz') : '');
      if (c.auto_frame) il += sat('', t('kamera.oto_kadraj'), sw('auto_frame', s.auto_frame, t('kamera.oto_kadraj')));
      if (il) h += bol('ileri', t('kamera.ileri'), il);
    }
    return h;
  }

  function bagla(p) {
    p.querySelectorAll('details.bol').forEach(x => x.ontoggle = () => { x.open ? ACIK.add(x.dataset.b) : ACIK.delete(x.dataset.b); tasar(p); });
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
    p.querySelectorAll('[data-f]').forEach(x => x.onclick = () => { const [w, h, fps] = x.dataset.f.split('x').map(Number); Object.assign(D.state, { w, h, fps }); set('format', { w, h, fps }, true); guncelle(p, D.state, D.ayar); });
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
    for (const [q, v] of [['.seg.lens', s.camera], ['.seg.kodek', s.codec]]) {
      const e = p.querySelector(q);
      if (e?._sec && e.querySelector('.on')?.dataset.v !== v) e._sec(v, false);
    }
    p.querySelectorAll('[data-f]').forEach(x => x.classList.toggle('on', x.dataset.f === `${s.w}x${s.h}x${Math.round(s.fps)}`));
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
      <div class="liste">${l.map(a => `<div class="satir cip set${a === aktif ? ' sel' : ''}"><button class="ya" data-ad="${esc(a)}">${esc(a)}</button><span class="tik">${ik('k-tik')}</span><button class="sil" data-ad="${esc(a)}" aria-label="${t('kamera.sil')}">${ik('x')}</button></div>`).join('')}
      <label class="satir cip giris" hidden><input maxlength="24" spellcheck="false" placeholder="${t('kamera.ad')}"></label></div>`;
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
