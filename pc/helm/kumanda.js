/* PC sayfası (iç ad kumanda, B2): telefondan PC kontrolünün PC tarafı. Arka uç: masaustu/src/sayfalar.rs + kumanda.rs → Helm.api('kumanda').<metot>().
   Taslak dili (pc-taslak.html #s-pc): kahraman kart (istek/dk + çizgi + CPU/Bellek/Son istek/Cihaz/Açık), Eşleşme (kod + halka + cihazlar),
   Ses / Parlaklık kaydırıcıları + Medya (/yerel/ses, /yerel/parlaklik, /yerel/medya), Güç (/yerel/calistir kuru:false; Yeniden/Kapat'ta
   tek sayaç Kumanda'nınki, vazgeç /yerel/vazgec), Uygulamalar ızgarası (sürükle sırala, düzenle, dene), Kayıt.
   Yoklama yalnız sayfa görünürken: durum (+ses) 2 sn (kod açıkken 1 sn), eylemler 6 sn, parlaklık 10 sn, kayıt açıksa 4 sn. */
(() => {
  const AD = 'kumanda';
  const api = () => Helm.api(AD);
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const ic = (d, k = '') => `<svg class="ic${k ? ' ' + k : ''}" viewBox="0 0 24 24">${d}</svg>`;
  const use = id => `<svg class="ic"><use href="#${id}"/></svg>`;
  const SINIR = 8192, GUC = ['kilitle', 'uyku', 'yeniden', 'kapat'];
  const AZHAREKET = matchMedia('(prefers-reduced-motion: reduce)');

  // SF Symbol adı (telefonda) → aynı çizgi dilinde SVG
  const SIMGE = {
    app: '<rect x="4.5" y="4.5" width="15" height="15" rx="4.5"/>',
    sparkle: '<path d="M12 3l2.1 6.9L21 12l-6.9 2.1L12 21l-2.1-6.9L3 12l6.9-2.1z"/>',
    'display.2': '<rect x="2.5" y="7" width="12.5" height="9" rx="1.6"/><path d="M6.5 20h4.5M8.75 16v4M8 3.5h11.5A1.5 1.5 0 0 1 21 5v8a1.5 1.5 0 0 1-1.5 1.5H17"/>',
    eye: '<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>',
    cube: '<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path d="M4 7.5l8 4.5 8-4.5M12 12v9"/>',
    iphone: '<rect x="7" y="2.5" width="10" height="19" rx="2.5"/><path d="M11 18.5h2"/>',
    camera: '<path d="M3 8.5A1.5 1.5 0 0 1 4.5 7h2.3l1.6-2.2h7.2L17.2 7h2.3A1.5 1.5 0 0 1 21 8.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z"/><circle cx="12" cy="12.8" r="3.6"/>',
    star: '<path d="M12 3.5l2.6 5.3 5.9.9-4.3 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.3-4.1 5.9-.9z"/>',
    terminal: '<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><path d="M7 9.5l3 2.5-3 2.5M12.5 15h4"/>',
    globe: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.4 2.6 3.6 5.4 3.6 8.5s-1.2 5.9-3.6 8.5c-2.4-2.6-3.6-5.4-3.6-8.5S9.6 6.1 12 3.5z"/>',
    folder: '<path d="M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2.5h8.5A1.5 1.5 0 0 1 21 9v9.5a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5z"/>',
    gamecontroller: '<path d="M7.5 7.5h9a4.5 4.5 0 0 1 4.4 5.4l-.8 3.9a2.2 2.2 0 0 1-3.8 1L14.6 16H9.4l-1.7 1.8a2.2 2.2 0 0 1-3.8-1l-.8-3.9A4.5 4.5 0 0 1 7.5 7.5z"/><path d="M8 10.5v3M6.5 12h3M15.5 11.5v.01M17.5 13v.01"/>',
    'music.note': '<path d="M9 18V5.5l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="15.5" r="2.5"/>',
    'doc.text': '<path d="M6 3h8l4 4v14H6z"/><path d="M14 3v4h4M9 12h6M9 16h6"/>',
    'play.rectangle': '<rect x="3" y="5" width="18" height="14" rx="4"/><path d="M10.5 9.5v5l4-2.5z"/>',
    message: '<path d="M4 5h16v11H9l-5 4z"/>',
    // güç (düzenlenmez)
    lock: '<rect x="5" y="10.5" width="14" height="10" rx="2.2"/><path d="M8 10.5V8a4 4 0 0 1 8 0v2.5"/>',
    moon: '<path d="M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z"/>',
    'arrow.clockwise': '<path d="M19 12a7 7 0 1 1-2.1-5M19 4.5V9h-4.5"/>',
    power: '<path d="M12 3.5v7.5"/><path d="M7.2 6.6a7 7 0 1 0 9.6 0"/>',
  };
  const SECIM = ['app', 'sparkle', 'display.2', 'eye', 'cube', 'iphone', 'camera', 'star', 'terminal', 'globe', 'folder', 'gamecontroller', 'music.note', 'doc.text', 'play.rectangle', 'message'];
  const sim = (ad, k) => ic(SIMGE[ad] || SIMGE.app, k);
  const ARTI = '<path d="M12 5.5v13M5.5 12h13"/>', TIK = '<path d="M5 12.5l4.5 4.5L19 7.5"/>', CARPI = '<path d="M6 6l12 12M18 6L6 18"/>';
  const OK = '<path d="M9 6l6 6-6 6"/>';
  const SES = '<path d="M4 9.5h3l4.5-4v13L7 14.5H4z"/><path d="M15.5 9a4 4 0 0 1 0 6"/><path d="M18 6.5a7.5 7.5 0 0 1 0 11"/>';
  const SESSIZ = '<path d="M4 9.5h3l4.5-4v13L7 14.5H4z"/><path d="M16 9.5l5 5M21 9.5l-5 5"/>';
  const GUNES = '<circle cx="12" cy="12" r="3.6"/><path d="M12 3v1.8M12 19.2V21M3 12h1.8M19.2 12H21M5.6 5.6l1.3 1.3M17.1 17.1l1.3 1.3M5.6 18.4l1.3-1.3M17.1 6.9l1.3-1.3"/>';
  const MUZIK = '<path d="M9 18V6l11-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="17.5" cy="16" r="2.5"/>';
  const ONCEKI = '<path d="M6 5.5v13"/><path d="M18.5 6v12L9.5 12z"/>', SONRAKI = '<path d="M18 5.5v13"/><path d="M5.5 6v12l9-6z"/>';
  const OYNAT = '<path d="M5 5.5v13l8-6.5z"/><path d="M16 6v12M20 6v12"/>';  // oynat/duraklat tek tuş: durum bilinmiyor
  const OYNA = '<path d="M7.5 5.5v13l10.5-6.5z"/>', DURAK = '<path d="M8.5 5.5v13M15.5 5.5v13"/>';

  const CIZ = `<svg class="ciz" viewBox="0 0 176 140" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="98" y="36" width="56" height="38" rx="6" opacity=".7"/><path d="M118 88h16M126 74v14" opacity=".7"/>
    <path class="dalga" d="M84 50q6 7 0 14M91 44q11 13 0 26" opacity=".45"/>
    <g transform="rotate(-10 52 72)"><rect x="34" y="34" width="36" height="72" rx="14" fill="var(--zemin)"/><circle cx="52" cy="56" r="7"/><path d="M46 76h12M46 84h12"/></g>
    <path d="M40 122h96" stroke-dasharray="2 6" opacity=".5"/></svg>`;

  let K, S = {}, E = [], G = [], zam = null, tur = 0, kodVar = false, onceki = null, eylemYuk = false;

  /* ---------- kayan sayı ---------- */
  function kay(el, v) {
    v = String(v);
    if (!el || el.dataset.v === v) return;
    const ilk = el.dataset.v === undefined;
    el.dataset.v = v;
    if (ilk || AZHAREKET.matches || !Helm.gorunur(AD)) { el.innerHTML = `<span>${esc(v)}</span>`; return; }
    const yon = /^\d/.test(v) && /^\d/.test(el.dataset.o || '') && parseFloat(v) < parseFloat(el.dataset.o) ? 'asa' : 'yuk';
    el.dataset.o = v;
    el.querySelectorAll('span.git').forEach(s => s.remove());
    const eski = el.querySelector('span');
    // sınıfı değiştir, ekleme: .gel.yuk (daha özgül) kalırsa giden sayı çıkış animasyonunu almaz, yenisiyle üst üste biner
    if (eski) eski.className = `git ${yon}`;
    el.insertAdjacentHTML('beforeend', `<span class="gel ${yon}">${esc(v)}</span>`);
    setTimeout(() => eski?.remove(), 320);
  }

  /* ---------- iskelet ---------- */
  // taslaktaki kumanda çizimi: dalgalar yalnız yeni istek gelince bir kez yayılır (sürekli salınım yok)
  const KUMANDA_B = `<svg viewBox="0 0 74 118" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
    <path class="kd1" d="M29 22a11 11 0 0 1 16 0"/><path class="kd2" d="M23 15a20 20 0 0 1 28 0"/><path class="kd3" d="M17 8a29 29 0 0 1 40 0"/>
    <rect x="17" y="34" width="40" height="82" rx="14"/><circle cx="37" cy="58" r="11"/><circle class="tik" cx="37" cy="58" r="3.4" stroke="none"/>
    <path d="M29 84h.01M45 84h.01M29 97h.01M45 97h.01" stroke-width="5"/><path d="M33 108h8" stroke-width="2.4"/></svg>`;
  const KARE = (k, ad) => `<div class="km-h" data-h="${k}"><span>${ad}</span><b class="km-n" data-k="${k}"></b><i><u></u></i></div>`;

  function iskelet(kok) {
    K = kok;
    K.querySelector('.govde').innerHTML = `
      <div class="km-kapali" hidden></div>
      <div class="km" hidden>
        <section class="kutu kahraman km-kah km-s8" data-g>
          <div class="km-pk">
            <div class="km-kb">${KUMANDA_B}</div>
            <div class="km-bd">
              <div class="km-gec"><b class="km-n" data-k="uy"></b><span class="it">${t('kumanda.dk')}</span></div>
              <div class="km-pkad mono"></div>
            </div>
            <div class="km-sp" aria-hidden="true"><svg class="km-spark" viewBox="0 0 300 96" preserveAspectRatio="none"></svg><i class="km-uc"></i></div>
          </div>
          <div class="km-alt km-alta">${KARE('cpu', 'CPU')}${KARE('ram', t('kumanda.bellek'))}${KARE('ms', t('kumanda.yanit'))}${KARE('son', t('kumanda.son_istek'))}${KARE('cih', t('kumanda.cihaz'))}${KARE('acik', t('kumanda.acik'))}</div>
        </section>
        <section class="kutu km-hal km-s4" aria-live="polite" data-g>
          <div class="kb">${t('kumanda.esleme')} <div class="sagda"><button class="hapd kir" id="km-esle" disabled><span>${t('kumanda.esle')}</span></button></div></div>
          <div class="km-kod">
            <div class="km-rakam"><b></b></div>
            <div class="km-halka"><svg viewBox="0 0 46 46"><circle cx="23" cy="23" r="20"/><circle class="on" cx="23" cy="23" r="20"/></svg><b class="km-n" data-k="kalan"></b></div>
            <div class="km-oldu" aria-hidden="true">${ic(TIK)}<b></b></div>
          </div>
          <div class="km-cl km-alta"></div>
        </section>
        <section class="kutu km-kk km-s4 km-ses" data-g>
          <div class="kb">${t('kumanda.ses')} <button class="km-sus" aria-label="${t('kumanda.sessiz')}" aria-pressed="false">${ic(SES, 's1')}${ic(SESSIZ, 's2')}</button><span class="sagda km-buyuk"><b class="km-n" data-k="ses"></b></span></div>
          <div class="km-kayd km-alta" data-k="ses" role="slider" tabindex="0" aria-label="${t('kumanda.ses')}" aria-valuemin="0" aria-valuemax="100"><i class="kd"></i>${ic(SES, 'ki')}</div>
        </section>
        <section class="kutu km-kk km-s4 km-isik" data-g>
          <div class="kb">${t('kumanda.parlaklik')} <span class="sagda km-buyuk"><b class="km-n" data-k="isik"></b></span></div>
          <div class="km-kayd km-alta" data-k="isik" role="slider" tabindex="0" aria-label="${t('kumanda.parlaklik')}" aria-valuemin="0" aria-valuemax="100"><i class="kd"></i>${ic(GUNES, 'ki')}</div>
        </section>
        <section class="kutu km-s4 km-md" data-g>
          <div class="km-mdu"><span class="km-kap">${ic(MUZIK)}</span><div class="km-mdy"><b class="km-pa">${t('kumanda.medya')}</b><span class="km-sa"></span></div></div>
          <div class="km-kon km-alta">
            <button data-m="geri" aria-label="${t('kumanda.onceki')}">${ic(ONCEKI)}</button>
            <button data-m="oynat" class="oyn" aria-label="${t('kumanda.oynat_duraklat')}">${ic(OYNAT)}</button>
            <button data-m="ileri" aria-label="${t('kumanda.sonraki')}">${ic(SONRAKI)}</button>
          </div>
        </section>
        <section class="kutu km-gk km-s4" data-g>
          <div class="kb">${t('kumanda.guc')}</div>
          <div class="km-guc"></div>
        </section>
        <section class="kutu km-ey km-s8" data-g>
          <div class="kb">${t('kumanda.uygulamalar')} <span class="mono" id="km-esay"></span><div class="sagda"><span class="km-olcu mono" id="km-bayt"></span></div></div>
          <div class="km-izg km-alta" role="list"></div>
          <div class="km-hata" hidden></div>
        </section>
        <details class="kutu km-kyt km-s12" data-g>
          <summary class="kb">${t('kumanda.kayit')} ${ic(OK, 'ok')}</summary>
          <div class="km-kl"></div>
        </details>
      </div>`;
    K.insertAdjacentHTML('beforeend', '<div class="km-ort" hidden></div>');
    $('#km-esle').onclick = kodUret;
    $('.km-kyt').addEventListener('toggle', () => { if ($('.km-kyt').open) kayitYukle(); });
    izgaraOlaylari($('.km-izg'));
    $('.km-guc').addEventListener('click', gucTik);
    kaydiriciKur($('.km-kayd[data-k=ses]'), p => api().ses(p, null));
    kaydiriciKur($('.km-kayd[data-k=isik]'), p => api().parlaklik(p));
    $('.km-sus').onclick = async () => {
      const r = await api().ses(null, !(S.ses?.sessiz));
      if (r) { S.ses = r; sesCiz(true); }
    };
    $('.km-kon').addEventListener('click', async e => {
      const b = e.target.closest('[data-m]');
      if (!b) return;
      b.classList.remove('vur'); void b.offsetWidth; b.classList.add('vur');
      if (!(await api().medya(b.dataset.m))) window.tost?.(t('kumanda.medya_olmadi'), { tur: 'hata' });
      setTimeout(medyaYukle, 450);
    });
  }

  /* ---------- ses / parlaklık kaydırıcıları: sürüklerken seyrek (150 ms), bırakınca tek son istek ---------- */
  const DOKUN = {};  // k → son elle değişim zamanı: yoklama bu süre içinde değeri ezmesin
  function kaydiriciKur(el, gonder) {
    const k = el.dataset.k;
    let son = 0, bekleyen = null, zam = null;
    const yolla = async p => {
      son = performance.now(); bekleyen = null;
      let r = null;
      try { r = await gonder(p); } catch (e) { console.error(e); }
      DOKUN[k] = performance.now();
      if (k === 'ses' && r) { S.ses = r; }
      if (k === 'isik' && r) { PR = r; }
      if (!el.classList.contains('surukle') && bekleyen === null) k === 'ses' ? sesCiz(true) : isikCiz(true);
    };
    const iste = (p, hemen) => {
      kaydGoster(el, p); DOKUN[k] = performance.now();
      clearTimeout(zam);
      if (hemen || performance.now() - son > 150) yolla(p);
      else { bekleyen = p; zam = setTimeout(() => yolla(bekleyen), 150); }
    };
    const oran = e => { const r = el.getBoundingClientRect(); return Math.round(Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * 100); };
    el.addEventListener('pointerdown', e => {
      if (el.getAttribute('aria-disabled') === 'true') return;
      el.setPointerCapture(e.pointerId); el.classList.add('surukle'); iste(oran(e));
      const m = ev => iste(oran(ev));
      el.addEventListener('pointermove', m);
      el.addEventListener('pointerup', ev => { el.removeEventListener('pointermove', m); el.classList.remove('surukle'); iste(oran(ev), true); }, { once: true });
    });
    el.addEventListener('keydown', e => {
      const d = { ArrowRight: 5, ArrowUp: 5, ArrowLeft: -5, ArrowDown: -5, PageUp: 20, PageDown: -20 }[e.key];
      if (d === undefined || el.getAttribute('aria-disabled') === 'true') return;
      e.preventDefault();
      iste(Math.max(0, Math.min(100, (+el.getAttribute('aria-valuenow') || 0) + d)));
    });
  }
  function kaydGoster(el, p) {
    el.style.setProperty('--p', p);
    el.setAttribute('aria-valuenow', p);
    kay($(`[data-k=${el.dataset.k}].km-n`), p);
  }
  const elde = k => performance.now() - (DOKUN[k] || -1e9) < 1500 || $(`.km-kayd[data-k=${k}]`).classList.contains('surukle');
  function sesCiz(zorla) {
    if (!zorla && elde('ses')) return;
    const s = S.ses || {}, el = $('.km-kayd[data-k=ses]'), yok = typeof s.seviye !== 'number';
    $('.km-ses').classList.toggle('yok', yok);
    $('.km-ses').classList.toggle('sus', !!s.sessiz);
    $('.km-sus').setAttribute('aria-pressed', !!s.sessiz);
    $('.km-sus').disabled = yok;
    el.setAttribute('aria-disabled', yok);
    if (yok) { el.style.setProperty('--p', 0); kay($('.km-n[data-k=ses]'), '–'); return; }
    kaydGoster(el, s.seviye);
  }
  let PR = null, prTur = -1;
  async function isikYukle() {
    if (elde('isik')) return;
    try { PR = await api().parlaklik(); } catch (e) { console.error(e); }
    isikCiz();
  }
  function isikCiz(zorla) {
    if (!zorla && elde('isik')) return;
    const el = $('.km-kayd[data-k=isik]'), yok = !PR || typeof PR.seviye !== 'number';
    $('.km-isik').classList.toggle('yok', yok);
    el.setAttribute('aria-disabled', yok);
    if (yok) { el.style.setProperty('--p', 0); kay($('.km-n[data-k=isik]'), PR ? t('kumanda.yok') : '–'); return; }
    kaydGoster(el, PR.seviye);
  }
  const $ = s => K.querySelector(s);

  /* ---------- medya: çalan parça (GET /yerel/medya; eski çekirdekte uç yok → boş durum) ---------- */
  let MD = '';
  async function medyaYukle() {
    let m = null;
    try { m = await api().medya_durum(); } catch (e) { console.error(e); }
    const cal = !!m?.baslik, an = cal ? JSON.stringify([m.baslik, m.sanatci, m.uygulama, !!m.oynuyor]) : '';
    if (an === MD) return;
    MD = an;
    const k = $('.km-md'), o = $('.km-kon .oyn');
    k.classList.toggle('calan', cal);
    $('.km-pa').textContent = cal ? m.baslik : t('kumanda.medya');
    $('.km-pa').title = cal ? m.baslik : '';
    $('.km-sa').textContent = cal ? [m.sanatci, m.uygulama].filter(Boolean).join(' · ') : '';
    o.innerHTML = ic(cal ? (m.oynuyor ? DURAK : OYNA) : OYNAT);
    o.setAttribute('aria-label', cal ? (m.oynuyor ? t('kumanda.duraklat') : t('kumanda.oynat')) : t('kumanda.oynat_duraklat'));
  }

  /* ---------- durum ---------- */
  async function tick() {
    let d;
    try { d = await api().durum(); } catch (e) { console.error(e); return; }
    S = d || { hal: 'kapali' };
    halCiz();
    if (!S.hazir) { prTur = -1; return; }
    sesCiz();
    medyaYukle();
    if (prTur < 0 || tur - prTur >= 5) { prTur = tur; isikYukle(); }
    if (!eylemYuk || tur % 3 === 0) await eylemYukle();
    if ($('.km-kyt').open && tur % 4 === 0) kayitYukle();
    tur++;
  }
  function dongu() {
    clearTimeout(zam); zam = null;
    if (!Helm.gorunur(AD)) return;
    tick().finally(() => { if (Helm.gorunur(AD)) zam = setTimeout(dongu, kodVar || S.hal === 'basliyor' ? 1000 : 2000); });
  }

  function halCiz() {
    const kap = $('.km-kapali'), ana = $('.km'), b = $('#km-esle');
    const hazir = !!S.hazir;
    K.dataset.hal = S.hal;
    b.disabled = !hazir; b.hidden = !hazir;
    if (!hazir) {
      kodVar = false; K.classList.remove('kodlu');
      const m0 = { kapali: [t('kumanda.d_kapali'), '', t('kumanda.baslat')], basliyor: [t('kumanda.d_basliyor'), '', t('kumanda.baslat')], eksik: [t('kumanda.d_eksik'), S.exe || '', ''], hata: [t('kumanda.d_hata'), t('kumanda.cikis_kodu', { n: S.cikis ?? '?' }), t('kumanda.yeniden_dene')] }[S.hal] || [t('kumanda.d_kapali'), '', t('kumanda.baslat')];
      ustYaz(S.hal, `<i class="nokta sonuk"></i><span>${{ kapali: t('kumanda.k_kapali'), basliyor: t('kumanda.k_basliyor'), eksik: t('kumanda.k_eksik'), hata: t('kumanda.k_hata') }[S.hal] || t('kumanda.k_kapali')}</span>`);
      const imza = S.hal + m0[1];
      if (kap.dataset.imza !== imza) {
        kap.dataset.imza = imza;
        kap.innerHTML = `<div class="bosd km-bos" data-hal="${esc(S.hal)}">${CIZ}<b>${esc(m0[0])}</b>${m0[1] ? `<small class="mono">${esc(m0[1])}</small>` : ''}${m0[2] ? `<button class="hapd kir buyuk" id="km-bas" ${S.hal === 'basliyor' ? 'aria-busy="true"' : ''}>${esc(m0[2])}</button>` : ''}</div>`;
        const bb = kap.querySelector('#km-bas');
        if (bb) bb.onclick = async () => {
          S = { hal: 'basliyor' }; halCiz();
          if (!(await api().baslat())) { S = { hal: 'eksik' }; }
          dongu();
        };
      }
      kap.hidden = false; ana.hidden = true; $('.km-ort').hidden = true;
      eylemYuk = false;
      return;
    }
    kap.hidden = true; kap.dataset.imza = '';
    if (ana.hidden) { ana.hidden = false; ana.classList.remove('gir'); void ana.offsetWidth; ana.classList.add('gir'); }
    ustYaz(`canli|${S.ad}|${S.ip}`, `<i class="nokta"></i><span class="km-ad">${esc(S.ad || 'PC')}</span><span>·</span><span class="km-ip">${esc(S.ip || '—')}:8790</span>`);
    kahramanCiz();
    kodCiz();
    cihazCiz();
  }
  function ustYaz(imza, html) {  // başlık alt satırı: yalnız değişince yazılır
    const alt = K.querySelector('.sbas small');
    if (alt.dataset.imza === imza) return;
    alt.dataset.imza = imza; alt.innerHTML = html;
  }

  /* ---------- kahraman: istek/dk + çizgi + sayaçlar (hepsi /yerel/durum ve eylem listesinden) ---------- */
  const IZ = [];  // son 40 yoklamanın uyanma_dk değeri (yalnız sayfa açıkken birikir)
  const SURE = s => { const [n, b] = String(s).split(' '); return s === 'şimdi' ? 0 : (+n || 0) * ({ dk: 60, sa: 3600, 'gün': 86400 }[b] || 1e9); };
  function kahramanCiz() {
    const l = S.cihazlar || [], uy = S.uyanma_dk ?? 0, onceUy = IZ[IZ.length - 1];
    let enson = null;  // en son istek atan cihaz: son = "eylem · süre"
    for (const c of l) {
      const p = String(c.son || '').split(' · ');
      if (p.length < 2) continue;
      const s = SURE(p[p.length - 1]);
      if (!enson || s < enson.s) enson = { s, c, ne: p.slice(0, -1).join(' · '), t: p[p.length - 1] };
    }
    kay($('[data-k=uy]'), uy);
    $('.km-pkad').textContent = enson ? `${enson.c.cihaz} · ${enson.ne}` : l.length ? l[0].cihaz : t('kumanda.esleme_yok');
    $('.km-kb').classList.toggle('bagli', l.length > 0);
    kare('cpu', `${(S.cpu ?? 0).toFixed(1)}%`, Math.min(100, S.cpu ?? 0));
    kare('ram', `${(S.ram_mb ?? 0).toFixed(1)} MB`);
    kare('ms', typeof S.ms === 'number' ? `${S.ms < 10 ? S.ms.toFixed(1) : Math.round(S.ms)} ms` : '—');
    kare('son', enson ? enson.t : '—');
    kare('cih', l.length);
    acikCiz();
    if (IZ.length === 0) for (let i = 0; i < 40; i++) IZ.push(uy);
    else { IZ.push(uy); IZ.shift(); }
    cizgiCiz();
    if (onceUy !== undefined && uy > onceUy && !AZHAREKET.matches) {  // yeni istek: dalga + uçta tek nabız
      const kb = $('.km-kb'); kb.classList.remove('yayin'); void kb.offsetWidth; kb.classList.add('yayin');
    }
  }
  function kare(k, v, p) {
    kay($(`[data-k=${k}]`), v);
    const h = $(`[data-h=${k}]`);
    h.classList.toggle('olcu', p !== undefined);
    if (p !== undefined) h.style.setProperty('--p', `${p}%`);
  }
  function acikCiz() {
    if (!K || !eylemYuk) { kare('acik', '—'); return; }
    const a = E.filter(x => x.acik).length;
    kare('acik', `${a} / ${E.length}`, E.length ? a / E.length * 100 : 0);
  }
  function cizgiCiz() {
    const W = 300, H = 96, mx = Math.max(4, ...IZ) * 1.15;
    const p = IZ.map((y, i) => [i / (IZ.length - 1) * W, H - 6 - y / mx * (H - 16)]);
    let d = `M${p[0][0]} ${p[0][1].toFixed(1)}`;
    for (let i = 1; i < p.length; i++) { const a = p[i - 1], b = p[i], cx = (a[0] + b[0]) / 2; d += `C${cx} ${a[1].toFixed(1)} ${cx} ${b[1].toFixed(1)} ${b[0]} ${b[1].toFixed(1)}`; }
    const son = p[p.length - 1], s = $('.km-spark');
    s.innerHTML = `<defs><linearGradient id="km-sg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="var(--kir)" stop-opacity=".32"/><stop offset="1" stop-color="var(--kir)" stop-opacity="0"/></linearGradient></defs>
      <path class="alan" d="${d}L${W} ${H}L0 ${H}Z"/><path class="cz" d="${d}"/>`;
    $('.km-uc').style.top = `${(son[1] / H * 100).toFixed(2)}%`;  // uç noktası HTML: viewBox gerilince daire basıklaşmasın
  }

  /* ---------- eşleşme kodu ---------- */
  const CEVRE = 2 * Math.PI * 20;
  async function kodUret() {  // telefon eşleşmesi artık uygulama düzeyinde: helm/cihaz.js (QR + onay + izinler)
    window.Helm?.git('ayarlar'); setTimeout(() => document.getElementById('esle')?.click(), 80);
  }
  function kodCiz(yeni) {
    const var_ = !!S.kod && S.kalan > 0, hal = $('.km-hal'), on = $('.km-halka .on');
    if (var_) {
      if (!kodVar) onceki = onceki || (S.cihazlar || []).map(c => c.id);
      kodVar = true;
      K.classList.add('kodlu'); hal.classList.add('kod'); hal.classList.remove('oldu');
      const rb = $('.km-rakam b');
      if (rb.dataset.kod !== S.kod) {  // yeni kod: rakamlar sırayla alttan gelir
        rb.dataset.kod = S.kod;
        rb.innerHTML = [S.kod.slice(0, 3), S.kod.slice(3)].map(g => `<span>${[...g].map((c, i) => `<i style="--i:${i}">${esc(c)}</i>`).join('')}</span>`).join('');
        rb.setAttribute('aria-label', S.kod.split('').join(' '));
      }
      kay($('[data-k=kalan]'), S.kalan);
      on.style.strokeDasharray = CEVRE;
      if (!yeni) on.style.transition = '';
      on.style.strokeDashoffset = CEVRE * (1 - Math.max(0, S.kalan - 1) / 60);
      $('#km-esle span').textContent = t('kumanda.yeni_kod');
      return;
    }
    const rb = $('.km-rakam b');
    if (rb.dataset.kod !== '') {
      rb.dataset.kod = ''; rb.innerHTML = '<span>–––</span><span>–––</span>'; rb.removeAttribute('aria-label');
      on.style.strokeDasharray = CEVRE; on.style.strokeDashoffset = CEVRE; kay($('[data-k=kalan]'), '');
    }
    if (!kodVar) return;
    kodVar = false;
    K.classList.remove('kodlu'); hal.classList.remove('kod');
    $('#km-esle span').textContent = t('kumanda.esle');
    const yeniC = (S.cihazlar || []).find(c => !(onceki || []).includes(c.id));
    onceki = null;
    if (yeniC) {  // eşleşti: kısa onay, sonra sakin duruma
      hal.querySelector('.km-oldu b').textContent = yeniC.cihaz;
      hal.classList.add('oldu');
      setTimeout(() => hal.classList.remove('oldu'), 2600);
      parlat = yeniC.id;
      cihazCiz();
    }
  }

  /* ---------- cihazlar ---------- */
  let parlat = null, kurulu = '';
  function cihazCiz() {
    const l = S.cihazlar || [], kl = $('.km-cl');
    const imza = JSON.stringify(l);
    if (imza === kurulu && !parlat) return;
    const silinecek = kl.querySelector('.km-kal.onay')?.closest('[data-id]')?.dataset.id;
    kurulu = imza;
    if (!l.length) { kl.innerHTML = `<div class="km-yok">${use('phone')}<b>${t('kumanda.esleme_yok')}</b></div>`; return; }
    kl.innerHTML = l.map(c => `<div class="km-c${c.id === parlat ? ' yeni' : ''}" data-id="${esc(c.id)}">${use('phone')}<b>${esc(c.cihaz)}</b>
        <small class="mono">${esc(c.son || '—')}</small>
        <button class="km-kal${c.id === silinecek ? ' onay' : ''}" aria-label="${t('kumanda.kaldir')}">${c.id === silinecek ? t('kumanda.kaldir') : ic(CARPI)}</button></div>`).join('');
    parlat = null;
    kl.querySelectorAll('.km-kal').forEach(b => b.onclick = e => kaldirTik(b, e));
  }
  let silZam = null;
  async function kaldirTik(b) {
    const id = b.closest('[data-id]').dataset.id;
    if (!b.classList.contains('onay')) {  // 1. adım: silahla; 3,5 sn içinde ikinci tık gelmezse geri
      const geri = x => { x.classList.remove('onay'); x.innerHTML = ic(CARPI); };
      K.querySelectorAll('.km-kal.onay').forEach(geri);
      b.classList.add('onay'); b.textContent = t('kumanda.kaldir');
      clearTimeout(silZam); silZam = setTimeout(() => { if (b.isConnected) geri(b); }, 3500);
      return;
    }
    clearTimeout(silZam);
    b.setAttribute('aria-busy', 'true');
    const sat = b.closest('.km-c');
    const ok = await api().kaldir(id);
    if (ok) { sat.classList.add('cik'); setTimeout(() => { S.cihazlar = (S.cihazlar || []).filter(c => c.id !== id); kurulu = ''; cihazCiz(); }, 220); }
    else { b.removeAttribute('aria-busy'); window.tost?.(t('kumanda.kaldirilamadi'), { tur: 'hata' }); }
  }

  /* ---------- eylemler ---------- */
  const ALAN = ['id', 'ad', 'simge', 'exe', 'arg', 'surec', 'telefon'];
  const sade = x => ({ ...Object.fromEntries(ALAN.map(k => [k, String(x[k] ?? '')])), one: !!x.one });
  const bayt = l => new TextEncoder().encode(JSON.stringify({ eylemler: l.map(sade) })).length;
  let suruk = null, duzAcik = false;

  async function eylemYukle() {
    if (suruk) return;
    let r = null;
    try { r = await api().eylemler(); } catch (e) { console.error(e); }
    if (!r) return;
    eylemYuk = true;
    const u = r.eylemler.filter(x => x.tur === 'uygulama'), g = r.eylemler.filter(x => x.tur === 'guc');
    const imza = JSON.stringify([u, g]);
    if (imza === eylemYukle.imza) return;
    eylemYukle.imza = imza;
    E = u; G = g;
    hataGoster(null);  // dosya değişti: eski 400/413 artık geçerli değil
    eylemCiz();
  }
  function olcuCiz(l = E) {
    const n = bayt(l), el = $('#km-bayt');
    el.textContent = `${(n / 1024).toFixed(1)} / 8 KB`;
    el.classList.toggle('dolu', n > SINIR * .85);
  }
  function eylemCiz(hataSira = -1) {
    const izg = $('.km-izg');
    $('#km-esay').textContent = E.length || '';
    izg.innerHTML = E.map((x, i) => `<button class="km-k${x.one ? ' buyuk' : ''}${x.acik ? ' acik' : ''}${i === hataSira ? ' hatali' : ''}" role="listitem" draggable="true" data-id="${esc(x.id)}" aria-label="${esc(x.ad)}${x.acik ? t('kumanda.acik_ek') : ''}">
        <span class="km-ks">${sim(x.simge)}</span><i class="km-nok" aria-hidden="true"></i><b>${esc(x.ad)}</b></button>`).join('')
      + `<button class="km-k km-yeni" aria-label="${t('kumanda.eylem_ekle')}"><span class="km-ks">${ic(ARTI)}</span><b>${t('kumanda.ekle')}</b></button>`;
    // güç: sayaç sürerken yeniden çizme (Vazgeç kaybolmasın)
    if (!$('.km-g.sayiyor')) $('.km-guc').innerHTML = G.map(x => `<button class="km-g" data-id="${esc(x.id)}"${x.id === 'kilitle' ? '' : ' data-sure="1"'}><span class="yuv">${sim(x.simge)}<svg class="sayac" viewBox="0 0 60 60"><circle cx="30" cy="30" r="33"/></svg></span><span class="ga">${esc(x.ad)}</span></button>`).join('');
    olcuCiz();
    acikCiz();
  }

  /* ---------- güç: /yerel/calistir kuru:false. Kilitle/Uyku anında; Yeniden/Kapat'ta tek sayaç Kumanda'nınki (5 sn):
     halka onun "sure"sini gösterir, ikinci tık /yerel/vazgec. Sayfa gizlenirse bekleyen iptal edilir. ---------- */
  const gucBitir = b => { b.classList.remove('sayiyor'); b._a?.cancel(); b._a = null; b.querySelector('.ga').textContent = G.find(x => x.id === b.dataset.id)?.ad || ''; };
  async function vazgec() {
    const b = $('.km-g.sayiyor');
    if (!b) return;
    gucBitir(b);
    let r = null;
    try { r = await api().vazgec(); } catch (er) { console.error(er); }
    if (r?.durum !== 'iptal') window.tost?.(t('kumanda.vazgecilemedi'), { tur: 'hata' });
  }
  async function gucTik(e) {
    const b = e.target.closest('.km-g');
    if (!b || b.getAttribute('aria-busy')) return;
    if (b.classList.contains('sayiyor')) return vazgec();
    if ($('.km-g.sayiyor')) await vazgec();  // başka güç eylemi bekliyorsa önce o iptal
    const ga = b.querySelector('.ga'), ad = G.find(x => x.id === b.dataset.id)?.ad || ga.textContent;
    b.setAttribute('aria-busy', 'true');
    let r = null;
    try { r = await api().calistir(b.dataset.id, false); } catch (er) { console.error(er); }
    b.removeAttribute('aria-busy');
    if (!r || r.durum === 'hata') { window.tost?.(t('kumanda.olmadi', { ad }), { tur: 'hata' }); return; }
    if (r.durum !== 'bekliyor') { b.classList.remove('vur'); void b.offsetWidth; b.classList.add('vur'); return; }
    b.classList.add('sayiyor'); ga.textContent = t('kumanda.vazgec');
    const a = b._a = b.querySelector('.sayac circle').animate([{ strokeDashoffset: 207.4 }, { strokeDashoffset: 0 }], { duration: (r.sure || 5) * 1000, easing: 'linear', fill: 'forwards' });
    try { await a.finished; } catch { return; }  // vazgeçildi
    if (b._a === a) gucBitir(b);
  }
  function hataGoster(r, yer, l = E) {  // satır içi hata: mürekkep + çarpı + kesik çerçeve (kırmızı yalnız canlı)
    const el = yer || $('.km-hata');
    if (!r) { el.hidden = true; el.innerHTML = ''; return; }
    const m = r.hata === 'buyuk' ? [t('kumanda.sinir_asildi'), t('kumanda.kb_bayt', { kb: ((r.bayt || 0) / 1024).toFixed(1), n: r.sinir || SINIR })]
      : r.hata === 'gecersiz' ? [t('kumanda.gecersiz_eylem'), l[r.sira]?.ad || t('kumanda.sira', { n: r.sira + 1 })]
          : r.hata === 'alan' ? [t('kumanda.alan_hata'), ''] : r.hata === 'bulunamadi' ? [t('kumanda.eylem_yok'), '']
        : r.hata === 'kapali' ? [t('kumanda.yanit_yok'), ''] : r.hata === 'yedek' ? [t('kumanda.yedek_yok'), 'eylemler.txt.yedek'] : [t('kumanda.kaydedilemedi'), String(r.hata || '')];
    el.innerHTML = `${ic(CARPI)}<div><b>${esc(m[0])}</b>${m[1] ? `<small>${esc(m[1])}</small>` : ''}</div>`;
    el.hidden = false;
    el.classList.remove('sars'); void el.offsetWidth; el.classList.add('sars');
  }
  async function yaz(l) {  // tüm liste → dosya → geri oku
    const r = await api().eylemler_yaz(l.map(sade));
    if (r?.durum === 'tamam') { hataGoster(null); eylemYukle.imza = ''; await eylemYukle(); return r; }
    return r || { hata: 'kapali' };
  }

  /* sürükle bırak (FLIP ile kayarak yer değiştirir) + Alt+ok ile klavye */
  function flip(izg, f) {
    const kl = [...izg.querySelectorAll('.km-k')], once = new Map(kl.map(k => [k, k.getBoundingClientRect()]));
    f();
    if (AZHAREKET.matches) return;
    for (const k of kl) {
      const a = once.get(k), b = k.getBoundingClientRect(), dx = a.left - b.left, dy = a.top - b.top;
      if (!dx && !dy) continue;
      k.style.transition = 'none'; k.style.transform = `translate(${dx}px,${dy}px)`;
      requestAnimationFrame(() => { k.style.transition = ''; k.style.transform = ''; });
    }
  }
  const sira = izg => [...izg.querySelectorAll('.km-k[data-id]')].map(k => k.dataset.id);
  async function siraKaydet(izg, eski) {
    const yeni = sira(izg);
    if (yeni.join() === eski.join()) return;
    const by = Object.fromEntries(E.map(x => [x.id, x])), l = yeni.map(id => by[id]);
    E = l; olcuCiz();
    const r = await yaz(l);
    if (r.hata) {
      eylemYukle.imza = ''; await eylemYukle();
      hataGoster(r, null, l);
      if (r.hata === 'gecersiz') izg.querySelectorAll('.km-k[data-id]')[r.sira]?.classList.add('hatali');
    }
  }
  function izgaraOlaylari(izg) {
    let eski = [], son = 0;
    izg.addEventListener('click', e => {
      const k = e.target.closest('.km-k');
      if (!k) return;
      duzenle(k.classList.contains('km-yeni') ? null : E.find(x => x.id === k.dataset.id));
    });
    izg.addEventListener('dragstart', e => {
      const k = e.target.closest('.km-k[data-id]');
      if (!k) return e.preventDefault();
      suruk = k; eski = sira(izg);
      e.dataTransfer.effectAllowed = 'move';
      e.dataTransfer.setData('text/plain', k.dataset.id);
      requestAnimationFrame(() => k.classList.add('tut'));
    });
    izg.addEventListener('dragover', e => {
      if (!suruk) return;
      e.preventDefault();
      const h = e.target.closest('.km-k');
      if (!h || h === suruk || performance.now() - son < 160) return;
      const r = h.getBoundingClientRect(), once = h.classList.contains('km-yeni') || e.clientX < r.left + r.width / 2;
      const hedef = once ? h : h.nextElementSibling;
      if (hedef === suruk || hedef === suruk.nextElementSibling) return;
      son = performance.now();
      flip(izg, () => izg.insertBefore(suruk, hedef));
    });
    izg.addEventListener('drop', e => e.preventDefault());
    izg.addEventListener('dragend', () => {
      if (!suruk) return;
      suruk.classList.remove('tut'); suruk = null;
      siraKaydet(izg, eski);
    });
    izg.addEventListener('keydown', e => {
      const k = e.target.closest('.km-k[data-id]');
      if (!k || !e.altKey || !['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(e.key)) return;
      e.preventDefault();
      const ileri = e.key === 'ArrowRight' || e.key === 'ArrowDown', es = sira(izg);
      const hedef = ileri ? k.nextElementSibling?.nextElementSibling : k.previousElementSibling;
      if (ileri && !k.nextElementSibling?.dataset.id) return;
      if (!ileri && !hedef) return;
      flip(izg, () => izg.insertBefore(k, ileri ? (hedef || izg.querySelector('.km-yeni')) : hedef));
      k.focus();
      siraKaydet(izg, es);
    });
  }

  /* ---------- düzenleyici (sayfa içinde sayfa) ---------- */
  const SLUG = { ç: 'c', ğ: 'g', ı: 'i', İ: 'i', ö: 'o', ş: 's', ü: 'u' };
  function yeniId(ad) {
    let s = ad.toLowerCase().replace(/[çğıİöşü]/g, c => SLUG[c]).replace(/[^a-z0-9]/g, '').slice(0, 16) || 'eylem';
    const var_ = new Set([...E.map(x => x.id), ...GUC]);
    let id = s, i = 2;
    while (var_.has(id)) id = s + i++;
    return id;
  }
  const BOZUK = /[|\u0000-\u001f\u007f]/;
  function duzenle(x) {
    const ort = $('.km-ort'), yeni = !x;
    const T = sade(x || { id: '', ad: '', simge: 'app', exe: '', arg: '', surec: '', one: false });
    const ilk = JSON.stringify(T);
    duzAcik = true;
    ort.innerHTML = `<div class="km-duz" role="dialog" aria-modal="true" aria-label="${yeni ? t('kumanda.yeni_eylem') : esc(T.ad)}">
      <div class="km-db">
        <span class="km-ks buyuk" id="km-dsim">${sim(T.simge)}</span>
        <input class="km-dad" id="km-ad" placeholder="${t('kumanda.ad')}" maxlength="40" value="${esc(T.ad)}" spellcheck="false" autocomplete="off">
        <button class="hapd yuv" id="km-dx" aria-label="${t('kumanda.kapat')}">${ic(CARPI)}</button>
      </div>
      <div class="km-ds" role="radiogroup" aria-label="${t('kumanda.simge')}">${SECIM.map(s => `<button role="radio" data-s="${s}" aria-checked="${s === T.simge}" aria-label="${s}">${sim(s)}</button>`).join('')}</div>
      <label class="km-al"><em>${t('kumanda.uygulama')}</em><div class="km-yol"><input class="alan mono" id="km-exe" value="${esc(T.exe)}" spellcheck="false" autocomplete="off"><button class="hapd" id="km-sec">${use('folder')}${t('kumanda.sec')}</button></div></label>
      <div class="km-iki">
        <label class="km-al"><em>${t('kumanda.arguman')}</em><input class="alan mono" id="km-arg" value="${esc(T.arg)}" spellcheck="false" autocomplete="off"></label>
        <label class="km-al"><em>${t('kumanda.surec')}</em><input class="alan mono" id="km-surec" value="${esc(T.surec)}" spellcheck="false" autocomplete="off"></label>
      </div>
      <button class="km-buy" id="km-one" role="switch" aria-checked="${esc(!!T.one)}">${ic('<rect x="3" y="4.5" width="11" height="15" rx="2.5"/><rect x="16" y="4.5" width="5" height="6.5" rx="1.6"/><rect x="16" y="13" width="5" height="6.5" rx="1.6"/>')}<b>${t('kumanda.buyuk_kart')}</b><span class="km-sw"></span></button>
      <div class="km-dn" hidden></div>
      <div class="km-hata" hidden></div>
      <div class="km-dalt">
        ${yeni ? '' : `<button class="hapd" id="km-sil">${use('trash')}<span>${t('kumanda.sil')}</span></button>`}
        <span class="sp"></span>
        <button class="hapd" id="km-dene">${ic('<path d="M7 5v14l12-7z"/>')}${t('kumanda.dene')}</button>
        <button class="hapd kir" id="km-kay">${t('kumanda.kaydet')}</button>
      </div></div>`;
    ort.hidden = false;
    const q = s => ort.querySelector(s), dn = q('.km-dn'), hata = q('.km-hata');
    const kirli = () => JSON.stringify(T) !== ilk || yeni;
    const kapa = () => { duzAcik = false; ort.classList.add('cik'); setTimeout(() => { ort.hidden = true; ort.classList.remove('cik'); ort.innerHTML = ''; }, 180); };
    const bag = (id, k) => q(id).addEventListener('input', e => { T[k] = e.target.value; e.target.classList.remove('hatali'); dn.hidden = true; });
    bag('#km-ad', 'ad'); bag('#km-exe', 'exe'); bag('#km-arg', 'arg'); bag('#km-surec', 'surec');
    q('#km-dx').onclick = kapa;
    ort.onclick = e => { if (e.target === ort) kapa(); };
    ort.onkeydown = e => { if (e.key === 'Escape') { e.stopPropagation(); kapa(); } if (e.key === 'Enter' && e.ctrlKey) q('#km-kay').click(); };
    q('.km-ds').onclick = e => {
      const b = e.target.closest('[data-s]'); if (!b) return;
      T.simge = b.dataset.s;
      q('.km-ds').querySelectorAll('[data-s]').forEach(x => x.setAttribute('aria-checked', x === b));
      q('#km-dsim').innerHTML = sim(T.simge);
      q('#km-dsim').classList.remove('vur'); void q('#km-dsim').offsetWidth; q('#km-dsim').classList.add('vur');
    };
    q('#km-one').onclick = () => { T.one = !T.one; q('#km-one').setAttribute('aria-checked', T.one); };
    q('#km-sec').onclick = async () => {
      const b = q('#km-sec'); b.setAttribute('aria-busy', 'true');
      let r = null;
      try { r = await api().exe_sec(); } catch (e) { console.error(e); }
      b.removeAttribute('aria-busy');
      if (!r) return;
      const eskiSurec = T.exe.split(/[\\/]/).pop();
      T.exe = r.exe; q('#km-exe').value = r.exe; q('#km-exe').classList.remove('hatali');
      if (!T.surec || T.surec === eskiSurec) { T.surec = r.surec; q('#km-surec').value = r.surec; }
      if (!T.ad.trim()) { T.ad = r.ad; q('#km-ad').value = r.ad; }
      dn.hidden = true;
    };
    function dogrula() {
      let ok = true;
      for (const [k, id] of [['ad', '#km-ad'], ['exe', '#km-exe'], ['arg', '#km-arg'], ['surec', '#km-surec']]) {
        T[k] = T[k].trim();
        const kotu = (k === 'ad' || k === 'exe') && !T[k] || BOZUK.test(T[k]);
        q(id).classList.toggle('hatali', kotu);
        if (kotu) ok = false;
      }
      if (!ok) hataGoster({ hata: 'alan' }, hata);
      return ok;
    }
    async function kaydet() {
      if (!dogrula()) return false;
      if (!T.id) T.id = yeniId(T.ad);
      const l = yeni && !E.some(e => e.id === T.id) ? [...E.map(sade), sade(T)] : E.map(e => e.id === T.id ? sade(T) : sade(e));
      const r = await yaz(l);
      if (r.hata) {
        hataGoster(r, hata, l);
        if (yeni) T.id = '';
        olcuCiz(l);
        return false;
      }
      hataGoster(null, hata);
      return true;
    }
    q('#km-kay').onclick = async () => {
      const b = q('#km-kay'); b.setAttribute('aria-busy', 'true');
      const ok = await kaydet(); b.removeAttribute('aria-busy');
      if (ok) kapa();
    };
    q('#km-dene').onclick = async () => {
      const b = q('#km-dene');
      b.setAttribute('aria-busy', 'true');
      if (kirli() && !(await kaydet())) { b.removeAttribute('aria-busy'); return; }
      const r = await api().calistir(T.id, true);
      b.removeAttribute('aria-busy');
      if (r.durum !== 'kuru') { hataGoster({ hata: r.neden || 'bulunamadi' }, hata); return; }
      dn.innerHTML = `<div class="km-dy">${ic(OK)}<div><b class="mono">${esc(r.exe)}</b>${r.arg ? `<small class="mono">${esc(r.arg)}</small>` : ''}</div></div>
        <div class="km-dd"><span class="${r.var ? 'on' : 'yok'}">${ic(r.var ? TIK : CARPI)}${r.var ? t('kumanda.dosya_var') : t('kumanda.dosya_yok')}</span><span class="${r.acik ? 'on' : ''}"><i></i>${r.acik ? t('kumanda.acik') : t('kumanda.kapali')}</span>
        <button class="hapd" id="km-calis" ${r.var ? '' : 'disabled'}>${r.acik ? t('kumanda.one_getir') : t('kumanda.calistir')}</button></div>`;
      dn.hidden = false;
      q('#km-calis').onclick = async () => {
        const c = q('#km-calis'); c.setAttribute('aria-busy', 'true');
        const s = await api().calistir(T.id, false);
        c.removeAttribute('aria-busy');
        const m = { basladi: t('kumanda.basladi'), zaten: t('kumanda.one_geldi') }[s.durum];
        if (m) { c.classList.add('tamam'); c.innerHTML = `${ic(TIK)}${m}`; c.disabled = true; setTimeout(() => Helm.gorunur(AD) && eylemYukle(), 800); }
        else hataGoster({ hata: s.neden || s.durum }, hata);
      };
    };
    const sil = q('#km-sil');
    if (sil) sil.onclick = async () => {
      if (!sil.classList.contains('onay')) { sil.classList.add('onay'); sil.querySelector('span').innerHTML = t('kumanda.evet_sil'); setTimeout(() => { if (sil.isConnected) { sil.classList.remove('onay'); sil.querySelector('span').textContent = t('kumanda.sil'); } }, 3500); return; }
      sil.setAttribute('aria-busy', 'true');
      const r = await yaz(E.filter(e => e.id !== T.id).map(sade));
      sil.removeAttribute('aria-busy');
      if (r.hata) hataGoster(r, hata); else kapa();
    };
    requestAnimationFrame(() => q('#km-ad').focus());
  }

  /* ---------- kayıt ---------- */
  async function kayitYukle() {
    let r = null;
    try { r = await api().kayit(); } catch (e) { console.error(e); }
    const kl = $('.km-kl');
    if (!r) return;
    const bugun = new Date().toISOString().slice(0, 10);
    const l = (r.satirlar || []).slice(-60).reverse().map(s => s.split(' | '));
    const imza = JSON.stringify(l);
    if (kl.dataset.imza === imza) return;
    kl.dataset.imza = imza;
    const ad = Object.fromEntries([...E, ...G].map(x => [x.id, x.ad]));
    kl.innerHTML = l.length ? l.map(([z, ne, kim, ek]) => {
      const [g, s] = String(z).split(' '), [id, ...son] = String(ne || '').split(' · ');
      ne = [ad[id] || id, ...son].join(' · ');
      return `<div class="km-ks2"><time>${esc(g === bugun ? s : `${g.slice(8, 10)}.${g.slice(5, 7)} ${s?.slice(0, 5) || ''}`)}</time><b>${esc(ne)}</b><span>${esc(kim || '')}</span>${ek ? `<em>${esc(ek)}</em>` : ''}</div>`;
    }).join('') : `<div class="km-yok">${ic('<path d="M4 6h16M4 11h16M4 16h10"/>')}<b>${t('kumanda.bos')}</b></div>`;
  }

  Helm.sayfa(AD, {
    baslat(kok) { iskelet(kok); },
    gorunur(acik) {
      if (acik) dongu();
      else { clearTimeout(zam); zam = null; if ($('.km-g.sayiyor')) vazgec(); }  // gizlenince yeniden başlat/kapat gitmesin
    },
  });
})();
