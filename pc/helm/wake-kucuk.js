// Aktarım küçük penceresi (modül wake) (wake-kucuk.html'den taşındı: CSP)
const I = {
  carpi: '<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>',
  tik: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  belge: '<path d="M14 3.5H7a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8.5z"/><path d="M14 3.5v5h5M8.5 13h7M8.5 16.5h5"/>',
  dosya: '<path d="M14 3.5H7a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8.5z"/><path d="M14 3.5v5h5"/>',
  klasor: '<path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>',
  telefon: '<rect x="7" y="2.5" width="10" height="19" rx="2.6"/><path d="M10.5 5.2h3"/>',
  pc: '<rect x="3.5" y="4.5" width="17" height="11.5" rx="2"/><path d="M12 16v3.5M8.5 19.5h7"/>',
  saat: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  oynat: '<path d="M9 7.5v9l7-4.5z" fill="currentColor"/>',
  foto: '<rect x="4" y="5.5" width="16" height="13" rx="2.5"/><path d="M4.5 16l4.5-4.5 3.5 3.5 2.5-2.5 4.5 4.5"/><circle cx="15.5" cy="9.5" r="1.3"/>',
  unlem: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5v5.5M12 16.3v.2"/>',
  yenile: '<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3M19.5 4.5v4h-4"/>',
  kopuk: '<path d="M3 9.5a13 13 0 0 1 18 0M6.5 13a8 8 0 0 1 6.5-2.4M10 16.5a3 3 0 0 1 2-.8M12 19.5v.01M4 4l16 16"/>',
  disk: '<rect x="3.5" y="6" width="17" height="12" rx="2.5"/><path d="M7 14h4M16.5 14h.01"/><path d="M3.5 12h17"/>',
  sabitle: '<path d="M9 4h6l-1 5 3 3v2H7v-2l3-3zM12 14v6"/>',
  asagi: '<path d="M6.5 9.5L12 15l5.5-5.5"/>',
  arti: '<path d="M12 5.5v13M5.5 12h13"/>',
};
const sv = k => `<svg class="i" viewBox="0 0 24 24">${I[k]}</svg>`;
const WK = `<path class="w-iz" pathLength="1" d="M13 9.6L3.4 5"/><path class="w-iz" pathLength="1" d="M13 14.4L3.4 19"/><path class="w-govde" d="M21 12C19.3 14.2 16.6 14.8 12.8 14.7V9.3C16.6 9.2 19.3 9.8 21 12Z"/>`;
const wk = (st = '', c = 's') => `<svg class="${c}" viewBox="0 0 24 24" style="${st}">${WK}</svg>`;
const halka = p => `<svg class="halka" viewBox="0 0 24 24"><circle class="y" cx="12" cy="12" r="9"/><circle class="d" cx="12" cy="12" r="9" style="stroke-dashoffset:${(57 * (1 - Math.min(1, p))).toFixed(1)}"/></svg>`;
const SAYAC = `<svg class="sayac" viewBox="0 0 32 32"><circle class="yol" cx="16" cy="16" r="14"/><circle class="kalan" cx="16" cy="16" r="14"/></svg>`;
const esc = t => String(t ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const onzUrl = u => /^data:image\/[a-z+.-]+;base64,[A-Za-z0-9+\/=]+$/i.test(u || '') ? esc(u) : '';
const sayi = (x, k) => x.toLocaleString(window.dil === 'en' ? 'en-US' : 'tr-TR', { minimumFractionDigits: k, maximumFractionDigits: k });
const boyut = b => (b = +b || 0) < 1e3 ? `${b} B` : b < 1e6 ? `${sayi(b / 1e3, 0)} KB` : b < 1e9 ? `${sayi(b / 1e6, 1)} MB` : `${sayi(b / 1e9, 2)} GB`;
const sure = s => (s = +s || 0) < 60 ? t('wk.sn', { n: Math.max(1, Math.round(s)) }) : t('wk.dk_sn', { m: Math.floor(s / 60), s: Math.round(s % 60) });
const yuz = p => { const n = Math.floor(Math.min(1, p) * 100); return window.dil === 'en' ? n + '%' : '%' + n; };
const nd = n => t(n === 1 ? 'wk.n_dosya_1' : 'wk.n_dosya', { n });
const uz = ad => (ad.split('.').pop() || '').toLowerCase();
const turIk = o => o.klasor ? 'klasor' : /^(heic|heif|jpe?g|png|gif|webp|dng|tiff?|bmp)$/.test(uz(o.ad)) ? 'foto' : /^(mp4|mov|m4v|mkv|webm|avi)$/.test(uz(o.ad)) ? 'oynat' : 'belge';
const $ = s => document.querySelector(s);
const LOK = window.dil === 'en' ? 'en' : 'tr';
const q = new URLSearchParams(location.search), KIP = q.get('kip') || 'gonder';
const tema = () => { const t = q.get('tema') || 'sistem'; document.documentElement.dataset.tema = t === 'acik' || t === 'sistem' && matchMedia('(prefers-color-scheme: light)').matches ? 'acik' : 'koyu'; };
tema(); matchMedia('(prefers-color-scheme: light)').addEventListener('change', tema);
document.documentElement.classList.add(KIP, 'giris');

let D = null, menu = false, imza = '', yz = 0, sayac = KIP === 'al' ? { kalan: 10000, son: performance.now(), dur: false } : null, kapanis = 0;
const api = () => window.pywebview?.api;
const yap = async (ad, ...a) => { const r = await api()?.[ad]?.(...a); if (r && typeof r === 'object') { D = r; ciz(); } return r; };

function kk(o) {
  if (onzUrl(o.onz)) return `<span class="kk" style="background-image:url(${onzUrl(o.onz)})"></span>`;
  const t = turIk(o);
  return `<span class="kk${t === 'oynat' ? ' v1' : ''}">${sv(t)}</span>`;
}
function sag(o) {
  if (o.durum === 'tamam') return `<span class="sag ok">${sv('tik')}</span>`;
  if (o.durum === 'hata') return `<span class="sag hata">${sv('unlem')}</span>`;
  if (o.durum === 'bekliyor') return `<span class="sag">${sv('saat')}</span>`;
  if (o.durum === 'gidiyor' || o.durum === 'iniyor' || o.durum === 'kaydediliyor') return `<span class="sag">${halka(o.alinan / Math.max(1, o.boy))}</span>`;
  if (KIP === 'al') return `<span class="tur">${esc(uz(o.ad).toUpperCase())}</span>`;
  return '';
}
function m2(o) {
  if (o.durum === 'gidiyor' || o.durum === 'iniyor' || o.durum === 'hata' && o.alinan) return `${boyut(Math.min(o.alinan, o.boy))} / ${boyut(o.boy)}`;
  return boyut(o.boy);
}
const liste = l => `<div class="liste">${l.map(o => `<div class="sat">${kk(o)}<div class="metin"><div class="m1">${esc(o.ad)}</div><div class="m2">${m2(o)}</div></div>${sag(o)}</div>`).join('')}</div>`;
function ilerle() {
  const p = D.toplam ? D.biten / D.toplam : 0, bekl = D.ogeler.every(o => o.durum === 'bekliyor');
  return `<div class="ilerle"><div class="ys"><b>${yuz(p)}</b><span>${D.hiz ? esc(D.hiz) + ' MB/s' : bekl ? sv('saat').replace('class="i"', 'class="i" style="width:14px;height:14px;display:inline;vertical-align:-2px"') : ''}</span><span>${D.kalan ? sure(D.kalan) : ''}</span></div><div class="cubuk"><i style="width:${(Math.min(1, p) * 100).toFixed(1)}%"></i></div></div>`;
}
const toplam = () => `<div class="toplam"><span>${D.ogeler.filter(o => o.durum === 'tamam').length} / ${D.ogeler.length}</span><span>${boyut(Math.min(D.biten, D.toplam))} / ${boyut(D.toplam)}</span></div>`;
const sonuc = (iyi, s1, s2, yan = false) => `<div class="sonuc${yan ? ' yan' : ''}"><div class="rozet${iyi ? '' : ' hata'}">${iyi ? wk('', 's w firla') + `<span class="tk">${sv('tik')}</span>` : sv(s1 === 'Yer yok' ? 'disk' : 'kopuk')}</div><div><div class="s1">${esc(s1)}</div><div class="s2">${esc(s2)}</div></div></div>`;
function klasorKutu() {
  const tu = D.turler.join(' · ');
  return `<div class="klasor"><div class="k-sat"><span class="ki">${sv('klasor')}</span><button class="kyol" data-a="menu" title="${esc(D.klasor)}">${esc(D.klasor_kisa)}</button><button class="hapd kucuk" data-a="baska">${t('wk.degistir')}</button></div>
    <div class="k-sat"><span class="ki">${sv('sabitle')}</span><span class="kyol yazi">${t('wk.hep_buraya')}</span>${tu ? `<span class="tur">${esc(tu)}</span>` : ''}<button class="anh${D.kural ? ' on' : ''}" role="switch" aria-checked="${esc(!!D.kural)}" data-a="kural" aria-label="${t('wk.hep_buraya')}"${tu ? '' : ' disabled'}></button></div></div>`;
}
function menuCiz() {
  if (!menu) return '';
  return `<div class="perde" data-a="menukapat"></div><div class="menu">${D.secenek.map(s => `<button class="mi${s.yol === D.klasor ? ' on' : ''}" data-yol="${esc(s.yol)}">${sv('klasor')}<span>${esc(s.ad)}</span>${s.yol === D.klasor ? `<span class="tik" style="flex:none">${sv('tik')}</span>` : ''}</button>`).join('')}<div class="ay"></div><button class="mi yeni" data-a="baska">${sv('arti')}${t('wk.baska_klasor')}</button></div>`;
}

// ---- Gönder (iki sütun) ----
const cihazIk = c => sv(c?.tur === 'pc' ? 'pc' : 'telefon');
function buyukK(o) {
  if (onzUrl(o.onz)) return `<span class="buyuk" style="background-image:url(${onzUrl(o.onz)})"></span>`;
  const t = turIk(o);
  return `<span class="buyuk${t === 'oynat' ? ' v1' : ''}">${sv(t)}</span>`;
}
function solCiz(l, n) {
  if (n === 1) return buyukK(l[0]) + `<div class="sad" title="${esc(l[0].ad)}">${esc(l[0].ad)}</div><div class="sboy">${boyut(l[0].boy)}</div>`;
  const ust = l.slice(0, 3).reverse();  // ilk dosya en üstte
  const kl = D.hal === 'hazir' ? `<div class="kliste">${l.slice(0, 4).map(o => `<div><span>${esc(o.ad)}</span><span>${boyut(o.boy)}</span></div>`).join('')}${n > 4 ? `<div><span style="color:var(--gumus)">+${n - 4}</span></div>` : ''}</div>` : '';
  return `<div class="yigin">${ust.map(buyukK).join('')}</div><div class="sad">${nd(n)} · ${boyut(D.toplam)}</div>` + kl;
}
const suzulmus = () => { const a = ($('#ara')?.value || '').trim().toLocaleLowerCase(LOK); return D.cihazlar.filter(c => !a || c.ad.toLocaleLowerCase(LOK).includes(a)); };
function alicilarCiz() {
  const l = suzulmus();
  if (!D.cihazlar.length) return `<div class="yok">${t('wk.cihaz_yok')}</div>`;
  if (!l.length) return `<div class="yok">${t('wk.eslesen_yok')}</div>`;
  return l.map((c, i) => `<button class="ali${c.cevrim ? '' : ' uzak'}${i === 0 && $('#ara')?.value ? ' ilk' : ''}" data-cihaz="${esc(c.id)}"><span class="daire">${cihazIk(c)}</span><span><div class="ca">${esc(c.ad)}</div><div class="cb">${c.cevrim ? t('wk.cevrimici') : t('wk.uygulama_kapali')}</div></span><i class="nokta"></i></button>`).join('');
}
let imzaSol = '', imzaSag = '';
function cizGonder(l, n, kapat) {
  const a = D.alici || D.cihazlar[0], ad = a?.ad || 'iPhone';
  const bas = `${wk('width:18px;height:18px;color:var(--kir)')}<span class="ad">${t('kabuk.wake')}</span><span class="alt mono">${D.hal === 'hazir' ? '' : esc(ad)}</span>${kapat}`;
  if (bas !== imza) { imza = bas; $('#bas').innerHTML = bas; }
  if (!$('#sagk')) { $('#ic').innerHTML = `<div class="iki"><div class="sol" id="sol"></div><div class="sagk" id="sagk"></div></div>`; imzaSol = imzaSag = ''; }
  const sol = solCiz(l, n);
  if (sol !== imzaSol) { imzaSol = sol; $('#sol').innerHTML = sol; }
  if (D.hal === 'hazir') {
    if (!$('#ara')) {
      imzaSag = '';
      $('#sagk').innerHTML = `<label class="kime"><b>${t('wk.kime')}</b><input id="ara" autocomplete="off" spellcheck="false" placeholder="${t('wk.cihaz_adi')}"></label><div class="alicilar" id="alicilar"></div>`;
      $('#ara').addEventListener('input', () => { imzaSag = ''; ciz(); });
      $('#ara').addEventListener('keydown', e => { if (e.key === 'Enter') { const c = suzulmus()[0]; if (c) yap('gonder', c.id); } });
      setTimeout(() => $('#ara')?.focus(), 30);
    }
    const s = alicilarCiz();
    if (s !== imzaSag) { imzaSag = s; $('#alicilar').innerHTML = s; }
    return;
  }
  const kime = `<div class="kime-sabit"><span class="daire">${cihazIk(a)}</span><b>${esc(ad)}</b></div>`;
  let s;
  if (D.hal === 'aktarim') s = kime + ilerle() + liste(l) + toplam() + `<div class="dugmeler"><button class="hapd" data-a="vazgec">${t('wk.vazgec')}</button></div>`;
  else if (D.hal === 'bitti') s = sonuc(true, t('wk.gitti'), `${nd(n)} · ${ad} · ${sure(D.sure)}`) + liste(l) + `<div class="dugmeler"><button class="hapd koyu" data-a="kapat">${t('wk.kapat')}</button></div>`;
  else {
    const h = l.find(o => o.durum === 'hata');
    s = sonuc(false, (h?.neden === 'Yer yok' ? t('ortak.yer_yok') : h?.neden) || t('wk.gitmedi'), ad) + liste(l) + `<div class="dugmeler"><button class="hapd" data-a="kapat">${t('wk.kapat')}</button><button class="hapd kir" data-a="yeniden">${sv('yenile')}${t('wk.yeniden_dene')}</button></div>`;
  }
  if (s !== imzaSag) { imzaSag = s; $('#sagk').innerHTML = s; }
}

function ciz() {
  if (!D) return;
  for (const k of ['ogeler', 'cihazlar', 'secenek', 'turler']) if (!Array.isArray(D[k])) D[k] = [];  // eksik alan: boş listeyle çiz, pencere boş kalmasın
  const l = D.ogeler, n = l.length, cihaz = D.cihazlar[0];
  if (!n && D.hal !== 'hazir') { if (!kapanis) kapanis = setTimeout(() => api()?.kapat(), 300); return; }
  document.documentElement.classList.toggle('hap', !!D.pil);
  let bas, ic, alt;
  const kapat = `<button class="kpt" data-a="${KIP === 'al' && D.hal === 'aktarim' ? 'kucul' : 'kapat'}" aria-label="${KIP === 'al' && D.hal === 'aktarim' ? t('wk.kucult') : t('wk.kapat')}">${SAYAC}${sv(KIP === 'al' && D.hal === 'aktarim' && !sayac ? 'asagi' : 'carpi')}</button>`;
  const ozet = `${nd(n)} · ${boyut(D.toplam)}`;
  if (KIP === 'gonder') {
    cizGonder(l, n, kapat);
  } else {
    bas = `<span style="color:var(--kir)">${sv('telefon')}</span><span class="ad">${esc(cihaz?.ad || 'iPhone')}</span><span class="alt mono">${D.hal === 'aktarim' ? ozet : ''}</span>${kapat}`;
    if (D.hal === 'aktarim') {
      ic = ilerle() + liste(l) + klasorKutu();
      alt = `<button class="hapd" data-a="vazgec">${t('wk.vazgec')}</button>`;
    } else if (D.hal === 'bitti') {
      ic = sonuc(true, t('wk.geldi'), `${nd(n)} · ${boyut(D.toplam)}`, true) + liste(l) + klasorKutu();
      alt = `<button class="hapd koyu" data-a="dosya">${sv('dosya')}${t('wk.dosyayi_ac')}</button><button class="hapd" data-a="klasorac">${sv('klasor')}${t('wk.klasoru_ac')}</button><button class="hapd dar" data-a="kapat">${t('wk.kapat')}</button>`;
    } else {
      const h = l.find(o => o.durum === 'hata');
      ic = sonuc(false, (h?.neden === 'Yer yok' ? t('ortak.yer_yok') : h?.neden) || t('wk.gelmedi'), D.klasor_kisa) + liste(l);
      alt = h?.neden === 'Yer yok' ? `<button class="hapd" data-a="baska">${sv('klasor')}${t('wk.baska_klasor')}</button><button class="hapd" data-a="kapat">${t('wk.kapat')}</button>` : `<button class="hapd koyu" data-a="kapat">${t('wk.kapat')}</button>`;
    }
  }
  // aynı içerik yeniden kurulmasın (fırlama bir kez oynasın, hover bozulmasın)
  const yeni = KIP === 'gonder' ? imza : D.hal + '|' + bas + ic + alt + menu;
  if (yeni !== imza) {
    imza = yeni;
    $('#bas').innerHTML = bas; $('#ic').innerHTML = ic; $('#alt').innerHTML = alt;
    $('.menu')?.remove(); $('.perde')?.remove();
    if (menu) {  // menü klasör kutusunun hemen üstünde açılır
      $('#pk').insertAdjacentHTML('beforeend', menuCiz());
      const m = $('.menu'), k = $('.klasor');
      m.style.top = Math.max(52, (k ? k.offsetTop : 300) - m.offsetHeight - 6) + 'px';
    }
  }
  const c = l.find(o => o.durum === 'iniyor' || o.durum === 'gidiyor') || l[l.length - 1];
  $('#pil').innerHTML = `<span class="pi">${wk('', 's')}</span><div class="metin"><div class="m1">${esc(c?.ad || '')}</div><div class="m2">${nd(n)} · ${yuz(D.biten / Math.max(1, D.toplam))}</div></div>${D.hal === 'aktarim' ? halka(D.biten / Math.max(1, D.toplam)) : `<span class="sag ok">${sv(D.hal === 'hata' ? 'unlem' : 'tik')}</span>`}`;
  if (sayac && D.hal === 'hata') sayac = null;  // hata kendiliğinden kaybolmaz
  sayacCiz();
  // hapta iş bitti: biraz durur, kaybolur; hata olursa pencere geri büyür
  if (D.pil && D.hal === 'bitti' && !kapanis) kapanis = setTimeout(() => api()?.kapat(), 2500);
  if (D.pil && D.hal === 'hata') yap('buyut');
}

// 10 sn sayaç (yalnız Al): fare üstündeyken durur, ilk tıklamada kapanır
function sayacCiz() {
  document.documentElement.classList.toggle('sayiyor', !!sayac && !D?.pil);
  if (!sayac) return;
  const k = Math.max(0, sayac.kalan / 10000);
  const b = $('.ust-cubuk i'); if (b) b.style.transform = `scaleX(${k})`;
  const r = $('.kpt .kalan'); if (r) r.style.strokeDashoffset = (88 * (1 - k)).toFixed(1);
}
setInterval(() => {
  if (!sayac || !D) return;
  const t = performance.now(), dt = t - sayac.son; sayac.son = t;
  sayac.dur = !!document.querySelector('.pk:hover');  // fare üstündeyken bekler
  if (sayac.dur || menu) return;
  sayac.kalan -= dt; sayacCiz();
  if (sayac.kalan <= 0) { sayac = null; sayacCiz(); D.hal === 'aktarim' ? yap('kucul') : api()?.kapat(); }
}, 100);

document.addEventListener('click', async e => {
  if (sayac && !D?.pil) { sayac = null; sayacCiz(); imza = ''; }
  if (D?.pil) { e.preventDefault(); return yap('buyut'); }
  const b = e.target.closest('[data-a],[data-yol],[data-cihaz]'); if (!b) return;
  const a = b.dataset.a;
  if (b.dataset.yol) { menu = false; return yap('klasor_sec', b.dataset.yol); }
  if (a === 'menu') { menu = !menu; imza = ''; return ciz(); }
  if (a === 'menukapat') { menu = false; imza = ''; return ciz(); }
  if (a === 'baska') { menu = false; imza = ''; return yap('klasor_sec', null); }
  if (a === 'kural') return yap('kural', !b.classList.contains('on'));
  if (b.dataset.cihaz) return yap('gonder', b.dataset.cihaz);
  if (a === 'vazgec') return yap('vazgec');
  if (a === 'yeniden') return yap('yeniden');
  if (a === 'kucul') { sayac = null; return yap('kucul'); }
  if (a === 'dosya') return api()?.dosya_ac();
  if (a === 'klasorac') return api()?.klasor_ac();
  if (a === 'kapat') return api()?.kapat();
});
document.addEventListener('keydown', e => { if (e.key === 'Escape') { if (menu) { menu = false; imza = ''; ciz(); } else if (KIP === 'gonder' && D?.hal !== 'aktarim') api()?.kapat(); } });

async function yokla() {
  clearTimeout(yz);
  try { const d = await api()?.durum(); if (d) { D = d; ciz(); } } catch (e) { console.error(e); }
  yz = setTimeout(yokla, D?.hal === 'aktarim' ? 300 : 900);
}
window.__wake = () => ({ ...D, sayac });  // deneme betiği durum okur
if (window.pywebview?.api) yokla(); else window.addEventListener('pywebviewready', yokla);
