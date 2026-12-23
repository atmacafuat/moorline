/* Ses sayfası (eski adı Conch; telefon sesi PC'de). Arka uç: masaustu/src/sayfalar.rs → Helm.api('ses').<metot>(). Kabuk sözleşmesi: helm/kabuk.js başı.
   Düzen (tasarım v3): solda kabuk kartı (kabuk + halkalar + dalga + durum çipi) ve Bluetooth'ta şimdi çalan + cihazlar;
   sağda iki yol kartı (Yayın / Bluetooth) ve Seviye kartı (seviye, denge, yayın tamponu + ölçüm, kısayollar).
   Hareket (data-an): bagliyor → kabuktan dışa halka; bagli → öz yanar; akiyor → dalga (yalnız yayın paketleri artarken,
   genlik paket hızı × tampon doluluğu × çıkış seviyesi; veri yoksa düz çizgi, rAF durur); kopuk → halka bir kez toplanır.
   Görünmezken çağrı ve kare yok; görünürken Ses açıksa saniyede 1 yoklama. */
(() => {
  const AD = 'ses';
  const AZ = matchMedia('(prefers-reduced-motion: reduce)');
  const SV = (d, c = 'ic') => `<svg class="${c}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg>`;
  // Conch kabuğu: kabuk.js ray simgesi ve iOS ConchKabuk ile aynı çizim (24 ızgara, öz 13.42/13.96)
  const KABUK = 'M14.79 13.96A1.37 1.37 0 0 0 12.05 13.96A2.28 2.28 0 0 0 16.61 13.96A3.76 3.76 0 0 0 9.09 13.96A6.16 6.16 0 0 0 21.4 13.96A10.07 10.07 0 0 0 2.6 8.92L8.08 11.19';
  const BT = '<path d="M7 7.5l10 9-5 4.5v-18l5 4.5-10 9"/>';
  const YAYIN = '<circle cx="12" cy="12" r="2"/><path d="M8.2 8.2a5.4 5.4 0 0 0 0 7.6M15.8 8.2a5.4 5.4 0 0 1 0 7.6M5.4 5.4a9.3 9.3 0 0 0 0 13.2M18.6 5.4a9.3 9.3 0 0 1 0 13.2"/>';
  const I = {
    guc: SV('<path d="M12 3.5v8"/><path d="M6.6 6.8a7.5 7.5 0 1 0 10.8 0"/>'),
    bt: SV(BT), yayin: SV(YAYIN),
    ses: SV('<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/><path d="M15.5 9a4.2 4.2 0 0 1 0 6M18 6.5a7.8 7.8 0 0 1 0 11"/>'),
    sus: SV('<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/><path d="M16 9.5l5 5M21 9.5l-5 5"/>'),
    tel: SV('<rect x="7" y="2.5" width="10" height="19" rx="2.6"/><path d="M11 18.5h2"/>'),
    // kendiliğinden bağlan: mıknatıs (yenile okları ile karışmasın)
    oto: SV('<path d="M6 3.5h4v8a2 2 0 0 0 4 0v-8h4v8a6 6 0 0 1-12 0z"/><path d="M6 7.5h4M14 7.5h4"/>'),
    medyatus: SV('<rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M8 9.5v5l4-2.5zM14.5 9.5v5M16.5 9.5v5"/>'),
    geri: SV('<path d="M17.5 6v12l-8.5-6z"/><path d="M6.5 6v12"/>'),
    gec: SV('<path d="M6.5 6v12l8.5-6z"/><path d="M17.5 6v12"/>'),
    oynat: SV('<path d="M8 5.5v13l10.5-6.5z"/>'),
    durdur: SV('<path d="M8.5 5.5v13M15.5 5.5v13"/>'),
    nota: SV('<path d="M9 18V5.5l10-2v12.5"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/>'),
    degis: SV('<path d="M4 8h13l-3-3M20 16H7l3 3"/>'),
    kes: SV('<path d="M6 6l12 12M18 6L6 18"/>'),
    esle: SV('<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>', 'ic esle'),
    klavye: SV('<rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6 10h.01M9.5 10h.01M13 10h.01M16.5 10h.01M8 14h8"/>'),
  };
  const SAHNE = `<svg class="cn-kab" viewBox="-8 -8 40 40" aria-hidden="true">
      <g class="hl-g"><circle class="hl" cx="13.42" cy="13.96" r="8"/><circle class="hl" cx="13.42" cy="13.96" r="8"/><circle class="hl" cx="13.42" cy="13.96" r="8"/></g>
      <path class="kab" d="${KABUK}"/><circle class="oz" cx="13.42" cy="13.96" r="1.05"/></svg>`;
  const esc = s => String(s ?? '').replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  const sakla = (k, v) => { try { v === undefined ? (v = localStorage.getItem(k)) : localStorage.setItem(k, v); } catch { v = null; } return v; };
  let kok, $, $$, gor = false, zam = null, d = null, surukle = false, an = '', topla = 0, kapakNo = 0;
  const TUS = { ctrl: 'Ctrl', alt: 'Alt', shift: 'Shift', win: 'Win' };
  const modKbd = m => (m || 'ctrl+alt').split('+').map(x => `<kbd>${TUS[x] || esc(x)}</kbd>`).join('');
  let pk = { n: 0, t: 0, max: 1, a: 0 };   // paket sayacı → akış oranı (yalnız yayın)
  const api = () => Helm.api(AD);

  function kur(k) {
    kok = k; $ = s => kok.querySelector(s); $$ = s => [...kok.querySelectorAll(s)];
    kok.querySelector('.sarac').innerHTML = `<button class="hapd buyuk cn-guc" aria-pressed="false"></button>`;
    kok.querySelector('.govde').innerHTML = `<div class="cn" data-yol="kapali" data-an="kapali">
      <div class="cn-sut">
        <section class="kutu cn-sahne" data-g>
          ${SAHNE}
          <canvas class="cn-dalga" aria-hidden="true"></canvas>
          <span class="cip" data-d="kapali" role="status"><i></i><span class="ct"></span></span>
          <button class="btn kucuk net" data-url="https://dotnet.microsoft.com/download/dotnet/10.0" hidden>${t('ekran.net_indir')}</button>
        </section>
        <section class="kutu cn-bt" data-g>
          <div class="cn-calan" hidden><span class="kapak">${I.nota}<img alt=""></span><span class="metin"><span class="m1"></span><span class="m2"></span></span>
            <span class="dug"><button class="yd" data-m="geri" aria-label="${t('ses.onceki')}" title="${t('ses.onceki')}">${I.geri}</button><button class="yd ana" data-m="oynat" aria-label="${t('ses.oynat_durdur')}" title="${t('ses.oynat_durdur')}">${I.oynat}</button><button class="yd" data-m="gec" aria-label="${t('ses.sonraki')}" title="${t('ses.sonraki')}">${I.gec}</button></span></div>
          <div class="grup liste"></div>
          <div class="cn-anh"><span class="anahtar" title="${t('ses.medya_tuslari')}">${I.medyatus}<button class="anh" role="switch" data-sw="medya_tus" aria-label="${t('ses.medya_tuslari')}"></button></span>
            <span class="anahtar" title="${t('ses.oto_baglan')}">${I.oto}<button class="anh" role="switch" data-sw="oto" aria-label="${t('ses.oto_baglan')}"></button></span></div>
        </section>
      </div>
      <div class="cn-sut">
        <div class="cn-yollar" role="radiogroup" aria-label="${t('ses.yol')}">
          <button class="cn-yol" data-v="yayin" role="radio">${I.yayin}<b>${t('ses.yayin')}</b><small data-alt="yayin"></small></button>
          <button class="cn-yol" data-v="bt" role="radio">${I.bt}<b>Bluetooth</b><small data-alt="bt"></small></button>
        </div>
        <section class="kutu cn-ses" data-g>
          <div class="cn-val"><span>${t('ses.seviye')}</span><b class="svd"></b></div>
          <div class="cn-sv"><i class="dol"></i><input class="sv" type="range" min="0" max="100" step="1" aria-label="${t('ses.seviye')}"><button class="sus" aria-label="${t('ses.sessiz')}" title="${t('ses.sessiz')}">${I.ses}</button></div>
          <div class="sat dgs"><b class="lr">L</b><input class="dg" type="range" min="-100" max="100" step="5" aria-label="${t('ses.denge')}" title="${t('ses.denge')}"><b class="lr">R</b><span class="dgd"></span></div>
          <div class="cn-yayin">
            <div class="sat"><span class="cn-et">${t('ses.tampon')}</span><span class="seg kucuk" data-a="tampon"><button data-v="20">20 ms</button><button data-v="40">40 ms</button><button data-v="80">80 ms</button></span></div>
            <div class="olcu"><span>${t('ses.tampon')} <b class="o-t">–</b></span><span>${t('ses.gecikme')} <b class="o-g">–</b></span><span>${t('ses.dusen')} <b class="o-d">–</b></span><span>${t('ses.bosalma')} <b class="o-b">–</b></span></div>
          </div>
          <div class="sat kis"><span class="ikon" title="${t('ses.kisayollar')}">${I.klavye}</span><span class="tuslar"><span class="mod"></span><i class="ara"></i><kbd data-k="sessiz">M</kbd><kbd data-k="artir">↑</kbd><kbd data-k="azalt">↓</kbd>
            <button class="oneri" hidden></button></span>
            <button class="anh" role="switch" data-sw="kisayol" aria-label="${t('ses.kisayollar')}" title="${t('ses.kisayollar')}"></button></div>
        </section>
      </div>
    </div>`;
    $('.cn-guc').onclick = () => { const y = d?.ayar?.yol; gonder(() => api().yol(y && y !== 'kapali' ? 'kapali' : sakla('conch-son') || 'yayin')); };
    $$('.cn-yol').forEach(b => b.onclick = () => { if (d?.ayar?.yol !== b.dataset.v) gonder(() => api().yol(b.dataset.v)); });
    Helm.seg($('[data-a=tampon]'), v => gonder(() => api().ayar({ tampon: +v })));
    $('.sus').onclick = () => gonder(() => api().ayar({ sessiz: !d?.ayar?.sessiz }));
    const sv = $('.sv'), dg = $('.dg');
    sv.oninput = () => { $('.svd').textContent = sv.value; svDol(sv.value); surukle = true; };
    sv.onchange = () => { surukle = false; gonder(() => api().ayar({ seviye: sv.value / 100, sessiz: false })); };
    dg.oninput = () => { $('.dgd').textContent = dengeYaz(dg.value / 100); surukle = true; };
    dg.onchange = () => { surukle = false; gonder(() => api().ayar({ denge: dg.value / 100 })); };
    dg.ondblclick = () => { dg.value = 0; dg.onchange(); };
    $$('[data-sw]').forEach(b => b.onclick = () => gonder(() => api().ayar({ [b.dataset.sw]: !b.classList.contains('on') })));
    $('.oneri').onclick = () => gonder(() => api().ayar({ kisayol_mod: $('.oneri').dataset.v }));
    $$('.cn-calan [data-m]').forEach(b => b.onclick = () => gonder(() => api().medya(b.dataset.m)));
    $('.liste').onclick = e => {
      const r = e.target.closest('[data-id]'); if (!r) return;
      gonder(() => e.target.closest('.kes') ? api().bt_kes() : api().bt_baglan(r.dataset.id));
    };
    W.cv = $('.cn-dalga'); W.cx = W.cv.getContext('2d');
    new ResizeObserver(() => { olc(); if (!W.id) cizDalga(); }).observe(W.cv);
  }

  const svDol = v => { const e = $('.cn-sv'); e.style.setProperty('--v', v); e.classList.toggle('az', v < 14); };
  const dengeYaz = b => Math.abs(b) < .01 ? '' : (b < 0 ? 'L ' : 'R ') + Math.round(Math.abs(b) * 100);
  const HATA = { bicim: t('ses.h_bicim'), cikis: t('ses.h_cikis'), cihaz_yok: t('ses.h_cihaz_yok') };  // ses.exe hata kodları ("kod: ayrıntı")
  const hataOf = h => HATA[h.split(':')[0]] || t('ses.hata');
  function cip(x) {
    const s = x.s || {}, y = x.ayar.yol;
    if (x.net_yok) return ['hata', t('ekran.net_gerek')];
    if (x.eksik) return ['hata', t('ses.exe_yok')];
    if (x.hata && !x.surec) return ['hata', x.hata];
    if (y === 'kapali') return ['kapali', t('ses.kapali')];
    if (!x.surec || !s.tur) return ['bekliyor', '…'];
    if (y === 'bt') {
      const b = s.bt || {}, ad = b.ad || '';
      return b.asama === 'bagli' ? ['bagli', ad || t('ses.bagli')] : b.asama === 'hata' ? ['hata', hataOf(b.hata || '')] : b.asama === 'bekliyor' ? ['bekliyor', ad || t('ses.bekliyor')] : ['kapali', '—'];
    }
    const a = s.yayin || {};
    if (a.link) return ['bagli', `USB · ${Math.round(a.gecikme_ms)} ms`];
    return a.hata ? ['hata', hataOf(a.hata)] : ['bekliyor', t('ses.bekliyor')];
  }

  // akış oranı: paket sayacının artış hızı, görülen en yüksek hıza göre (0..1). Yalnız ≥0,4 sn aralıkla güncellenir.
  function akis(y) {
    const t = performance.now(), n = y.link ? y.paket ?? 0 : 0;
    if (!y.link) { pk = { n: 0, t: 0, max: pk.max, a: 0 }; return 0; }
    if (pk.t && t - pk.t >= 400) {
      const r = Math.max(0, n - pk.n) / ((t - pk.t) / 1000);
      pk.max = Math.max(r, pk.max * .98, 1); pk.a = r > 0 ? Math.min(1, r / pk.max) : 0;
      pk.n = n; pk.t = t;
    } else if (!pk.t) { pk.n = n; pk.t = t; }
    return pk.a;
  }

  // canlı adacık: bağlıyken (başka sayfadayken) simge + "Canlı"; açınca şimdi çalan ya da bağlantı satırı, tek düğme Durdur
  function adaYaz(x) {
    if (!x?.ayar) return;
    const [dd, mt] = cip(x), m = x.s?.medya || {};
    if (x.ayar.yol === 'kapali' || dd !== 'bagli') return Helm.ada(AD, null);
    const cal = m.destek && m.baslik;
    Helm.ada(AD, { sayfa: AD, ikon: 'ses', deger: t('ses.canli'), baslik: cal ? m.baslik : t('kabuk.ses'), alt: cal ? m.sanatci || mt : mt,
      dugme: { ad: t('ekran.durdur'), f: async () => { const r = await api()?.yol('kapali'); d = r || d; if (r && kok) ciz(r); else adaYaz(r); } } });
  }

  function ciz(x) {
    d = x;
    adaYaz(x);
    const a = x.ayar, s = x.s || {}, cn = $('.cn'), y = s.yayin || {}, b = s.bt || {};
    cn.dataset.yol = a.yol;
    if (a.yol !== 'kapali') sakla('conch-son', a.yol);
    $$('.cn-yol').forEach(e => { const on = e.dataset.v === a.yol; e.classList.toggle('on', on); e.setAttribute('aria-checked', on); });
    const g = $('.cn-guc'), acik = a.yol !== 'kapali';
    if (g.dataset.on !== String(acik)) { g.dataset.on = acik; g.innerHTML = acik ? I.guc + t('ekran.durdur') : `<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="${KABUK}"/></svg>` + t('kumanda.baslat'); }
    g.classList.toggle('on', acik); g.setAttribute('aria-pressed', acik);
    $('[data-a=tampon]')._sec?.(String(a.tampon));
    const [dd, mt] = cip(x), c = $('.cip');
    $('.net').hidden = !x.net_yok;
    c.dataset.d = dd; c.querySelector('.ct').textContent = mt; c.title = mt;
    const yolAd = { kapali: t('ses.kapali'), bt: 'Bluetooth', yayin: t('ses.yayin') }[a.yol] || '';
    kok.querySelector('.sbas small').innerHTML = `<i class="nokta ${dd === 'bagli' ? '' : dd === 'hata' || a.yol === 'kapali' ? 'o' : 'sonuk'}"></i>${esc(a.yol === 'kapali' || dd === 'kapali' ? yolAd : `${yolAd} · ${mt}`)}`;
    // hareket durumu
    const ak = a.yol === 'yayin' && dd === 'bagli' ? akis(y) : akis({});
    const yeni = a.yol === 'kapali' ? 'kapali' : dd === 'bekliyor' ? 'bagliyor' : dd === 'hata' ? 'hata' : ak > 0 ? 'akiyor' : 'bagli';
    if ((an === 'bagli' || an === 'akiyor') && (yeni === 'bagliyor' || yeni === 'hata')) kopuk();
    an = yeni; cn.dataset.an = yeni;
    dalgaHedef(yeni === 'akiyor' ? ak * (.3 + .7 * Math.min(1, (y.tampon_ms || 0) / (y.hedef_ms || a.tampon || 40))) * (a.sessiz ? 0 : Math.sqrt(a.seviye)) : 0);
    // yol kartlarının alt satırı
    const nb = (b.cihazlar || []).length;
    const nbs = nb || (b.asama ? 0 : +sakla('conch-bt') || 0);   // kapalıyken liste gelmez: son bilinen sayı
    if (nb) sakla('conch-bt', nb);
    $('[data-alt=bt]').innerHTML = b.asama === 'bagli' && b.ad ? esc(b.ad) : nbs ? t(nbs === 1 ? 'ses.n_cihaz_1' : 'ses.n_cihaz', { n: nbs }) : I.esle;
    $('[data-alt=yayin]').textContent = y.link ? `USB · ${Math.round(y.gecikme_ms)} ms` : 'USB';
    // ses
    const sus = $('.sus');
    sus.innerHTML = a.sessiz ? I.sus : I.ses; sus.classList.toggle('on', !!a.sessiz); sus.setAttribute('aria-pressed', !!a.sessiz);
    if (!surukle) {
      $('.sv').value = Math.round(a.seviye * 100); $('.svd').textContent = Math.round(a.seviye * 100); svDol(a.sessiz ? 0 : Math.round(a.seviye * 100));
      $('.dg').value = Math.round(a.denge * 100); $('.dgd').textContent = dengeYaz(a.denge);
    }
    // BT'de oturum bizde değilse (Windows sesi başka süreçte çalıyor) seviye/denge etkisiz: kapalı göster
    const etkisiz = a.yol === 'bt' && b.asama === 'bagli' && !b.ses_oturum;
    $('.cn-ses').classList.toggle('etkisiz', etkisiz);
    $$('.cn-ses input,.cn-ses .sus').forEach(e => e.disabled = etkisiz);
    $$('[data-sw]').forEach(e => { const on = !!a[e.dataset.sw]; e.classList.toggle('on', on); e.setAttribute('aria-checked', on); });
    const k = s.kisayol || {};
    const mod = k.mod || a.kisayol_mod || 'ctrl+alt', mk = $('.tuslar .mod');
    if (mk.dataset.v !== mod) { mk.dataset.v = mod; mk.innerHTML = modKbd(mod); }
    $$('.tuslar kbd[data-k]').forEach(e => { const z = !!(k.acik && k[e.dataset.k] === false); e.classList.toggle('cakisma', z); e.title = z ? t('ses.baska_uygulama') : ''; });
    const on = $('.oneri'), ov = k.acik && k.oneri ? k.oneri : '';
    on.hidden = !ov;
    if (ov && on.dataset.v !== ov) { on.dataset.v = ov; on.innerHTML = I.degis + modKbd(ov); on.title = t('ses.bos_birlesim'); on.setAttribute('aria-label', on.title); }
    // şimdi çalan (BT bağlı; Windows telefonun medya oturumunu gösteriyorsa)
    const m = s.medya || {}, cal = $('.cn-calan'), btb = a.yol === 'bt' && b.asama === 'bagli';
    // Windows A2DP alıcı yolu telefonun AVRCP bilgisini GSMTC'ye vermiyor (2026-11-26 ölçümü): bilgi yoksa ölü kart gösterme.
    cal.hidden = !btb || !m.destek;
    cal.classList.toggle('yok', !m.destek);
    cal.title = m.destek ? '' : t('ses.medya_yok');
    cal.querySelector('.m1').textContent = m.destek ? m.baslik || '—' : '—';
    cal.querySelector('.m2').textContent = m.destek ? m.sanatci || '' : '';
    $$('.cn-calan [data-m]').forEach(e => e.disabled = !m.destek);
    const oy = cal.querySelector('[data-m=oynat]'), dur = !!m.caliyor;
    if (oy.dataset.c !== String(dur)) { oy.dataset.c = dur; oy.innerHTML = dur ? I.durdur : I.oynat; }
    if (btb && m.destek && m.kapak_no !== kapakNo) {
      kapakNo = m.kapak_no;
      api().kapak().then(r => { const im = cal.querySelector('img'); if (r?.url) im.src = r.url; else im.removeAttribute('src'); cal.classList.toggle('kapakli', !!r?.url); }).catch(() => {});
    }
    if (!m.destek) cal.classList.remove('kapakli');
    // bluetooth
    const l = b.cihazlar || [];
    $('.liste').innerHTML = l.length ? l.map(c => {
      const bu = c.id === b.id || c.id === a.bt_id, as = bu ? b.asama : '';
      const kes = as === 'bagli' || as === 'bekliyor';
      return `<button class="satir" data-id="${esc(c.id)}" data-a="${as || ''}" title="${kes ? t('ses.bagli') : t('ses.baglan')}"><span class="ikon">${I.tel}</span><span class="metin"><span class="m1">${esc(c.ad)}</span></span>
        <i class="nk"></i>${kes ? `<span class="hapd yuv kes" aria-label="${t('ses.kes')}" title="${t('ses.kes')}">${I.kes}</span>` : ''}</button>`;
    }).join('') : `<div class="bosd">${I.tel}</div>`;
    // yayın
    const canli = !!y.link;
    $('.o-t').textContent = canli ? `${(+y.tampon_ms).toLocaleString(document.documentElement.lang || undefined, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} ms` : '–';
    $('.o-g').textContent = canli ? `${Math.round(y.gecikme_ms)} ms` : '–';
    $('.o-d').textContent = y.dusen ?? '–';
    $('.o-b').textContent = y.bosalma ?? '–';
    $('.o-d').parentElement.classList.toggle('uyar', y.dusen > 0);
  }

  function kopuk() {
    if (AZ.matches) return;
    const cn = $('.cn'); cn.classList.remove('kopuk'); void cn.offsetWidth; cn.classList.add('kopuk');
    clearTimeout(topla); topla = setTimeout(() => cn.classList.remove('kopuk'), 420);
  }

  // ---- dalga: tuval, yalnız genlik > 0 iken ~30 kare/sn; sıfıra inince son kare düz çizgi ve rAF biter ----
  const W = { cv: null, cx: null, w: 0, h: 0, a: 0, hedef: 0, faz: 0, id: 0, son: 0 };
  function olc() {
    const r = W.cv.getBoundingClientRect(), p = devicePixelRatio || 1;
    W.w = r.width; W.h = r.height; W.cv.width = Math.round(r.width * p); W.cv.height = Math.round(r.height * p);
    W.cx.setTransform(p, 0, 0, p, 0, 0);
  }
  function dalgaHedef(v) {
    W.hedef = v;
    if (AZ.matches || !gor) { W.a = v; cizDalga(); return; }
    if (!W.id && (v > 0 || W.a > 0)) { W.son = 0; W.id = requestAnimationFrame(kare); }
  }
  function kare(t) {
    W.id = 0;
    if (!gor) return;
    const dt = W.son ? (t - W.son) / 1000 : 1 / 30;
    if (dt < 1 / 34) { W.id = requestAnimationFrame(kare); return; }
    W.son = t;
    const k = Math.min(1, dt * 7);
    W.a += (W.hedef - W.a) * k;
    W.faz += Math.min(dt, .1) * (3 + 5 * W.a);
    if (W.hedef === 0 && W.a < .004) W.a = 0;
    cizDalga();
    if (W.hedef > 0 || W.a > 0) W.id = requestAnimationFrame(kare);
  }
  function cizDalga() {
    const { cx, w, h } = W; if (!cx || !w) return;
    cx.clearRect(0, 0, w, h);
    const m = h / 2, A = W.a * h * .44, renk = getComputedStyle(W.cv).color;
    cx.beginPath();
    for (let x = 0; x <= w; x += 2) {
      const u = x / w, z = Math.sin(Math.PI * u) ** 1.6;
      const y = m + A * z * (.62 * Math.sin(u * 19 + W.faz) + .38 * Math.sin(u * 41 - W.faz * 1.7));
      x ? cx.lineTo(x, y) : cx.moveTo(x, y);
    }
    cx.strokeStyle = renk; cx.lineWidth = 1.6; cx.lineCap = 'round'; cx.lineJoin = 'round';
    cx.globalAlpha = .28 + .72 * Math.min(1, W.a * 3); cx.stroke(); cx.globalAlpha = 1;
  }

  async function gonder(f) {
    try { ciz(await f()); } catch (e) { console.error(e); }
    sonraki();
  }
  function sonraki() {
    clearTimeout(zam); zam = null;
    if (gor && d?.surec) zam = setTimeout(yokla, 1000);
  }
  async function yokla() {
    zam = null;
    if (!gor || !api()) return;
    try { ciz(await api().durum()); } catch (e) { console.error(e); }
    sonraki();
  }

  // adacık için arka plan yoklaması: sayfa görünmezken 4 sn'de bir; yalnız ilk yanıt gelene dek ve yol açıkken (oto bağlanma sayfa açılmadan da çalabilir)
  let arka = false;
  setInterval(async () => {
    if (gor || arka || document.hidden || !api() || d?.ayar?.yol === 'kapali') return;
    arka = true;
    try { const x = await api().durum(); if (x && !gor) { d = x; adaYaz(x); } } catch (e) { console.error(e); } finally { arka = false; }
  }, 4000);

  Helm.sayfa(AD, {
    baslat: kur,
    gorunur(acik) {
      gor = acik;
      if (acik) yokla();
      else { clearTimeout(zam); zam = null; cancelAnimationFrame(W.id); W.id = 0; }
    },
  });
})();
