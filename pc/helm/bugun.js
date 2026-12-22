/* Bugün sayfası (tasarım v3 maket home): sakin özet. Şimdi çalan (yalnız Ses/Conch medya bilgisi varsa), son işler (Aktarım gelen/giden + Göz),
   telefon (eşleşme, pil). Yeni arka uç yok: wake.durum, goz.incelemeler, goz.cihaz_durum, ses.durum. Yalnız görünürken yoklar. */
(() => {
  let kok, zam = 0, gozZam = 0, GOZ = [], son = '';
  const ik = i => `<svg class="ic"><use href="#${i}"/></svg>`;
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
  const LOC = () => window.dil === 'en' ? 'en-US' : 'tr-TR';
  const sayi = (x, k) => x.toLocaleString(LOC(), { minimumFractionDigits: k, maximumFractionDigits: k });
  const boyut = b => (b = +b || 0) < 1e3 ? `${b} B` : b < 1e6 ? `${sayi(b / 1e3, 0)} KB` : b < 1e9 ? `${sayi(b / 1e6, b < 1e7 ? 1 : 0)} MB` : `${sayi(b / 1e9, 2)} GB`;
  const once = z => { const d = Date.now() / 1000 - z; return d < 60 ? t('wake.simdi') : d < 3600 ? t('wake.dk', { n: Math.floor(d / 60) }) : d < 86400 ? t('wake.sa', { n: Math.floor(d / 3600) }) : d < 172800 ? t('wake.dun') : new Date(z * 1000).toLocaleDateString(LOC(), { day: 'numeric', month: 'short' }); };
  const turIk = ad => { const u = String(ad).split('.').pop().toLowerCase(); return /^(heic|heif|jpe?g|png|gif|webp|dng|tiff?)$/.test(u) ? 'foto' : /^(mp4|mov|m4v|mkv|webm|avi)$/.test(u) ? 'play' : 'doc'; };
  const al = async (ad, m) => { try { return await Helm.api(ad)?.[m]?.(); } catch (e) { console.error(e); return null; } };

  const satir = (git, ikon, m1, m2, sag) => `<button class="satir" data-git="${git}"><span class="ikon">${ikon}</span><span class="metin"><span class="m1">${esc(m1)}</span><span class="m2">${esc(m2)}</span></span><span class="deger num">${sag}</span></button>`;

  function ciz(w, c, s) {
    const m = s?.s?.medya || {}, cal = s?.surec && s.ayar?.yol === 'bt' && s.s?.bt?.asama === 'bagli' && m.destek && m.baslik;  // ses.js ile aynı koşul: eski şarkı kalmaz
    const isler = [
      ...(w?.gelen || []).map(o => ({ z: o.zaman, h: satir('wake', ik(turIk(o.ad)), o.ad, `${boyut(o.boy)} · ${t('bugun.gelen')}`, once(o.zaman)) })),
      ...(w?.giden || []).filter(o => o.durum === 'gitti').map(o => ({ z: o.zaman, h: satir('wake', ik('up'), o.ad, `${boyut(o.boy)} · ${t('bugun.giden')}`, once(o.zaman)) })),
      ...GOZ.map(o => { const z = Date.parse(o.tarih) / 1000; return { z, h: satir('goz', Helm.sim('goz'), o.baslik || o.kanal, [o.kanal, t('kabuk.goz')].filter(Boolean).join(' · '), once(z)) }; }),
    ].filter(x => x.z > 0).sort((a, b) => b.z - a.z).slice(0, 6);
    const e = c?.eslesme || {}, p = e.pil && Date.now() / 1000 - e.pil.zaman < 600 ? e.pil : null;  // cihaz.js ile aynı: 10 dk'dan eski pil gösterilmez
    const ad = (e.kimlik || 'iPhone').split(', ')[0];
    const tel = !e.var
      ? `<div class="satir"><span class="ikon">${ik('phone')}</span><span class="metin"><span class="m1">${t('cihaz.bagli_degil')}</span></span><button class="btn" data-esles>${t('cihaz.eslestir')}</button></div>`
      : `<button class="satir" data-cihaz><span class="ikon">${ik('phone')}</span><span class="metin"><span class="m1">${esc(ad)}</span><span class="m2">${e.zaman ? once(e.zaman) : ''}</span></span>${p ? `<span class="deger num bg-pil${p.seviye <= 20 && !p.sarj ? ' dusuk' : ''}">${ik('pil')}${window.dil === 'en' ? p.seviye + '%' : '%' + p.seviye}</span>` : ''}</button>`;
    const h = (cal ? `<section class="kutu bg-calan"><button class="satir" data-git="ses"><span class="ikon">${Helm.sim('ses')}</span><span class="metin"><span class="m1">${esc(m.baslik)}</span><span class="m2">${esc(m.sanatci || '')}</span></span>${m.caliyor ? `<span class="bg-dalga" aria-hidden="true"><i></i><i></i><i></i></span>` : ''}</button></section>` : '')
      + `<section><h2 class="grup-bas">${t('bugun.son')}</h2><div class="bg-liste">${isler.length ? isler.map(x => x.h).join('') : `<div class="satir bg-bos"><span class="ikon">${ik('queue')}</span><span class="metin m2">${t('bugun.bos')}</span></div>`}</div></section>`
      + `<section><h2 class="grup-bas">${t('bugun.telefon')}</h2><div class="bg-liste">${tel}</div></section>`;
    if (h === son) return;
    son = h;
    kok.querySelector('.bg-sutun').innerHTML = h;
  }

  async function yenile() {
    clearTimeout(zam);
    if (!Helm.gorunur('bugun')) return;
    if (Date.now() - gozZam > 30000) {  // Göz listesi diskten okunur: seyrek
      gozZam = Date.now();
      const l = await al('goz', 'incelemeler');
      GOZ = Array.isArray(l) ? l.filter(o => !o.gizli).slice(0, 6) : [];
    }
    const [w, c, s] = await Promise.all([al('wake', 'durum'), al('goz', 'cihaz_durum'), al('ses', 'durum')]);
    if (!Helm.gorunur('bugun')) return;
    ciz(w, c, s);
    zam = setTimeout(yenile, 4000);
  }

  Helm.sayfa('bugun', {
    baslat(k) {
      kok = k;
      k.querySelector('.govde').innerHTML = '<div class="bg-sutun"></div>';
      k.addEventListener('click', e => {
        const g = e.target.closest('[data-git]');
        if (g) return Helm.git(g.dataset.git);
        if (e.target.closest('[data-esles]')) return Helm.eslesAc?.();
        if (e.target.closest('[data-cihaz]')) Helm.cihazlarAc?.();
      });
    },
    gorunur(a) { if (a) { gozZam = 0; yenile(); } else clearTimeout(zam); },
  });
})();
