/* Pano sayfası (tasarım v3 maket pano): PC'nin ve telefonların son 20 metin kopyası (masaustu/src/pano_gecmis.rs; yalnız bellek, parola yöneticisi kopyası yok;
   satır kaynağı söyler: PC ya da telefonun adı). Ara, satıra ya da düğmeye tıkla = PC panosuna geri kopyala. Köprü: helm.pano_gecmis / helm.pano_kopyala. */
(() => {
  let kok, zam = 0, L = [], q = '', son = '', bekle = 0;
  const ik = i => `<svg class="ic"><use href="#${i}"/></svg>`;
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
  const LOC = () => window.dil === 'en' ? 'en-US' : 'tr-TR';
  const once = z => { const d = Date.now() / 1000 - z; return d < 60 ? t('wake.simdi') : d < 3600 ? t('wake.dk', { n: Math.floor(d / 60) }) : d < 86400 ? t('wake.sa', { n: Math.floor(d / 3600) }) : d < 172800 ? t('wake.dun') : new Date(z * 1000).toLocaleDateString(LOC(), { day: 'numeric', month: 'short' }); };
  const tur = m => /^\s*https?:\/\/\S+\s*$/i.test(m) ? 'link' : 'text';
  const tek = m => m.replace(/\s+/g, ' ').trim().slice(0, 200);
  const ARA = '<svg class="ic" viewBox="0 0 24 24"><circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/></svg>';

  function ciz() {
    const k = q.toLocaleLowerCase(LOC()), g = L.filter(o => !k || o.metin.toLocaleLowerCase(LOC()).includes(k));
    const sm = kok.querySelector('.sbas small'), st = t('pano.alt', { n: L.length });
    if (sm.textContent !== st) sm.textContent = st;
    kok.querySelector('.pn-ara').hidden = !L.length;
    const h = !L.length ? Helm.bos(`<svg class="ciz" viewBox="0 0 24 24" style="width:64px;height:64px"><use href="#pano"/></svg>`, t('pano.bos'))
      : !g.length ? `<div class="satir pn-yok"><span class="ikon">${ARA}</span><span class="metin m2">${t('pano.sonuc_yok')}</span></div>`
      : g.map(o => `<div class="satir" data-id="${o.id}"><span class="ikon">${ik(tur(o.metin))}</span><span class="metin"><span class="m1" title="${esc(o.metin.slice(0, 500))}">${esc(tek(o.metin))}</span><span class="m2">${o.kaynak === 'telefon' ? esc(o.cihaz || t('cihaz.telefon')) : 'PC'} · ${once(o.zaman)}</span></span><button class="yd" data-kopya aria-label="${t('pano.kopyala')}: ${esc(tek(o.metin).slice(0, 60))}">${ik('pano')}</button></div>`).join('');
    if (h === son) return;
    son = h;
    kok.querySelector('.pn-liste').innerHTML = h;
  }

  async function kopyala(sat) {
    const o = L.find(x => String(x.id) === sat.dataset.id), b = sat.querySelector('[data-kopya]');
    if (!o) return;
    let ok = false;
    try { ok = await Helm.api('helm')?.pano_kopyala?.(o.metin); } catch (e) { console.error(e); }
    bekle = Date.now() + 1400;  // tik görünsün; liste sonra yenilenir (kopya başa geçer)
    b.innerHTML = ik(ok ? 'check' : 'x');
    b.classList.toggle('tamam', !!ok);
    setTimeout(() => { son = ''; yenile(); }, 1400);
  }

  async function yenile() {
    clearTimeout(zam);
    if (!Helm.gorunur('pano')) return;
    if (Date.now() >= bekle) {
      let r = null;
      try { r = await Helm.api('helm')?.pano_gecmis?.(); } catch (e) { console.error(e); }
      L = Array.isArray(r?.ogeler) ? r.ogeler.filter(o => typeof o?.metin === 'string') : [];
      if (!Helm.gorunur('pano')) return;
      ciz();
    }
    zam = setTimeout(yenile, 2000);
  }

  Helm.sayfa('pano', {
    baslat(k) {
      kok = k;
      k.querySelector('.govde').innerHTML = `<div class="pn-sutun"><label class="pn-ara" hidden>${ARA}<input type="search" class="alan" placeholder="${t('pano.ara')}" aria-label="${t('pano.ara')}"></label><div class="pn-liste"></div></div>`;
      k.querySelector('.pn-ara input').addEventListener('input', e => { q = e.target.value.trim(); ciz(); });
      k.querySelector('.pn-liste').addEventListener('click', e => { const s = e.target.closest('.satir[data-id]'); if (s) kopyala(s); });
    },
    gorunur(a) { if (a) yenile(); else clearTimeout(zam); },
  });
})();
