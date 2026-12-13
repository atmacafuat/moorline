// Tepsi açılır paneli (tepsi.html; CSP: satır içi betik yok). Arka uç masaustu/src/tepsi_panel.rs, window.pywebview.api.
const q = new URLSearchParams(location.search);
const EN = q.get('dil') === 'en';
const L = EN
  ? { gonder: 'Send', ekran: 'Screenshot', kilitle: 'Lock', ac: 'Open Moorline', yok: 'No iPhone', bos: '—', cevrim: 'Online', degil: 'Offline', pil: 'Battery' }
  : { gonder: 'Gönder', ekran: 'Ekran karesi', kilitle: 'Kilitle', ac: 'Moorline\'ı aç', yok: 'iPhone yok', bos: '—', cevrim: 'Çevrimiçi', degil: 'Çevrimdışı', pil: 'Pil' };
document.documentElement.lang = EN ? 'en' : 'tr';
const tema = () => { const t = q.get('tema') || 'sistem'; document.documentElement.dataset.tema = t === 'acik' || t === 'sistem' && matchMedia('(prefers-color-scheme: light)').matches ? 'acik' : 'koyu'; };
tema(); matchMedia('(prefers-color-scheme: light)').addEventListener('change', tema);

const $ = s => document.getElementById(s);
const esc = t => String(t ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const sv = d => `<svg class="i" viewBox="0 0 24 24">${d}</svg>`;
const I = {
  yukari: '<path d="M12 19V5.5M6.5 11L12 5.5l5.5 5.5"/>',
  asagi: '<path d="M12 5v13.5M6.5 13l5.5 5.5 5.5-5.5"/>',
  tik: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  saat: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  unlem: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5v5.5M12 16.3v.2"/>',
  pil: '<rect x="2.5" y="7" width="17" height="10" rx="2.5"/><path d="M21.5 10.5v3"/>',
  sarj: '<rect x="2.5" y="7" width="17" height="10" rx="2.5"/><path d="M21.5 10.5v3M11.5 8.5l-2.5 3.8h3.5l-2.5 3.7"/>',
};
const sayi = (x, k) => x.toLocaleString(EN ? 'en-US' : 'tr-TR', { minimumFractionDigits: k, maximumFractionDigits: k });
const boyut = b => (b = +b || 0) < 1e3 ? `${b} B` : b < 1e6 ? `${sayi(b / 1e3, 0)} KB` : b < 1e9 ? `${sayi(b / 1e6, 1)} MB` : `${sayi(b / 1e9, 2)} GB`;
const yuz = n => EN ? `${n}%` : `%${n}`;
const once = s => (s = Math.max(0, s | 0)) < 60 ? (EN ? 'now' : 'şimdi') : s < 3600 ? `${(s / 60) | 0} ${EN ? 'min' : 'dk'}` : s < 86400 ? `${(s / 3600) | 0} ${EN ? 'h' : 'sa'}` : `${(s / 86400) | 0} ${EN ? 'd' : 'g'}`;

for (const k of ['gonder', 'ekran', 'kilitle']) { $(k).querySelector('span').textContent = L[k]; $(k).setAttribute('aria-label', L[k]); }
$('ac').setAttribute('aria-label', L.ac);

const api = () => window.pywebview?.api;
const ciz = d => {
  $('pk').classList.toggle('cevrim', !!d.cevrim);
  $('ad').textContent = d.var ? d.ad : L.yok;
  const pil = d.pil == null ? '' : `<span class="pil" aria-label="${L.pil} ${yuz(+d.pil)}">${sv(d.sarj ? I.sarj : I.pil)}${yuz(+d.pil)}</span>`;
  $('alt').innerHTML = d.var ? `<span>${d.cevrim ? L.cevrim : L.degil}</span>${pil ? '·' + pil : ''}` : '';
  const s = d.son;
  const hal = !s ? '' : s.durum === 'hata' ? 'hata' : /^(tamam|gitti)$/.test(s.durum) ? 'tamam' : 'bekliyor';
  $('son').className = 'son' + (s ? '' : ' bos');
  $('son').innerHTML = s
    ? `<span class="yon">${sv(s.yon === 'gelen' ? I.asagi : I.yukari)}</span><div class="metin"><div class="m1">${esc(s.ad)}</div><div class="m2">${boyut(s.boy)} · ${once((d.simdi || 0) - (s.zaman || 0))}</div></div><span class="hal ${hal}">${sv(hal === 'tamam' ? I.tik : hal === 'hata' ? I.unlem : I.saat)}</span>`
    : `<span class="yon">${sv(I.yukari)}</span><div class="metin"><div class="m1">${L.bos}</div></div>`;
  $('gonder').disabled = $('ekran').disabled = !d.var;
};
const yenile = async () => { try { ciz(await api().durum()); } catch (e) {} };
for (const k of ['gonder', 'ekran', 'kilitle', 'ac']) $(k).onclick = () => api()?.[k]();
addEventListener('keydown', e => { if (e.key === 'Escape') api()?.kapat(); });
addEventListener('pywebviewready', () => { yenile(); setInterval(yenile, 2000); });
