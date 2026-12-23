// Göz sayfası (arayuz.html'den taşındı: CSP inline betiğe izin vermez)
addEventListener('error',e=>{const t=e.target;if(t instanceof HTMLImageElement&&t.hasAttribute('data-sil'))t.remove()},true);  // CSP: satır içi onerror yerine
const $=s=>document.querySelector(s), $$=s=>[...document.querySelectorAll(s)], api=()=>window.pywebview.api.goz;
const AZ=matchMedia('(prefers-reduced-motion: reduce)');
const esc=s=>String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const kare=(id,n)=>`ilham/${id}/kare${n}.jpg`;
const saat=t=>t.slice(11,16);
const ic=(i,s='')=>`<svg class="ic"${s?` style="${s}"`:''}><use href="#${i}"/></svg>`;
let INC=[], LISTE=[], gorulen=null, durum={}, ARA='', ETK='', GIZ=false, YENI_F=false, PARTI_F='', DIZ='gun', INC_ANAHTAR='', ilk=true, ONCEKI=null, OZ_AC=false, KANAL='', KAN_TUM=false, GV='', PRO_OYNA=false;
const ACIK=new Set(), SECIM=new Set();
let PROJ=['Genel'];
const DURUM_AD={geldi:t('goz.d_geldi'),indiriliyor:t('goz.d_indiriliyor'),dinleniyor:t('goz.d_dinleniyor'),inceleniyor:t('goz.d_inceleniyor'),hazir:t('goz.d_hazir'),tekrar:t('goz.d_tekrar'),hata:t('goz.d_hata'),iptal:t('goz.d_iptal'),bekliyor:t('goz.d_bekliyor')};
const KAPAT=t('goz.kapat'), DAHA_AZ=t('goz.daha_az'), DEVAMI=t('goz.devami');  // t, bazı işlevlerde yerel değişkenle gölgelenir: bunlar önceden çözülür
const ADIM_DURUM={indir:'indiriliyor',dokum:'dinleniyor',incele:'inceleniyor'};
const CANLI=new Set(['indiriliyor','dinleniyor','inceleniyor']);
// metindeki linkler tarayıcıda açılır; [1:07] zamanları videoyu o saniyeden açar
const linkli=(t,url)=>esc(t).replace(/https?:\/\/[^\s,<)]+/g,u=>`<a href="${u}" data-url="${u}">${u.replace(/^https?:\/\/(www\.)?/,'').slice(0,48)}</a>`)
  .replace(/\[(\d{1,2}):(\d{2})(?::(\d{2}))?\]/g,(m,a,b,c)=>{const sn=c?(+a*3600+ +b*60+ +c):(+a*60+ +b);return url?`<button class="zmn" data-url="${esc(zamanli(url,sn))}" title="${m.slice(1,-1)}">${m.slice(1,-1)}</button>`:m});
function zamanli(url,sn){try{const u=new URL(url);if(/youtu/.test(u.hostname)){u.searchParams.set('t',sn+'s');return u.href}return url}catch{return url}}
const kisa=(s,n)=>s.length>n?s.slice(0,n).replace(/\s+\S*$/,'')+'…':s;
const cumle=s=>{const m=s.match(/^[\s\S]{20,280}?[.!?](?=\s|$)/);return m?m[0]:kisa(s,280)};
const gunStr=d=>`${d.getFullYear()}-${String(d.getMonth()+1).padStart(2,'0')}-${String(d.getDate()).padStart(2,'0')}`;
const gunAd=ts=>{const x=ts.slice(0,10), n=new Date();return x===gunStr(n)?t('goz.sek_bugun'):x===gunStr(new Date(n-864e5))?t('goz.dun'):x.slice(8,10)+'.'+x.slice(5,7)};
const adKisa=ad=>{try{const u=new URL(ad),y=u.pathname.replace(/\/$/,'');const h=u.hostname.replace(/^www\.|^m\./,'');return y.length>26?h+'/…'+y.slice(-18):h+y}catch{return ad}};
const linkAnahtar=u=>{try{const x=new URL(u.trim());const v=x.searchParams.get('v');return x.hostname.replace(/^(www|m)\./,'').replace('youtu.be','youtube.com')+x.pathname.replace(/\/$/,'')+(v?'?v='+v:'')}catch{return u.trim()}};
const TUR_IC={Reel:'reel',Short:'reel',TikTok:'reel',Gönderi:'foto',Foto:'foto',Video:'play',Makale:'doc',Repo:'repo'};
const TUR_AD={Reel:t('goz.tur_reel'),Short:t('goz.tur_short'),TikTok:t('goz.tur_tiktok'),'Gönderi':t('goz.tur_gonderi'),Foto:t('goz.tur_foto'),Video:t('goz.tur_video'),Makale:t('goz.tur_makale'),Repo:t('goz.tur_repo')}, turAd=x=>TUR_AD[x]||x;  // anahtarlar arka uçtan gelen tür adları
const KAY_IC={telefon:'phone',chrome:'chrome',pc:'pc'};
const sure=s=>s==null?'':s<60?t('goz.dk_az'):t('goz.sure_dk',{n:Math.round(s/60)});
const para=x=>x?'$'+(+x).toFixed(x<1?2:1):'';
const tsn=t=>Date.parse(t)/1000;
async function kopyala(b,metin){const o=b.innerHTML;b.textContent=await api().panoya(metin)?t('goz.kopyalandi'):t('goz.kopyalanamadi');b.classList.add('tamam');setTimeout(()=>{b.innerHTML=o;b.classList.remove('tamam')},1400)}
// düğme: bekliyor (aria-busy) → başarı (tik) ya da eski hal
async function bas(b,fn,ok){b.setAttribute('aria-busy','true');let r;try{r=await fn()}finally{b.removeAttribute('aria-busy')}
  if(ok&&r!==false&&b.isConnected){const o=b.innerHTML;b.innerHTML=ic('check')+ok;b.classList.add('tamam');setTimeout(()=>{if(b.isConnected){b.innerHTML=o;b.classList.remove('tamam')}},1300)}return r}
// satır içi onay: ilk tık sorar, ikinci tık yapar; 4 sn sonra eski haline döner
function onayli(b,soru,fn){const h0=b.innerHTML, sifirla=()=>{delete b.dataset.o;b.classList.remove('onay');b.innerHTML=h0};
  b.onclick=async e=>{e.stopPropagation();
    if(!b.dataset.o){b.dataset.o=1;b.classList.add('onay');b.innerHTML=`${soru}<b>${t('goz.evet')}</b>`;setTimeout(()=>b.isConnected&&b.dataset.o&&sifirla(),4000);return}
    sifirla();await fn()}}
const oyna=(el,kf,o)=>el&&!AZ.matches?el.animate(kf,o):null;

/* ---------- bildirimler (Sonner yığını) ---------- */
const TOST=[];
function tost(metin,{alt='',tur='',eylem=null,sure=4500}={}){
  const t=document.createElement('div');t.className='tost gir';
  t.innerHTML=`${tur==='hata'?ic('uyari'):tur==='canli'?'<i class="canlid"></i>':ic('check')}<div class="t">${esc(metin)}${alt?`<small>${esc(alt)}</small>`:''}</div>${eylem?`<button class="btn kucuk">${esc(eylem[0])}</button>`:''}<button class="xb" aria-label="${KAPAT}">${ic('x')}</button>`;
  $('#tostlar').appendChild(t);TOST.unshift(t);
  const kaldir=()=>{if(!t.isConnected)return;t.classList.add('cik');TOST.splice(TOST.indexOf(t),1);diz();setTimeout(()=>t.remove(),300)};
  if(eylem)t.querySelector('.btn').onclick=()=>{eylem[1]();kaldir()};
  t.querySelector('.xb').onclick=kaldir;
  let z=setTimeout(kaldir,sure);t.onmouseenter=()=>clearTimeout(z);t.onmouseleave=()=>z=setTimeout(kaldir,2000);
  const diz=()=>TOST.forEach((x,i)=>{x.style.setProperty('--i',i);x.style.zIndex=10-i;x.style.visibility=i>2?'hidden':''});
  requestAnimationFrame(()=>requestAnimationFrame(()=>{t.classList.remove('gir');diz()}));
}
const GORULEN_B=new Set();
function bildirimCiz(l){for(const b of l||[]){if(GORULEN_B.has(b.id))continue;GORULEN_B.add(b.id);
  tost(b.metin,{tur:b.tur==='hata'?'hata':'',eylem:b.tur==='hata'?[t('goz.goster'),()=>{sekme('inc',true);$('#hk').scrollIntoView()}]:PARTI_SON?[t('goz.goster'),()=>partiSec(PARTI_SON)]:null});
  api().bildirim_al?.(b.id)}}

/* ---------- link ekleme: yapıştır, sağ tık, sürükle, yaz ---------- */
function uc(metin){  // link kutudan Sırada listesine (parti varsa film şeridine) uçar
  const kay=$('#linkk');if(AZ.matches||!kay.offsetParent)return;
  const k=kay.getBoundingClientRect(), hed=(!$('#parti').hidden?$('#pserit'):$('#proc')).getBoundingClientRect();
  const u=document.createElement('div');u.className='ucan';u.textContent=adKisa(metin);document.body.appendChild(u);
  u.style.left=k.left+'px';u.style.top=(k.top+k.height/2-14)+'px';
  const dx=hed.left+Math.min(hed.width/2,120)-k.left-u.offsetWidth/2, dy=hed.top+20-k.top-k.height/2;
  u.animate([{transform:'none',opacity:1},{transform:`translate(${dx*.5}px,${dy*.5-30}px) scale(.8)`,opacity:1,offset:.55},{transform:`translate(${dx}px,${dy}px) scale(.3)`,opacity:0}],
    {duration:560,easing:'cubic-bezier(.4,0,.2,1)'}).onfinish=()=>u.remove()}
async function linkGonder(metin){
  const f=$('#ekle'), url=(metin.match(/https?:\/\/\S+/)||[''])[0];
  if(url){  // aynı link: sıradaysa satırı parlat, incelendiyse kartı göster
    const a=linkAnahtar(url), bek=[...(durum.bekleyenler||[]),...(durum.islenenler||[])].find(x=>linkAnahtar(x.ad||'')===a&&!x.tekrar);  // hatadan sonra bekleyen: yeniden eklemek hemen dener
    if(bek){tost(t('goz.zaten_sirada'),{alt:adKisa(url)});$$(`[data-oid="${bek.id}"]`).forEach(x=>{x.classList.remove('parla');void x.offsetWidth;x.classList.add('parla');setTimeout(()=>x.classList.remove('parla'),900)});$('#linkk').value='';return}
    const r=INC.find(x=>x.url&&linkAnahtar(x.url)===a);
    if(r){tost(t('goz.zaten_incelendi'),{alt:r.baslik,eylem:[t('goz.ac'),()=>detay(r.id)]});kartParla(r.id);$('#linkk').value='';return}}
  const ok=!!url&&await api().link_ekle(metin);
  f.classList.remove('ok','no'); void f.offsetWidth; f.classList.add(ok?'ok':'no'); $('#linkuy').hidden=!!ok;
  if(ok){const i=$('#linkk'),u=f.querySelector('.ic use');uc(url);i.value='';f.classList.remove('dolu');u.setAttribute('href','#check');clearTimeout(linkZ);
    linkZ=setTimeout(()=>{u.setAttribute('href','#link');f.classList.remove('ok')},1400);
    durumCiz(await api().durum())}
  else setTimeout(()=>{$('#linkuy').hidden=true;f.classList.remove('no')},2600);
}
let linkZ;
$('#ekle').onsubmit=e=>{e.preventDefault();linkGonder($('#linkk').value.trim())};
$('#linkk').addEventListener('input',e=>{$('#linkuy').hidden=true;$('#ekle').classList.remove('no');$('#ekle').classList.toggle('dolu',!!e.target.value)});
$('#linkk').addEventListener('paste',e=>{const t=e.clipboardData.getData('text');if(/^\s*https?:\/\//.test(t)){e.preventDefault();linkGonder(t.trim())}});
$('#linkk').addEventListener('contextmenu',async e=>{e.preventDefault();linkGonder(await api().pano())});
document.addEventListener('paste',e=>{if(Helm.gorunur('goz')&&!/INPUT|TEXTAREA|SELECT/.test(e.target.tagName))linkGonder(e.clipboardData.getData('text').trim())});
let derin=0;
document.addEventListener('dragenter',e=>{if(!Helm.gorunur('goz'))return;e.preventDefault();derin++;document.body.classList.add('surukle')});
document.addEventListener('dragleave',()=>{if(--derin<=0){derin=0;document.body.classList.remove('surukle')}});
// "kopyala" imleci yalnız Göz'de; başka sayfada sayfanın kendi sürüklemesine (Kumanda sıralama) dokunma, yoksa dosya bırakılamaz (webview açmasın)
document.addEventListener('dragover',e=>{if(Helm.gorunur('goz')){e.preventDefault();e.dataTransfer.dropEffect='copy'}else if(!e.defaultPrevented){e.preventDefault();e.dataTransfer.dropEffect='none'}});
document.addEventListener('drop',e=>{e.preventDefault();derin=0;document.body.classList.remove('surukle');if(!Helm.gorunur('goz'))return;
  linkGonder((e.dataTransfer.getData('text/uri-list')||e.dataTransfer.getData('text')).split('\n').find(x=>/^https?:/.test(x.trim()))||'')});

/* ---------- gezinme: başlıkta Bugün · İncelemeler · Profil · İşler (eski sekme adları uyumla eşlenir) ---------- */
const SEKME_ES={bugun:'bugun',sira:'bugun',inc:'inc',incelemeler:'inc',kan:'pro',pro:'pro',is:'is'};
const SEKME_AD={bugun:t('goz.sek_bugun'),inc:t('goz.sek_inc'),pro:t('goz.sek_pro'),is:t('goz.sek_is')}, SEKMELER=['bugun','inc','pro','is'];
// başlık hep "Göz" (tasarım v3); sekme adı yalnız seçicide
$('#gbas').dataset.l='kabuk.goz';$('#gbas').textContent=t('kabuk.goz');
function gecisOyna(el,yon){if(AZ.matches)return;[...el.querySelectorAll('[data-g]')].filter(e=>e.offsetParent).forEach((e,i)=>
  e.animate([{opacity:0,transform:`translateX(${yon*48}px)`},{opacity:1,transform:'none'}],{duration:520,delay:i*45,easing:'cubic-bezier(.2,.9,.2,1)',fill:'backwards'}))}
function sekme(v,yaz,ust=true){
  const g=SEKME_ES[v];if(!g)return;
  const yon=Math.sign(SEKMELER.indexOf(g)-SEKMELER.indexOf(GV))||1, degisti=g!==GV, gor=Helm.gorunur('goz');
  GV=g;$('#gseg')._sec(g,gor);$('.sayfa[data-sayfa=goz]').dataset.gv=g;
  if(degisti)kapa(true);
  if(ust)Helm.git('goz');
  $$('.gv').forEach(x=>x.classList.toggle('sel',x.id==='v-'+g));
  panelYer();
  if(g==='pro'){PRO_OYNA=degisti;profilCiz()} if(g==='is')isCiz(); if(g==='bugun'){gonCiz();heroCiz();giCiz();if(degisti)giOyna()}
  if(v==='kan'){KANAL='';kanalCiz();requestAnimationFrame(()=>$('#kank').scrollIntoView({block:'start'}))}
  if(degisti&&gor)gecisOyna($('#v-'+g),yon);
  if(degisti)seritS();
  if(yaz)api().ayar('sekme',g)}
Helm.seg($('#gseg'),v=>sekme(v,true));
Helm.seg($('#dizsec'),v=>{DIZ=v;kartCiz(true)});
document.addEventListener('click',e=>{const a=e.target.closest('[data-url]');if(a){e.preventDefault();e.stopPropagation();api().disari(a.dataset.url)}},true);
document.addEventListener('click',e=>{const a=e.target.closest('[data-ac]');if(a)api().ac(a.dataset.ac)});
document.addEventListener('click',async e=>{const b=e.target.closest('[data-iptal]');if(!b)return;e.stopPropagation();b.disabled=true;await api().iptal(b.dataset.iptal);durumCiz(await api().durum())});
document.addEventListener('click',async e=>{const b=e.target.closest('[data-oneal]');if(!b)return;e.stopPropagation();await bas(b,()=>api().sira_eylem('one_al',b.dataset.oneal));durumCiz(await api().durum())});
document.addEventListener('click',e=>{const b=e.target.closest('[data-geri]');if(!b)return;e.stopPropagation();const r=INC.find(x=>x.id===b.dataset.gid);if(!r)return;
  r.geri=r.geri===b.dataset.geri?'':b.dataset.geri; api().geri_bildirim(r.id,b.dataset.geri);
  $$(`[data-gid="${r.id}"]`).forEach(x=>{const s=x.dataset.geri===r.geri;x.classList.toggle('sel',s);x.setAttribute('aria-pressed',s)})});
// hata satırı (İncelemeler'deki kartlar ve Gönderilen): Yeniden dene / Kaldır
document.addEventListener('click',async e=>{const b=e.target.closest('[data-htek],[data-hsil]');if(!b)return;e.stopPropagation();
  await bas(b,()=>b.dataset.hsil?api().hata_sil(b.dataset.hsil):api().hata_tekrar(b.dataset.htek));INC_ANAHTAR='';await incCiz();durumCiz(await api().durum())});
$('#ara').addEventListener('input',e=>{ARA=e.target.value.trim().toLocaleLowerCase('tr');$('#temiz').hidden=!e.target.value;$('#arak').classList.toggle('dolu',!!e.target.value);kartCiz()});
$('#temiz').onclick=()=>{$('#ara').value='';ARA='';$('#temiz').hidden=true;$('#arak').classList.remove('dolu');kartCiz();$('#ara').focus()};
const seritS=()=>{const a=$('#arac');a.classList.toggle('son',a.scrollLeft+a.clientWidth>=a.scrollWidth-4);a.classList.toggle('kayik',a.scrollLeft>4)};
$('#arac').addEventListener('wheel',e=>{const a=$('#arac');if(a.scrollWidth>a.clientWidth&&Math.abs(e.deltaY)>Math.abs(e.deltaX)){a.scrollLeft+=e.deltaY;e.preventDefault()}},{passive:false});
$('#arac').addEventListener('scroll',seritS);addEventListener('resize',()=>{seritS();panelYer()});
$('#sw').onclick=async()=>{durumCiz(await api().anahtar(!durum.acik))};
/* cihazlar (QR, onay, izinler) uygulama düzeyinde: helm/cihaz.js; burada yalnız Ayarlar satırının özeti */
$('#a-cihaz').onclick=()=>Helm.cihazlarAc?.();
$('#ek-jeton').onclick=async()=>{const m=$('#ek-jeton .m2');m.textContent=await api().eklenti_jetonu()?t('ayar.kopyalandi_k'):t('ayar.kopyalanamadi_k');setTimeout(()=>m.textContent=t('ayar.kopyala_k'),1400)};
$('#klasor').onclick=()=>api().klasoru_ac();
$('#logac').onclick=()=>{$('#logk').hidden=!$('#logk').hidden;$('#logac').textContent=$('#logk').hidden?t('goz.gunluk'):KAPAT};
$('#logkop').onclick=e=>kopyala(e.currentTarget,(durum.olaylar||[]).join('\n'));
$('#yaprak').onclick=async()=>{durumCiz(await api().tasarruf(!durum.tasarruf.acik))};
$('#akis').onclick=e=>{const x=e.target.closest('[data-id]');if(x&&!e.target.closest('button'))detay(x.dataset.id)};
$('#g-kah').onclick=e=>{const f=e.target.closest('[data-id]');if(f)return detay(f.dataset.id);if(!$('#parti').hidden)return partiSec(PARTI_SON);sekme('inc',true)};
function kapa(sessiz){if(!$('#ort').classList.contains('ac'))return;$('#ort').classList.remove('ac');$$('.gc.sec').forEach(c=>c.classList.remove('sec'));panelYer();if(sessiz!==true)ONCEKI?.focus?.({preventScroll:true});ONCEKI=null}
// panel: İncelemeler'de geniş pencerede ızgaraya yer açar; öteki sekmelerde ve dar pencerede üstte yüzer
function panelYer(){const a=$('#ort').classList.contains('ac'), dok=a&&GV==='inc'&&innerWidth>1100;$('#v-inc').classList.toggle('panelli',dok);$('#ort').classList.toggle('yuz',a&&!dok)}
document.addEventListener('click',e=>{if(!$('#ort').classList.contains('ac'))return;const t=e.target;
  if(!t.isConnected||!t.closest('.sayfa[data-sayfa=goz]')||t.closest('#ort,.gc,button,a,input,label,select,textarea,[data-id],[role=button],.secbar'))return;kapa()});
function gez(y){const i=LISTE.findIndex(r=>r.id===$('#det').dataset.id), r=LISTE[i+y];if(r&&i>=0){detay(r.id);kartParla(r.id,true)}}
document.addEventListener('keydown',e=>{
  const ac=$('#ort').classList.contains('ac'), yaz=/INPUT|TEXTAREA|SELECT/.test(e.target.tagName);
  if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='f'){e.preventDefault();kapa();sekme('inc',true);$('#ara').focus();$('#ara').select();return}
  if(e.key==='Escape'){if(ac){e.preventDefault();kapa()}else if(SECIM.size){SECIM.clear();secimCiz()}return}
  if((e.key==='Enter'||e.key===' ')&&e.target.matches?.('.gc[data-id]')){e.preventDefault();detay(e.target.dataset.id);return}
  if((e.key==='Enter'||e.key===' ')&&e.target.id==='parti'){e.preventDefault();partiSec(PARTI_SON);return}
  if(ac&&!yaz&&Helm.gorunur('goz')&&(e.key==='ArrowLeft'||e.key==='ArrowRight')){e.preventDefault();gez(e.key==='ArrowRight'?1:-1)}
});
function once(ts){if(!ts)return '';const s=Math.round(Date.now()/1000-ts);
  return s<60?t('goz.once_simdi'):s<3600?t('goz.once_dk',{n:Math.floor(s/60)}):s<86400?t('goz.once_sa',{n:Math.floor(s/3600)}):t('goz.once_gun',{n:Math.floor(s/86400)})}

/* ---------- Sırada: işlenenler (adım şeridi) + bekleyenler ---------- */
const ADIM=[['indir',t('goz.d_indiriliyor')],['dokum',t('goz.d_dinleniyor')],['incele',t('goz.d_inceleniyor')]];
const xb=id=>`<button class="xb" data-iptal="${esc(id)}" aria-label="${t('goz.iptal')}" title="${t('goz.iptal')}">${ic('x')}</button>`;
function urlTur(u){const h=(u||'').toLowerCase();return /\/shorts\//.test(h)?['Short','reel']:/instagram\.com\/(reel|p)\//.test(h)?['Reel','reel']:/tiktok/.test(h)?['TikTok','reel']:/youtu/.test(h)?['Video','play']:/github\.com/.test(h)?['Repo','repo']:/^https?:/.test(h)?['Makale','doc']:['','foto']}
function urlKim(u){try{const x=new URL(u),y=x.pathname.split('/').filter(Boolean);const v=x.searchParams.get('v');const h=x.hostname.replace(/^(www|m)\./,'').replace(/\.(com|net|org|io)$/,'');
  return {ad:v||y.at(-1)||h,host:h}}catch{return {ad:u||'',host:''}}}
const CIZ_SIRA=`<svg class="ciz" viewBox="0 0 190 120"><rect x="60" y="22" width="70" height="86" rx="10"/><path d="M80 52h30M80 64h22M80 76h26"/><path d="M95 2v10M84 6l11 6 11-6"/></svg>`;
const CIZ_GON=`<svg class="ciz" viewBox="0 0 190 120"><path d="M20 60h150" stroke-dasharray="3 6"/><rect x="38" y="44" width="24" height="32" rx="5"/><rect x="83" y="44" width="24" height="32" rx="5"/><rect x="128" y="44" width="24" height="32" rx="5"/></svg>`;
function birHTML(s){
  const a=s.adimlar||{}, i=ADIM.findIndex(x=>x[0]===s.adim), ad=ADIM[i]?.[1]||DURUM_AD.geldi, adTr=['İndiriliyor','Dinleniyor','İnceleniyor'][i]||'Geldi', b0=a[s.adim]?.bilgi||'', bilgi=b0.toLocaleLowerCase('tr').startsWith(adTr.slice(0,5).toLocaleLowerCase('tr'))?'':b0;  // karşılaştırma arka uçtan gelen Türkçe bilgiyle
  const ti=s.tur==='link'?urlTur(s.ad)[1]:s.tur==='foto'?'foto':'play', k=s.tur==='link'?adKisa(s.ad):s.ad||s.tur;
  return `<div class="satir isi" data-oid="${esc(s.id)}"><span class="kk">${ic(ti)}</span><div class="metin"><div class="m1${s.istek?'':' mono'}" title="${esc(s.ad||s.tur)}">${esc(s.istek||k)}</div>
    <div class="asama">${ADIM.map(([k],j)=>`<i class="${a[k]?.bitti?'ok':j===i?'on':''}"></i>`).join('')}</div></div>
    <span class="deger mono">${s.iptal?t('goz.iptal_ediliyor'):esc(ad)}${bilgi?' · '+esc(bilgi):''}</span>${s.id&&!s.iptal?xb(s.id):''}</div>`;
}
function procHTML(d){
  const l=d.islenenler||[], b=d.bekleyenler||[];
  let h=l.map(birHTML).join('');
  h+=b.slice(0,6).map((x,j)=>{const tu=x.tur==='link'?urlTur(x.ad):['','phone'], k=x.tur==='link'?urlKim(x.ad):{ad:x.ad||x.tur,host:t('goz.telefon')};
    return `<div class="satir bek" data-oid="${esc(x.id)}"><span class="kk">${ic(x.tur==='link'?'link':tu[1])}</span><div class="metin"><div class="m1${x.istek?'':' mono'}" title="${esc(x.ad)}">${esc(x.istek||(x.tur==='link'?adKisa(x.ad):k.ad))}</div><div class="m2 mono">${esc([k.host,turAd(tu[0])].filter(Boolean).join(' · '))}</div></div>
      <span class="g-eylem">${j?`<button class="xb" data-oneal="${esc(x.id)}" aria-label="${t('goz.one_al')}" title="${t('goz.one_al')}">${ic('onceal')}</button>`:''}${xb(x.id)}</span></div>`}).join('');
  if(b.length>6)h+=`<div class="satir"><span class="kk mono">+${b.length-6}</span></div>`;
  if(d.dogrulama)h+=`<div class="satir"><span class="kk"><i class="g-dgr"></i></span><div class="metin"><div class="m1">${t('goz.dogrulaniyor')}</div></div><span class="deger mono">${esc(d.dogrulama)}</span></div>`;
  if(d.son_hata)h+=`<div class="g-hata">${ic('uyari')}<span>${esc(d.son_hata)}</span></div>`;
  if(!h&&d.acik)h=`<div class="bosd">${CIZ_SIRA}<b>${d.duraklatildi?t('goz.duraklatildi'):t('goz.sira_bos')}</b></div>`;
  return h;
}

/* ---------- kahraman: son parti (sayaç + film şeridi) ya da bugünün incelemeleri ---------- */
let PARTI_SON=null, PARTI_IMZA='', PARTI_KAPALI=localStorageOku('partiKapali'), BFILM='';
function localStorageOku(k){try{return localStorage.getItem(k)||''}catch{return ''}}
function localStorageYaz(k,v){try{localStorage.setItem(k,v)}catch{}}
const hash=s=>[...s].reduce((a,c)=>(a*31+c.charCodeAt(0))|0,0);
function partiSay(p){const s={geldi:0,isleniyor:0,hazir:0,tekrar:0,hata:0,iptal:0};
  for(const o of p.ogeler||[]){if(CANLI.has(o.durum))s.isleniyor++;else if(o.durum in s)s[o.durum]++;else s.geldi++}return s}
function sayYaz(el,v){v=String(v);if(el.textContent===v)return;el.textContent=v;
  oyna(el,[{transform:'translateY(30%)',opacity:0},{transform:'none',opacity:1}],{duration:300,easing:'cubic-bezier(.16,1,.3,1)'})}
// film: var olan kare yerinde kalır (img yeniden çözülmez, banyo yeniden oynamaz); yeni gelen yukarıdan düşer
function filmCiz(p,top){
  const el=$('#pserit'), imza=p.id+top+p.ogeler.map(o=>o.oid+o.durum+(o.inceleme||'')).join();
  if(imza===PARTI_IMZA)return;const ilkC=el.dataset.p!==p.id;PARTI_IMZA=imza;
  if(ilkC){el.innerHTML='';el.dataset.p=p.id}
  el.classList.toggle('ince-s',top>6);el.classList.toggle('cok',top>30);
  const var_=new Map([...el.querySelectorAll('.fk[data-oid]')].map(x=>[x.dataset.oid,x])), tut=new Set();
  p.ogeler.forEach(o=>{let f=var_.get(o.oid);const taze=!f;
    if(taze){f=document.createElement('i');f.className='fk';f.dataset.oid=o.oid;el.insertBefore(f,el.querySelector('.fk.bos'))}
    if(f.dataset.d!==o.durum){f.dataset.d=o.durum;f.replaceChildren();
      if(o.durum==='hazir'&&o.inceleme){const im=new Image();im.alt='';im.decoding='async';im.onerror=()=>im.remove();im.src=kare(o.inceleme,1);f.append(im)}}
    f.title=`${DURUM_AD[o.durum]||o.durum} · ${adKisa(o.ad||o.tur)}`;tut.add(o.oid);
    if(taze&&!ilkC&&gorulen)oyna(f,[{opacity:0,transform:'translateY(-22px) scale(.9)'},{opacity:1,transform:'none'}],{duration:480,easing:'cubic-bezier(.34,1.3,.64,1)'})});
  var_.forEach((f,k)=>{if(!tut.has(k))f.remove()});
  const bn=Math.max(0,top-p.ogeler.length), mev=[...el.querySelectorAll('.fk.bos')];
  for(let i=mev.length;i<bn;i++)el.insertAdjacentHTML('beforeend','<i class="fk bos"></i>');mev.slice(bn).forEach(x=>x.remove());
}
function partiCiz(p){
  const kutu=$('#parti');PARTI_SON=p?.id||null;
  const goster=p&&(p.ogeler||[]).length&&Math.max(p.toplam||0,p.ogeler.length)>1&&(!p.bitti||PARTI_KAPALI!==p.id)&&!durumBos();
  kutu.hidden=!goster;$('#g-kah').classList.toggle('sec',!!goster&&PARTI_F===p.id);heroCiz();if(!goster)return;
  const s=partiSay(p), top=Math.max(p.toplam||0,p.ogeler.length), bitti=s.hazir+s.tekrar+s.hata+s.iptal, canli=!p.bitti;
  const gelis=canli&&(p.ogeler.length<top||!bitti&&!s.isleniyor);
  sayYaz($('#psay'),canli?(gelis?p.ogeler.length:bitti):s.hazir);
  $('#ptop').textContent=canli?'/'+top:'';
  $('#pit').textContent=!canli?t('goz.pit_inceleme'):gelis?t('goz.pit_geldi'):s.isleniyor?t('goz.pit_inceleniyor'):t('goz.sirada_k');
  $('#pdur').innerHTML=canli?[durum.duraklatildi?`<b>${t('goz.duraklatildi')}</b>`:'',p.kalan_sn?`<span>${sure(p.kalan_sn)}</span>`:'',p.maliyet?`<span>${para(p.maliyet)}</span>`:''].filter(Boolean).join('')||`<span>${t('goz.son_parti_k')}</span>`
    :`<span>${t('goz.son_parti_x',{x:esc(once(p.son))})}</span>`;
  filmCiz(p,top);
  const parca=[s.hazir&&`<span><b>${s.hazir}</b> ${t('goz.hazir')}</span>`,s.tekrar&&`<span><b>${s.tekrar}</b> ${t('goz.tekrar')}</span>`,s.hata&&`<span><b>${s.hata}</b> ${t('goz.hata')}</span>`,!canli&&p.maliyet&&`<span>${para(p.maliyet)}</span>`].filter(Boolean);
  const yar=!canli?projeOzet(p):'';
  $('#pbilgi').innerHTML=(yar?`<span class="proj">${esc(yar)}</span>`:'')+parca.join('');
  const eyl=canli?`<button class="hapd yuv" data-pe="${durum.duraklatildi?'devam':'duraklat'}" title="${durum.duraklatildi?t('goz.devam'):t('goz.duraklat')}" aria-label="${durum.duraklatildi?t('goz.devam'):t('goz.duraklat')}">${ic(durum.duraklatildi?'oynat':'duraklat')}</button><button class="hapd yuv" id="hepiptal" title="${t('goz.hepsini_iptal')}" aria-label="${t('goz.hepsini_iptal')}">${ic('x')}</button>`
    :`<button class="hapd yuv" data-pe="kapat" title="${KAPAT}" aria-label="${KAPAT}">${ic('x')}</button>`;
  if($('#peylem').dataset.h!==eyl){$('#peylem').innerHTML=eyl;$('#peylem').dataset.h=eyl;
    $$('#peylem [data-pe]').forEach(b=>b.onclick=async e=>{e.stopPropagation();const a=b.dataset.pe;
      if(a==='kapat'){PARTI_KAPALI=PARTI_SON;localStorageYaz('partiKapali',PARTI_SON);if(PARTI_F)partiSec(PARTI_F);partiCiz(p);return}
      await bas(b,()=>api().sira_eylem(a,''));durumCiz(await api().durum())});
    if($('#hepiptal'))onayli($('#hepiptal'),t('goz.hepsi'),async()=>{await api().sira_eylem('hepsini_iptal','');durumCiz(await api().durum())})}
}
// parti yokken: bugünün incelemeleri ve son altı kare
function heroCiz(){
  const goster=$('#parti').hidden;$('#pbos').hidden=!goster;if(!goster)return;
  const bugun=gunStr(new Date()), gor=INC.filter(r=>!r.gizli).sort((a,b)=>b.tarih.localeCompare(a.tarih)), n=gor.filter(r=>r.tarih.slice(0,10)===bugun).length;
  sayYaz($('#bsay'),n);
  $('#bdur').innerHTML=gor.length?`<span>${n?t('goz.bugun_k'):gunAd(gor[0].tarih)} · ${t('goz.son_k',{x:esc(once(tsn(gor[0].tarih)))})}</span>`:'<span>—</span>';
  const l=gor.filter(r=>r.kare).slice(0,6), imza=l.map(r=>r.id).join();
  if(imza===BFILM&&$('#bfilm').children.length)return;BFILM=imza;
  $('#bfilm').innerHTML=l.map(r=>`<i class="fk" data-d="hazir" data-id="${esc(r.id)}" title="${esc(r.baslik)}"><img src="${esc(kare(r.id,1))}" alt="" decoding="async" data-sil></i>`).join('')+'<i class="fk bos"></i>'.repeat(6-l.length);
}
// "15'in 6'sı Shorts fabrikası için": parti incelemelerinde en çok anılan proje
function projeOzet(p){const ids=new Set(p.ogeler.filter(o=>o.inceleme).map(o=>o.inceleme)), say={};
  INC.filter(r=>ids.has(r.id)).forEach(r=>{const x=projeBul(r);if(x)say[x]=(say[x]||0)+1});
  const [en,n]=Object.entries(say).sort((a,b)=>b[1]-a[1])[0]||[];return en?t(n===1?'goz.proje_ozet_1':'goz.proje_ozet',{p:en,n}):''}
function partiSec(id){PARTI_F=PARTI_F===id?'':id;if(PARTI_F)sekme('inc',true);kartCiz(true);partiCiz(durum.parti);if(PARTI_F)$('#govde').scrollTo({top:0})}

/* ---------- haftanın irisi (Bugün) ve çubukları (Profil): bu hafta Pzt-Paz, bugün kırmızı ---------- */
const GUNLER=[t('goz.g_pzt'),t('goz.g_sal'),t('goz.g_car'),t('goz.g_per'),t('goz.g_cum'),t('goz.g_cmt'),t('goz.g_paz')];
function haftaSay(){const n=new Date(), g=(n.getDay()+6)%7, bas=new Date(n.getFullYear(),n.getMonth(),n.getDate()-g), v=[0,0,0,0,0,0,0];
  INC.forEach(r=>{if(r.gizli)return;const i=Math.round((new Date(r.tarih.slice(0,10)+'T00:00:00')-bas)/864e5);if(i>=0&&i<7)v[i]++});return {v,g}}
let GI_V=[], GI_IMZA='';
function giCiz(){const {v,g}=haftaSay(), imza=v.join()+g;if(imza===GI_IMZA)return;GI_IMZA=imza;GI_V=v;
  const D=360/7, rad=a=>(a-90)*Math.PI/180, p=(r,a)=>[(r*Math.cos(rad(a))).toFixed(1),(r*Math.sin(rad(a))).toFixed(1)];
  let h='<circle class="hl" r="128"/><circle class="hl" r="44" style="stroke-dasharray:2 5"/>', s=0;
  v.forEach((n0,d)=>{const n=Math.min(n0,24), a0=d*D+4, sp=D-8;let lf='';  // ponytail: dilim başına en çok 24 lif; sayı üstüne gelince yazılır
    for(let j=0;j<n;j++){const a=a0+(j+.5)*sp/n, r2=88+((s*37+j*53)%34);s++;const [x1,y1]=p(48,a), [x2,y2]=p(r2,a);lf+=`<path class="lf" pathLength="1" d="M${x1} ${y1}L${x2} ${y2}"/>`}
    const [w1,w2]=[p(40,a0-4),p(130,a0-4)], [w3,w4]=[p(130,a0+D-4),p(40,a0+D-4)], [tx,ty]=p(141,a0+sp/2);
    h+=`<g class="dl${d===g?' bg':''}" data-d="${d}"><path class="vur" d="M${w1}L${w2}A130 130 0 0 1 ${w3}L${w4}A40 40 0 0 0 ${w1}Z"/>${lf}<text class="gn" x="${tx}" y="${ty}">${GUNLER[d]}</text></g>`});
  h+=`<circle class="ic-h" r="34"/><g id="gi-bebek"><rect class="bb" x="-9" y="-19" width="18" height="38" rx="9"/><circle class="pr" cx="3.5" cy="-10" r="2.6"/></g>`;
  $('#gi').innerHTML=h;$('#gi-n').textContent=v.reduce((a,b)=>a+b,0)}
function giOyna(){if(AZ.matches)return;const lf=$$('#gi .lf');lf.forEach((l,i)=>{l.style.strokeDasharray='1 1';l.animate([{strokeDashoffset:1},{strokeDashoffset:0}],{duration:560,delay:180+i*10,easing:'cubic-bezier(.2,.9,.2,1)',fill:'backwards'})});
  $('#gi .bb')?.animate([{transform:'scaleY(.05)'},{transform:'scaleY(1.12)',offset:.6},{transform:'none'}],{duration:520,delay:260+lf.length*10,easing:'cubic-bezier(.2,.9,.2,1)',fill:'backwards'})}
$('#gi').addEventListener('click',()=>{if(AZ.matches)return;$('#gi .bb')?.animate([{transform:'none'},{transform:'scaleY(.06)',offset:.3},{transform:'scaleY(1.1)',offset:.65},{transform:'none'}],{duration:420,easing:'cubic-bezier(.2,.9,.2,1)'})});
$('#gi').addEventListener('pointerover',e=>{const g=e.target.closest('.dl');if(!g)return;$('#gi').classList.add('sec');const d=+g.dataset.d;$('#gi-n').textContent=`${GUNLER[d]} · ${GI_V[d]}`});
$('#gi').addEventListener('pointerleave',()=>{$('#gi').classList.remove('sec');$('#gi-n').textContent=GI_V.reduce((a,b)=>a+b,0)});
// bebek imleci izler (yalnız Bugün görünürken)
$('.sayfa[data-sayfa=goz]').addEventListener('pointermove',e=>{if(GV!=='bugun'||AZ.matches)return;const b=$('#gi-bebek'), sv=$('#gi');if(!b||!sv.offsetParent)return;const r=sv.getBoundingClientRect();
  const dx=e.clientX-(r.left+r.width/2), dy=e.clientY-(r.top+r.height/2), L=Math.hypot(dx,dy)||1, k=Math.min(14,L/16);b.style.transform=`translate(${(dx/L*k).toFixed(1)}px,${(dy/L*k).toFixed(1)}px)`});
$('.sayfa[data-sayfa=goz]').addEventListener('pointerleave',()=>{const b=$('#gi-bebek');if(b)b.style.transform=''});
function haftaCiz(){const {v,g}=haftaSay(), m=Math.max(1,...v);
  $('#hafta-p').innerHTML=GUNLER.map((a,i)=>`<div title="${a} · ${v[i]}"><b><i class="${i===g?'bugun':''}" style="height:${v[i]/m*100}%"></i></b><span>${a}</span></div>`).join('');$('#hp-n').textContent=v.reduce((a,b)=>a+b,0)}

/* ---------- durum ---------- */
function durumBos(){return !durum.acik||!!durum.api}
// canlı adacık: inceleme sürerken (başka sayfadayken) halka + n/toplam (parti) ya da iş sayısı; açınca adım + sıra. Bitince kalkar.
function gozAda(d){
  const l=d?.islenenler||[], b=d?.bekleyenler||[];
  if(!d?.acik||!l.length){Helm.ada('goz',null);return}
  const p=d.parti, ps=p&&!p.bitti?partiSay(p):null, pt=p?Math.max(p.toplam||0,(p.ogeler||[]).length):0, sayac=ps&&pt>1, bit=sayac?ps.hazir+ps.tekrar+ps.hata+ps.iptal:0;
  Helm.ada('goz',{sayfa:'goz',ikon:'goz',deger:sayac?`${bit}/${pt}`:String(l.length+b.length),...(sayac?{p:bit/pt}:{}),
    baslik:d.duraklatildi?t('goz.duraklatildi'):DURUM_AD[ADIM_DURUM[l[0].adim]]||t('goz.inceliyor'),alt:b.length?t('goz.n_sirada',{n:b.length}):''});
}
function durumCiz(d){
  durum=d;
  gozAda(d);
  if(d.kurulum&&!KUR_SORDU)kurulumAc();
  if(ilk){ilk=false;sekme(SEKME_ES[d.ayar?.sekme]||'bugun',false,false);if(d.kaldigi_yer)tost(t(d.kaldigi_yer===1?'goz.kaldigi_yer_1':'goz.kaldigi_yer',{n:d.kaldigi_yer}),{tur:'canli'})}
  const l=d.islenenler||[], b=d.bekleyenler||[], isliyor=!!l.length;
  $('#app').classList.toggle('off',!d.acik);$('#app').classList.toggle('isliyor',d.acik&&isliyor);$('#app').classList.toggle('hatali',!!(d.hata||d.api));
  const p=d.parti, ps=p&&!p.bitti?partiSay(p):null, pt=p?Math.max(p.toplam||0,(p.ogeler||[]).length):0;
  const adim=isliyor?DURUM_AD[ADIM_DURUM[l[0].adim]]||'':'', sayac=ps&&pt>1;  // sayaç yoksa adım başlığa çıkar, altta tekrar etmez
  $('#baslik').textContent=!d.acik?t('goz.kapali'):d.api?t('goz.api_hatasi'):d.duraklatildi?t('goz.duraklatildi'):isliyor?(sayac?`${ps.hazir+ps.tekrar+ps.hata+ps.iptal}/${pt}`:adim||t('goz.inceliyor')):t('goz.dinliyor');
  $('#alt').textContent=d.hata?d.hata:!d.acik?'':isliyor?[sayac?adim:'',b.length?t('goz.n_sirada',{n:b.length}):''].filter(Boolean).join(' · ')
    :[d.ad,d.ipler[0]||t('goz.ag_yok'),p?.son?t('goz.son_parti',{x:once(p.son)}):''].filter(Boolean).join(' · ');
  $('#gnok').classList.toggle('sonuk',!d.acik||!!d.api);
  const kal=d.anahtar_kalan==null?null:Math.ceil(d.anahtar_kalan), uy=d.api||(kal!=null&&kal<=3?t(Math.max(kal,0)===1?'goz.api_gun_1':'goz.api_gun',{n:Math.max(kal,0)}):'');
  $('#apih').innerHTML=uy?ic('uyari')+esc(uy):''; $('#apih').hidden=!uy;
  $('#a-api').textContent=d.api||(kal!=null?t(Math.max(kal,0)===1?'goz.gun_kaldi_1':'goz.gun_kaldi',{n:Math.max(kal,0)}):t('goz.hazir'));
  $('#a-api').classList.toggle('uyr',!!uy);
  $('#a-mal').textContent=d.ay_maliyet!=null?para(d.ay_maliyet)||'$0':'—';
  const e=d.eslesme||{}, bek=(e.bekleyen||[]).length;
  Helm.cihazVeri?.(d);
  $('#a-tel2').textContent=bek?t('goz.n_onay_bekliyor',{n:bek}):e.var?(e.kimlik.split(', ')[1]||e.kimlik):t('goz.telefon_yok_k');
  const ek=d.eklenti||{};
  $('#a-chr').textContent=ek.bagli?t('goz.bagli')+(ek.zaman?' · '+once(ek.zaman):''):ek.zaman?t('goz.son_k',{x:once(ek.zaman)}):t('goz.bagli_degil');
  const ts=d.tasarruf||{};
  $('#yaprak').classList.toggle('on',!!ts.acik);
  $('#yaprak2').textContent=ts.acik?t('goz.tasarruf'):'';
  $('#yaprak').title=ts.acik?t('goz.tasarruf_acik'):t('goz.tasarruf_kapali');
  $('#sw').classList.toggle('on',!!d.acik);
  $('#a-pc').textContent=d.ad;
  $('#a-pc2').textContent=(d.ipler.join(', ')||'-')+' · '+d.port;
  const n=Math.max(d.sira,b.length)+l.length;
  $('#n-sira').textContent=n||'';
  const ph=procHTML(d); if($('#proc').dataset.h!==ph){$('#proc').innerHTML=ph;$('#proc').dataset.h=ph}
  const se=b.length||l.length?`<button class="hapd yuv" data-se="${d.duraklatildi?'devam':'duraklat'}" title="${d.duraklatildi?t('goz.devam'):t('goz.duraklat')}" aria-label="${d.duraklatildi?t('goz.devam'):t('goz.duraklat')}">${ic(d.duraklatildi?'oynat':'duraklat')}</button><button class="hapd yuv" id="sirahep" title="${t('goz.hepsini_iptal')}" aria-label="${t('goz.hepsini_iptal')}">${ic('x')}</button>`:'';
  if($('#sira-eylem').dataset.h!==se){$('#sira-eylem').innerHTML=se;$('#sira-eylem').dataset.h=se;
    $$('#sira-eylem [data-se]').forEach(x=>x.onclick=async()=>{await bas(x,()=>api().sira_eylem(x.dataset.se,''));durumCiz(await api().durum())});
    if($('#sirahep'))onayli($('#sirahep'),t('goz.hepsi'),async()=>{await api().sira_eylem('hepsini_iptal','');durumCiz(await api().durum())})}
  durumBosCiz();
  partiCiz(p);
  bildirimCiz(d.bildirimler);
  const lg=(d.olaylar||[]).slice().reverse().map(x=>/hata|[iİ]ndirilemedi/i.test(x)?`<div class="vur">${esc(x)}</div>`:`<div>${esc(x)}</div>`).join('');
  if($('#log').dataset.h!==lg){$('#log').innerHTML=lg;$('#log').dataset.h=lg}
  if(GV==='bugun')gonCiz();
}
// kapalı / API hatası: Bugün ve İncelemeler yerine çizimli durum (Profil ve İşler açık kalır)
const CIZ_KAPALI=`<svg class="ciz" viewBox="0 0 190 120"><rect x="58" y="22" width="44" height="72" rx="9" transform="rotate(-8 80 58)"/><rect x="88" y="20" width="44" height="72" rx="9"/><path d="M96 54c6 5 22 5 28 0"/><path d="M98 61l-3 5M110 63v6M122 61l3 5"/></svg>`;
const CIZ_API=`<svg class="ciz" viewBox="0 0 190 120"><circle cx="74" cy="70" r="18"/><circle cx="74" cy="70" r="5"/><path d="M87 57l18-18 7 7-5 5 6 6-6 6-6-6-5 5"/><path d="M118 32l9-9M124 44l12-2M112 22l2-12" stroke-dasharray="2 4"/></svg>`;
const CIZ_BOS=`<svg class="ciz" viewBox="0 0 190 120"><rect x="52" y="20" width="56" height="76" rx="9" transform="rotate(-10 80 58)"/><rect x="82" y="20" width="56" height="76" rx="9" transform="rotate(8 110 58)"/><path d="M78 62c10-14 34-14 44 0-10 14-34 14-44 0z"/><circle cx="100" cy="62" r="5"/></svg>`;
function durumBosCiz(){const d=durum;let h='';
  if(!d.acik)h=`<div class="bosd">${CIZ_KAPALI}<b>${t('goz.goz_kapali')}</b><button class="hapd buyuk kir" id="acb">${t('goz.ac_ac')}</button></div>`;
  else if(d.api)h=`<div class="bosd">${CIZ_API}<b>${t('goz.api_calismiyor')}</b><span class="mono">${esc(d.api)}</span><button class="hapd buyuk" data-git="ayarlar">${t('kabuk.ayarlar')}</button></div>`;
  $('.sayfa[data-sayfa=goz]').classList.toggle('kapali-g',!!h);
  document.querySelector('.rd[data-s=goz]')?.classList.toggle('sonuk',!d.acik);  // kapalıyken raydaki gözün kırmızı özü yanmaz
  if($('#durumbos').dataset.h===h)return;$('#durumbos').dataset.h=h;$('#durumbos').innerHTML=h;
  if($('#acb'))$('#acb').onclick=async()=>durumCiz(await api().anahtar(true));
  $$('#durumbos [data-git]').forEach(x=>x.onclick=()=>Helm.git(x.dataset.git));
  kartCiz();
}

/* ---------- Gönderilen: bugün gelenler (hazır · işleniyor · hata · sırada) ---------- */
function gonCiz(){
  const bugun=gunStr(new Date()), d=durum, l=d.islenenler||[], b=d.bekleyenler||[];
  const hz=INC.filter(r=>r.tarih.slice(0,10)===bugun&&!r.gizli), ht=HATA.filter(h=>(h.tarih||'').slice(0,10)===bugun), tk=(d.parti?.ogeler||[]).filter(o=>o.durum==='tekrar');
  const sr=Math.max(d.sira||0,b.length), say=[[hz.length,t('goz.hazir'),'var(--yesil-n)'],[l.length,t('goz.isleniyor'),'var(--vurgu-z)'],[ht.length,t('goz.hata'),'var(--turuncu-n)'],[sr,t('goz.sirada_k'),'var(--dolgu)']];
  const top=hz.length+l.length+ht.length+sr+tk.length;
  $('#gon-n').textContent=top||'';
  const bar=top?`<div class="g-parca">${say.filter(x=>x[0]).map(([n,,c])=>`<i style="--f:${n};background:${c}"></i>`).join('')}</div><div class="g-lej">${say.map(([n,a,c])=>`<span><i style="background:${c}"></i><b>${n}</b> ${a}</span>`).join('')}${tk.length?`<span><b>${tk.length}</b> ${t('goz.tekrar')}</span>`:''}</div>`:'';
  if($('#gon-bar').dataset.h!==bar){$('#gon-bar').innerHTML=bar;$('#gon-bar').dataset.h=bar}
  const sat=[...hz.map(r=>[r.tarih,`<div class="satir ak" data-id="${esc(r.id)}"><span class="kk">${r.kare?`<img src="${esc(kare(r.id,1))}" alt="" loading="lazy" decoding="async">`:ic(TUR_IC[r.tur]||'link')}</span><div class="metin"><div class="m1">${esc(r.baslik)}</div><div class="m2">${esc(r.kanal)} · ${esc(saat(r.tarih))}${yarar(r)?' · ':''}${puan3(r)}</div></div><span class="gumus">${ic('check')}</span></div>`]),
    ...ht.map(h=>[h.tarih||'',`<div class="satir ak"><span class="kk">${ic('link')}</span><div class="metin"><div class="m1 mono">${esc(adKisa(h.url||t('goz.gonderi_tek')))}</div><div class="m2 kir">${esc(h.sebep||t('goz.hata'))}</div></div>${h.url||h.dosya?`<button class="hapd" data-htek="${esc(h.id)}">${ic('tekrar','width:15px;height:15px')}${t('goz.tekrar_dene')}</button>`:''}</div>`]),
    ...tk.map(o=>['',`<div class="satir ak"${o.inceleme?` data-id="${esc(o.inceleme)}"`:''}><span class="kk">${ic('tekrar')}</span><div class="metin"><div class="m1 mono">${esc(adKisa(o.ad||''))}</div><div class="m2">${t('goz.tekrar')}</div></div></div>`])]
    .sort((a,b)=>b[0].localeCompare(a[0])).slice(0,6);
  const h=sat.length?sat.map(x=>x[1]).join(''):`<div class="bosd">${CIZ_GON}<b>${t('goz.henuz_yok')}</b></div>`;
  if($('#akis').dataset.h!==h){$('#akis').innerHTML=h;$('#akis').dataset.h=h}
}

/* ---------- kartlar ---------- */
const GERI=[['ilham','spark',t('goz.ilham')],['yarar','bookmark',t('goz.ise_yarar')],['yanlis','flag',t('goz.yanlis')]];
const geriHTML=(r,yazi)=>`<div class="${yazi?'gbs':'hizli'}">${GERI.map(([t,i,ad])=>`<button class="gb${r.geri===t?' sel':''}" data-geri="${t}" data-gid="${esc(r.id)}" title="${ad}" aria-label="${ad}" aria-pressed="${r.geri===t}">${ic(i)}${yazi?ad:''}</button>`).join('')}</div>`;
const rozet=`<span title="${t('goz.rozet')}">${ic('leaf')}</span>`;
const olumsuz=t=>/^\s*(hayır|pek |doğrudan değil|yok\b|şimdilik hayır|işe yaramaz|yaramaz)/i.test(t||'');
const YD=['',t('goz.yd_zayif'),t('goz.yd_dolayli'),t('goz.yd_dogrudan')];
// puan her yerde n/3 (işe yarama derecesi); olumsuzsa gösterilmez
const puan3=(r,buyuk)=>{const y=yarar(r);if(!y)return '';const ad=`${y.n}/3 · ${y.d}${y.p.length?' · '+y.p.join(', '):''}`;
  return buyuk?`<span class="puan3 buyuk" title="${esc(ad)}"><b>${y.n}</b><span>/3</span></span>`:`<span class="puan3${y.n<2?' m':''}" title="${esc(ad)}">${y.n}/3</span>`};
const EK_PROJ=['Keskin','The Other Name'], KISA_P={'Shorts fabrikası':'Shorts'};
function yarar(r){const t=r.bolum.yarar||r.bolum.fikir||'';if(!t||olumsuz(t))return null;const k=t.toLocaleLowerCase('tr');
  const p=[...PROJ.filter(x=>x!=='Genel'),...EK_PROJ].filter(x=>k.includes(x.toLocaleLowerCase('tr'))).map(x=>KISA_P[x]||x).slice(0,3);
  const n=/^\s*(genel|belki|pek)/i.test(t)?1:/^\s*(kısmen|dolaylı)/i.test(t)||/dolaylı/i.test(t.slice(0,60))?2:3;return {n,d:YD[n],p}}
function projeBul(r){const t=(r.bolum.yarar||r.bolum.fikir||'');if(!t||olumsuz(t))return '';const k=t.toLocaleLowerCase('tr');return PROJ.find(p=>p!=='Genel'&&k.includes(p.toLocaleLowerCase('tr')))||''}
const puan=r=>(r.geri==='yarar'?4:r.geri==='ilham'?3:r.geri==='yanlis'?-4:0)+(projeBul(r)?2:0)+((r.bolum.yarar||r.bolum.fikir)&&!olumsuz(r.bolum.yarar)?1:0);
function kartHTML(r){
  const k=r.kare, im=k?`<img src="${esc(kare(r.id,1))}" alt="" loading="lazy" decoding="async">`:`<span class="yok">${ic(TUR_IC[r.tur]||'link')}</span>`;
  const ta=turAd(r.tur), tur=r.uzun&&!['Makale','Repo'].includes(r.tur)?ta+t('goz.uzun_k'):ta;
  return imzali(`<div class="gc${SECIM.has(r.id)?' secili':''}${$('#det').dataset.id===r.id&&$('#ort').classList.contains('ac')?' sec':''}" role="button" tabindex="0" data-id="${esc(r.id)}" data-k="${esc(k)}" aria-label="${esc(r.baslik)}"><div class="kare">${im}<span class="etk">${esc(tur)}</span><span class="etk sure">${r.dogrulaniyor?`<i class="g-dgr" title="${t('goz.dogrulaniyor_k')}"></i>`:''}${r.hafif?rozet:''}${r.kaynak&&KAY_IC[r.kaynak]?`<span title="${esc(r.kaynak)}">${ic(KAY_IC[r.kaynak])}</span>`:''}${k>1?t('goz.n_kare',{n:k}):saat(r.tarih)}</span>${r.yeni?`<i class="yn" title="${t('goz.yeni')}"></i>`:''}${geriHTML(r)}</div>
    <div class="k1">${esc(r.baslik)}</div><div class="k2"><span class="kn">${esc(r.kanal)} · ${esc(saat(r.tarih))}</span>${puan3(r)}</div></div>`);
}
// değişmeyen kart DOM'da kalır: <img> yeniden oluşup yeniden çözülmez (yeni inceleme gelince ızgaranın takılması buydu)
const imzali=h=>h.replace('<div class="gc','<div data-h="'+(hash(h.replace(/ sec"/,'"'))>>>0).toString(36)+'" class="gc');
function kartYerlestir(kap,html){const eski=new Map([...kap.querySelectorAll('.gc[data-id]')].map(c=>[c.dataset.id,c]));
  const t=document.createElement('template');t.innerHTML=html;
  t.content.querySelectorAll('.gc[data-id]').forEach(n=>{const o=eski.get(n.dataset.id);if(o&&o.dataset.h===n.dataset.h){o.classList.remove('banyo','parla');n.replaceWith(o)}});
  kap.replaceChildren(t.content)}
let ESKI_IDS=new Set(), HATA=[];
function hataHTML(h){let ad=h.url;try{ad=new URL(h.url).hostname.replace(/^www\./,'')}catch{}
  const alt=[ad||t('goz.gonderi_tek'),h.sebep].filter(Boolean).join(' · ');
  return `<div class="hk">${ic('uyari')}<div class="hkm"><b>${t('goz.indirilemedi')}</b>${h.url?`<a href="${esc(h.url)}" data-url="${esc(h.url)}" title="${t('goz.linki_ac')} · ${esc(h.url)}">${esc(alt)}</a>`:`<small>${esc(alt)}</small>`}</div>
    ${h.url||h.dosya?`<button class="hapd" data-htek="${esc(h.id)}">${t('goz.yeniden_dene')}</button>`:''}
    <button class="xb" aria-label="${t('goz.kaldir')}" title="${t('goz.kaldir')}" data-hsil="${esc(h.id)}">${ic('x')}</button></div>`}
function kartParla(id,sessiz){const c=$(`.gc[data-id="${id}"]`);if(!c||!c.offsetParent)return;c.scrollIntoView({block:'nearest',behavior:AZ.matches?'auto':'smooth'});if(sessiz)return;c.classList.remove('parla');void c.offsetWidth;c.classList.add('parla')}
function kartCiz(hareket){
  const kap=$('#kartlar');
  if(durumBos()){kap.innerHTML='';$('#hk').innerHTML='';$('#hk').dataset.h='';return}
  $('.g-arac').hidden=!INC.length;
  const once=new Map(); if(hareket&&!AZ.matches&&kap.offsetParent){const H=innerHeight;kap.querySelectorAll('.gc[data-id]').forEach(c=>{const r=c.getBoundingClientRect();if(r.bottom>0&&r.top<H)once.set(c.dataset.id,r)})}
  const gor=INC.filter(r=>!!r.gizli===GIZ);
  const pids=PARTI_F&&durum.parti?.id===PARTI_F?new Set(durum.parti.ogeler.filter(o=>o.inceleme).map(o=>o.inceleme)):null;
  let l=gor.filter(r=>(!pids||pids.has(r.id)||r.parti===PARTI_F)&&(!YENI_F||r.yeni)&&(!ETK||r.etiketler.includes(ETK))&&(!ARA||[r.baslik,r.kanal,...Object.values(r.bolum),...r.etiketler].join(' ').toLocaleLowerCase('tr').includes(ARA)));
  if(DIZ==='gun')l=l.slice().sort((a,b)=>b.tarih.localeCompare(a.tarih));
  if(DIZ==='yarar')l=l.slice().sort((a,b)=>puan(b)-puan(a)||b.id.localeCompare(a.id));
  if(DIZ==='proje'){const g={};l.forEach(r=>(g[projeBul(r)||'Diğer']??=[]).push(r));l=Object.entries(g).sort((a,b)=>(a[0]==='Diğer')-(b[0]==='Diğer')||b[1].length-a[1].length).flatMap(x=>x[1])}
  LISTE=l;
  const sz=ARA||ETK||YENI_F||PARTI_F, hk=sz||GIZ?'':HATA.map(hataHTML).join('');
  if($('#hk').dataset.h!==hk){$('#hk').innerHTML=hk;$('#hk').dataset.h=hk}
  let g='', h='';
  const grup=r=>DIZ==='proje'?(projeBul(r)||'Diğer'):DIZ==='yarar'?'':gunAd(r.tarih);
  const gsay={};l.forEach(r=>{const a=grup(r);gsay[a]=(gsay[a]||0)+1});
  for(const r of l){const a=grup(r);if(a&&a!==g){g=a;h+=`<div class="gunb">${esc(a==='Diğer'?t('goz.diger'):a)}<em>${gsay[a]}</em></div>`}h+=kartHTML(r)}
  kartYerlestir(kap,l.length?h:hk?'':INC.length?`<div class="bosd g-bos">${ic('eye2','width:28px;height:28px;color:var(--ikincil)')}<b>${t('goz.sonuc_yok')}</b></div>`
    :`<div class="bosd g-bos">${CIZ_BOS}<b>${t('goz.inceleme_yok')}</b><span>${t('goz.paylas')}</span></div>`);
  if(gorulen&&hareket)kap.querySelectorAll('.gc').forEach(c=>{if(!ESKI_IDS.has(c.dataset.id))c.classList.add('banyo')});
  ESKI_IDS=new Set(INC.map(r=>r.id)); gorulen=true;
  // yerini koru: kayan kartlar eski yerlerinden yaylı geçer (FLIP)
  if(once.size)kap.querySelectorAll('.gc[data-id]').forEach(c=>{const a=once.get(c.dataset.id);if(!a)return;const b=c.getBoundingClientRect(), dx=a.left-b.left, dy=a.top-b.top;
    if(!dx&&!dy)return;c.animate([{transform:`translate(${dx}px,${dy}px)`},{transform:'none'}],{duration:460,easing:'cubic-bezier(.32,1.2,.5,1)'})});
  kap.querySelectorAll('.gc[data-id]').forEach(c=>{
    c.onclick=e=>{if(e.target.closest('button'))return;if(e.ctrlKey||e.shiftKey||e.metaKey||SECIM.size){e.preventDefault();secDegis(c.dataset.id,e.shiftKey);return}detay(c.dataset.id)};
    c.onmouseenter=()=>{isikAl(c);if(+c.dataset.k>=2)kareDon(c)}});
  const say={}; gor.forEach(r=>r.etiketler.forEach(t=>say[t]=(say[t]||0)+1));
  const gn=INC.filter(r=>r.gizli).length, yn=INC.filter(r=>r.yeni&&!r.gizli).length, tum=!ETK&&!YENI_F&&!PARTI_F&&!GIZ;
  const pf=PARTI_F?`<button class="cip on" id="pfb">${t('goz.parti')} <em>${pids?pids.size:''}</em>${ic('x')}</button>`:'';
  $('#etkler').innerHTML=`<button class="cip${tum?' on':''}" id="tumb">${t('goz.tumu')} <em id="n-inc">${INC.length-gn||''}</em></button>`+pf+(yn||YENI_F?`<button class="cip${YENI_F?' on':''}" id="yenib"><i class="yn"></i>${t('goz.yeni')} <em>${yn}</em></button>`:'')
    +Object.entries(say).sort((a,b)=>b[1]-a[1]).map(([t,n])=>`<button class="cip${t===ETK?' on':''}" data-etk="${esc(t)}">${esc(t)} <em>${n}</em></button>`).join('')
    +(gn||GIZ?`<button class="cip giz${GIZ?' on':''}" id="gizb">${t('goz.gizlenenler')} <em>${gn}</em></button>`:'');
  $$('#etkler [data-etk]').forEach(b=>b.onclick=()=>{ETK=ETK===b.dataset.etk?'':b.dataset.etk;kartCiz(true)});
  $('#tumb').onclick=()=>{ETK='';YENI_F=false;GIZ=false;if(PARTI_F)return partiSec(PARTI_F);kartCiz(true)};
  if($('#gizb'))$('#gizb').onclick=()=>{GIZ=!GIZ;ETK='';kartCiz(true)};
  if($('#yenib'))$('#yenib').onclick=()=>{YENI_F=!YENI_F;kartCiz(true)};
  if($('#pfb'))$('#pfb').onclick=()=>partiSec(PARTI_F);
  $('#n-yeni').hidden=!yn;Helm.rz('goz',yn);
  seritS();
}
// kart üstü: imleç üstündeyken kareler sırayla döner (sabit poz, kısa geçiş); çıkınca ilk kareye döner
const ISIK={};
function ortalama(src,f){const im=new Image();im.onload=()=>{try{const c=document.createElement('canvas');c.width=c.height=8;const x=c.getContext('2d');x.drawImage(im,0,0,8,8);
  const d=x.getImageData(0,0,8,8).data;let r=0,g=0,b=0;for(let i=0;i<d.length;i+=4){r+=d[i];g+=d[i+1];b+=d[i+2]}const n=d.length/4;f([r/n|0,g/n|0,b/n|0])}catch{}};im.src=src}
function isikAl(c){const id=c.dataset.id;if(!+c.dataset.k)return;const koy=v=>c.style.setProperty('--isik',`rgba(${v},.45)`);
  if(ISIK[id])return koy(ISIK[id]);ortalama(kare(id,1),v=>{ISIK[id]=v.join(',');koy(ISIK[id])})}
function kareDon(c){const im=c.querySelector('.kare>img'), k=+c.dataset.k, id=c.dataset.id;if(!im||AZ.matches)return;let n=1;clearInterval(c._z);
  c._z=setInterval(()=>{n=n%k+1;im.src=kare(id,n)},650);c.onmouseleave=()=>{clearInterval(c._z);im.src=kare(id,1)}}
function secDegis(id,aralik){
  if(aralik&&SECIM.size){const s=[...SECIM].at(-1), i=LISTE.findIndex(r=>r.id===s), j=LISTE.findIndex(r=>r.id===id);LISTE.slice(Math.min(i,j),Math.max(i,j)+1).forEach(r=>SECIM.add(r.id))}
  else SECIM.has(id)?SECIM.delete(id):SECIM.add(id);
  $$('.gc[data-id]').forEach(c=>c.classList.toggle('secili',SECIM.has(c.dataset.id)));secimCiz()}
function secimCiz(){const b=$('#secbar');b.hidden=!SECIM.size;$$('.gc.secili').forEach(c=>c.classList.toggle('secili',SECIM.has(c.dataset.id)));if(!SECIM.size)return;
  const ids=[...SECIM], haf=ids.filter(i=>INC.find(r=>r.id===i)?.hafif).length;
  b.innerHTML=`<b>${t('goz.n_secili',{n:ids.length})}</b><button class="btn kucuk" data-sb="goruldu">${t('goz.goruldu')}</button><button class="btn kucuk" data-sb="gizle">${GIZ?t('goz.goster'):t('goz.gizle')}</button>${haf?`<button class="btn kucuk" data-sb="tam">${t('goz.tam_incele')}<em class="mono" style="font-style:normal;opacity:.6">${haf}</em></button>`:''}<button class="btn kucuk" id="sbsil">${t('goz.sil')}</button><button class="xb" data-sb="bos" aria-label="${t('goz.secimi_kaldir')}">${ic('x')}</button>`;
  $$('#secbar [data-sb]').forEach(x=>x.onclick=async()=>{const a=x.dataset.sb;
    if(a==='goruldu'){await api().goruldu(ids,false);ids.forEach(i=>{const r=INC.find(y=>y.id===i);if(r)r.yeni=false})}
    if(a==='gizle')await bas(x,()=>Promise.all(ids.map(i=>api().gizle(i,!GIZ))));
    if(a==='tam')await bas(x,()=>Promise.all(ids.filter(i=>INC.find(r=>r.id===i)?.hafif).map(i=>api().tam_incele(i))));
    SECIM.clear();secimCiz();INC_ANAHTAR='';await incCiz();kartCiz();durumCiz(await api().durum())});
  onayli($('#sbsil'),t('goz.n_sil',{n:ids.length}),async()=>{for(const i of ids)await api().inceleme_sil(i);SECIM.clear();secimCiz();INC_ANAHTAR='';incCiz()})}
async function incCiz(){
  const l=await api().incelemeler(), h=await api().hatalar();
  const anahtar=l.map(r=>r.id+r.etiketler.join()+(r.dogrulaniyor?'d':'')+(r.yeni?'y':'')+(r.gizli?'g':'')+(r.hafif?'h':'')+r.geri+(r.sorular||[]).length+r.bolum.dogru?.length+r.not.length).join()+h.map(x=>x.id).join();
  if(anahtar===INC_ANAHTAR)return;
  const ilkYuk=!INC_ANAHTAR; INC_ANAHTAR=anahtar; INC=l; HATA=h; kartCiz(!ilkYuk);
  const ac=$('#ort').classList.contains('ac')&&$('#det').dataset.id;
  if(ac&&!$('#det textarea')&&!$('#det .soru input:focus'))INC.some(r=>r.id===ac)?detay(ac,true):kapa();
  if(GV==='pro')profilCiz();
  if(GV==='bugun'){gonCiz();giCiz()}
  if(durum.parti)partiCiz(durum.parti);else heroCiz();
}

/* ---------- detay paneli ---------- */
// tasarım v3: alanlar tek liste, maket sırasıyla (Kanca, Neden, Fikir, İşe yarar); olan her alan bir satır
const ALAN=[['istek',t('goz.y_istek')],['kanca',t('goz.e_kanca')],['konu',t('goz.y_konu')],['neden',t('goz.e_neden')],['gorsel',t('goz.e_gorsel')],['anlatim',t('goz.e_anlatim')],
  ['bicim',t('goz.y_bicim')],['dogru',t('goz.y_dogru')],['fikir',t('goz.v_fikir')],['yarar',t('goz.ise_yarar')]];
const vurgu=b=>b.yarar?[t('goz.v_yarar'),b.yarar]:b.fikir?[t('goz.v_fikir'),b.fikir]:null;
function bolumHTML(id,k,t,url){
  const m=t.match(/\s*Kaynaklar?\s*:\s*/i); let ana=t, kay='';
  if(m){ana=t.slice(0,m.index);
    const l=t.slice(m.index+m[0].length).split(/[\s,;]+/).map(x=>x.replace(/[.)]+$/,'')).filter(x=>/\.[a-z]{2,}/i.test(x)).map(x=>{
      const u=/^https?:\/\//.test(x)?x:'https://'+x;try{const y=new URL(u);return [u,y.hostname.replace(/^www\./,''),y.pathname.split('/')[1]]}catch{return [u,x,'']}});
    const say={};l.forEach(([,h])=>say[h]=(say[h]||0)+1);
    kay=l.map(([u,h,p])=>`<a href="${esc(u)}" data-url="${esc(u)}" title="${esc(u)}">${esc(say[h]>1&&p?kisa(h+'/'+p,44):h)}</a>`).join('')}
  const uzun=ana.length>320, ac=ACIK.has(id+k);
  return `<p class="${uzun&&!ac?'kat':''}">${linkli(ana,url)}</p>${uzun?`<button class="lnk" data-devam="${k}">${ac?DAHA_AZ:DEVAMI}</button>`:''}${kay?`<div class="kay">${kay}</div>`:''}`;
}
// içerikten renk: ilk karenin ortalaması panelin köşesinde tek, düşük opaklıklı ışıma
function ortamRenk(id){ortalama(kare(id,1),([r,g,b])=>{if($('#det').dataset.id===id)$('#det').style.setProperty('--det-isik',`rgba(${r},${g},${b},.22)`)})}
function detay(id,yenile){
  const r=INC.find(x=>x.id===id); if(!r)return;
  const acikti=$('#ort').classList.contains('ac');
  if(!acikti)ONCEKI=document.activeElement;
  const kay=yenile?$('#det').scrollTop:0;
  const b=r.bolum, v=vurgu(b), k=r.kare, i=LISTE.findIndex(x=>x.id===id);
  const serit=k>1?Array.from({length:k},(_,i)=>`<img src="${esc(kare(id,i+1))}" data-n="${i+1}" class="${i?'':'sel'}" alt="">`).join(''):'';
  $('#det').innerHTML=`<div class="pn-ust"><span class="pn-meta"><span class="cip">${esc(turAd(r.tur))}${r.uzun?t('goz.uzun_k'):''}</span><span class="pn-k">${esc(r.kanal)} · ${esc(r.tarih.slice(8,10))}.${esc(r.tarih.slice(5,7))} ${esc(saat(r.tarih))}</span>${r.hafif?rozet:''}${r.kaynak&&KAY_IC[r.kaynak]?ic(KAY_IC[r.kaynak]):''}</span>
    <button class="hapd yuv" data-pn="-1" aria-label="${t('goz.onceki')}"${i>0?'':' disabled'}>${ic('sol')}</button><button class="hapd yuv" data-pn="1" aria-label="${t('goz.sonraki')}"${i>=0&&i<LISTE.length-1?'':' disabled'}>${ic('sag')}</button><button class="hapd yuv kapat" aria-label="${t('goz.kapat')}">${ic('x')}</button></div>
   <div class="pn-bas"><h2 id="dbas"${r.baslik.length>80?` class="uzunb" title="${esc(r.baslik)}"`:''}>${esc(r.baslik)}</h2>${puan3(r,true)}</div>
   ${k?`<div class="kareler"><figure><img id="buyuk" src="${esc(kare(id,1))}" alt=""><figcaption id="buyukn">${k>1?'1 / '+k:t('goz.ilk')}</figcaption></figure>${k>1?`<figure><img src="${esc(kare(id,k))}" alt=""><figcaption>${t('goz.son')}</figcaption></figure>`:''}</div>${serit?`<div class="serit2">${serit}</div>`:''}`:''}
   ${geriHTML(r,true)}
   <div class="facts">${ALAN.filter(([k])=>b[k]).map(([k,ad])=>`<div class="sx"><b>${ad}${k==='dogru'&&r.dogrulaniyor?'<i class="g-dgr"></i>':''}</b><div>${bolumHTML(id,k,b[k],r.url)}</div></div>`).join('')}</div>
   ${v?`<div class="ise" id="ise"><button class="hapd kir" id="iseac">${ic('arti')}${t('goz.ise_donustur')}</button></div>`:''}
   <div class="alt"><button class="hapd koyu" id="sorac">${ic('soru')}${t('goz.sor')}</button>${r.url?`<button class="hapd" data-url="${esc(r.url)}">${ic('dis')}${t('goz.ac')}</button>`:''}<button class="hapd" id="gizle">${r.gizli?t('goz.goster'):t('goz.gizle')}</button><button class="hapd yuv" id="sil" aria-label="${t('goz.sil')}" title="${t('goz.sil')}">${ic('trash')}</button></div>
   <div class="alt2">${r.hafif?`<button class="hapd" id="tam">${ic('play')}${t('goz.tam_incele')}</button>`:''}<button class="hapd" id="yeni">${t('goz.yeniden_incele')}</button><button class="hapd" data-ac="ilham/${esc(id)}/not.md">not.md</button><button class="hapd" id="notk">${t('goz.notu_kopyala')}</button>${r.url?`<button class="hapd" id="kaynak">${t('goz.linki_kopyala')}</button>`:''}</div>
   <div class="soru"><form id="sorf"><input class="g-alan" id="sori" placeholder="${t('goz.soru')}" autocomplete="off" aria-label="${t('goz.soru')}"><button class="hapd yuv" aria-label="${t('goz.sor')}" title="${t('goz.sor_baslik')}">${ic('up')}</button></form>
    <div id="sorl">${(r.sorular||[]).map(s=>`<div class="sc"><b>${esc(s.soru)}</b><p>${linkli(s.cevap,r.url)}</p></div>`).join('')}</div></div>`;
  $$('#det .serit2 img').forEach(im=>im.onclick=()=>{$('#buyuk').src=im.src;$('#buyukn').textContent=im.dataset.n+' / '+k;$$('#det .serit2 img').forEach(x=>x.classList.toggle('sel',x===im))});
  $$('#det [data-devam]').forEach(x=>x.onclick=()=>{const kk=id+x.dataset.devam, a=!ACIK.has(kk);a?ACIK.add(kk):ACIK.delete(kk);
    x.previousElementSibling.classList.toggle('kat',!a);x.textContent=a?DAHA_AZ:DEVAMI});
  $('#det .kapat').onclick=kapa;
  $$('#det [data-pn]').forEach(x=>x.onclick=()=>gez(+x.dataset.pn));
  $('#sorac').onclick=()=>{$('#sori').scrollIntoView({block:'center',behavior:AZ.matches?'auto':'smooth'});$('#sori').focus({preventScroll:true})};
  if(v)$('#iseac').onclick=()=>{
    $('#ise').innerHTML=`<span class="projeler">${PROJ.map(p=>`<button class="cip" data-proje="${esc(p)}">${esc(p)}</button>`).join('')}</span>`;
    $('#ise [data-proje]').focus();
    $$('#ise [data-proje]').forEach(x=>x.onclick=()=>{const p=x.dataset.proje;
      $('#ise').innerHTML=`<div class="isf"><div class="kb">${esc(p)}</div><textarea class="g-alan" id="ismetin" rows="3" aria-label="${t('goz.is_metni')}">${esc(cumle(v[1]))}</textarea>
        <div class="alt" style="margin-top:8px"><button class="hapd koyu" id="isekle">${t('goz.ekle')}</button><button class="hapd" id="isvaz">${t('goz.vazgec')}</button></div></div>`;
      $('#ismetin').focus();
      $('#isvaz').onclick=()=>detay(id,true);
      $('#isekle').onclick=async()=>{const m=$('#ismetin').value.trim();if(!m)return;const ok=await bas($('#isekle'),()=>api().is_ekle(p,m,id));
        $('#ise').innerHTML=`<span class="tamam">${ok?t('goz.eklendi',{p:esc(p)}):t('goz.eklenemedi')}</span>`;isSay()}})};
  if(r.hafif)$('#tam').onclick=async()=>{const x=$('#tam');await bas(x,()=>api().tam_incele(id));x.disabled=true;x.textContent=t('goz.sirada_d');durumCiz(await api().durum())};
  $('#yeni').onclick=async()=>{const x=$('#yeni');await bas(x,()=>api().yeniden_incele(id));x.disabled=true;x.textContent=t('goz.sirada_d');durumCiz(await api().durum())};
  $('#gizle').onclick=async()=>{r.gizli=!r.gizli;$('#gizle').textContent=r.gizli?t('goz.goster'):t('goz.gizle');await api().gizle(id,r.gizli);kartCiz()};
  $('#notk').onclick=e=>kopyala(e.currentTarget,r.not||'');
  if(r.url)$('#kaynak').onclick=e=>kopyala(e.currentTarget,r.url);
  onayli($('#sil'),t('goz.sil_q'),async()=>{await api().inceleme_sil(id);kapa();INC_ANAHTAR='';incCiz()});
  $('#sorf').onsubmit=async e=>{e.preventDefault();const s=$('#sori').value.trim();if(!s)return;const bt=$('#sorf button');
    const c=await bas(bt,()=>api().soru(id,s));if(c?.ok){(r.sorular??=[]).push({soru:s,cevap:c.cevap});$('#sori').value='';
      $('#sorl').insertAdjacentHTML('beforeend',`<div class="sc"><b>${esc(s)}</b><p>${linkli(c.cevap,r.url)}</p></div>`)}else tost(t('goz.cevap_yok'),{tur:'hata'})};
  $('#det').dataset.id=id;
  $$('.gc[data-id]').forEach(c=>c.classList.toggle('sec',c.dataset.id===id));
  if(yenile){$('#det').scrollTop=kay;$('#det').style.animation='none'}else{$('#det').scrollTop=0;$('#det').style.animation=acikti?'none':'';$('#det').style.removeProperty('--det-isik');ortamRenk(id)}
  $('#ort').classList.add('ac');panelYer();
  if(!yenile)$('#det').focus({preventScroll:true});
  if(r.yeni){r.yeni=false;api().goruldu([id],false);$$(`.gc[data-id="${id}"] .yn`).forEach(x=>x.remove());const yn=INC.filter(x=>x.yeni&&!x.gizli).length;$('#n-yeni').hidden=!yn;Helm.rz('goz',yn);const e=$('#yenib em');if(e)e.textContent=yn}
}

/* ---------- kanallar (Profil): çubuklu liste → kanal detayı ---------- */
function kanalCiz(){
  const g={};INC.filter(r=>!r.gizli).forEach(r=>(g[r.kanal]??=[]).push(r));
  const el=$('#kanic');
  if(KANAL&&g[KANAL]){const l=g[KANAL], haf=l.filter(r=>r.hafif), yar=l.filter(r=>projeBul(r)).length;
    el.innerHTML=`<div class="kb"><button class="hapd" id="kgeri" aria-label="${t('goz.kanallar')}">${ic('sol')}${t('goz.kanallar')}</button></div>
      <div class="kbas"><h2>${esc(KANAL)}</h2><small>${t(l.length===1?'goz.n_gonderi_1':'goz.n_gonderi',{n:l.length})}${yar?` · ${t('goz.n_ise_yarar',{n:yar})}`:''}</small></div>
      <div class="kalt">${haf.length?`<button class="hapd" id="ktam">${ic('play')}${t('goz.tam_incele')} <span class="mono gumus">${haf.length}</span></button>`:''}<button class="hapd" id="kyeni">${t('goz.goruldu')}</button><button class="hapd" id="kgiz">${t('goz.hepsini_gizle')}</button></div>
      <div class="okul">${l.map(r=>{const v=r.bolum.yarar||r.bolum.fikir||r.bolum.konu||'';return `<div class="ok1" data-id="${esc(r.id)}">${r.kare?`<img src="${esc(kare(r.id,1))}" alt="" loading="lazy" decoding="async">`:'<i class="ph"></i>'}<div style="min-width:0"><b>${esc(r.baslik)}</b><p>${esc(kisa(v,200))}</p></div><time>${esc(gunAd(r.tarih))}</time></div>`}).join('')}</div>`;
    $('#kgeri').onclick=()=>{KANAL='';kanalCiz()};
    $$('#kanic .ok1').forEach(x=>x.onclick=()=>detay(x.dataset.id));
    if($('#ktam'))$('#ktam').onclick=async e=>{await bas(e.currentTarget,()=>Promise.all(haf.map(r=>api().tam_incele(r.id))),t('goz.sirada_d'));durumCiz(await api().durum())};
    $('#kyeni').onclick=e=>bas(e.currentTarget,()=>api().goruldu(l.map(r=>r.id),false),t('goz.tamam'));
    onayli($('#kgiz'),t('goz.hepsi'),async()=>{await Promise.all(l.map(r=>api().gizle(r.id,true)));KANAL='';INC_ANAHTAR='';incCiz()});
    return}
  KANAL='';
  const s=Object.entries(g).sort((a,b)=>b[1].length-a[1].length||b[1][0].id.localeCompare(a[1][0].id)), mx=s[0]?.[1].length||1, gos=KAN_TUM?s:s.slice(0,8);
  el.innerHTML=s.length?`<div class="kb">${t('goz.kanallar')} <span class="mono">${s.length}</span>${s.length>8?`<div class="sagda"><button class="hapd" id="kantum">${KAN_TUM?DAHA_AZ:t('goz.tumu')}</button></div>`:''}</div>
    <div class="kanl">${gos.map(([k,l])=>`<button class="kr" data-k="${esc(k)}" title="${esc(k)}"><span class="mono">${esc(k)}</span><i><b style="width:${l.length/mx*100}%"></b></i><em>${l.length}</em></button>`).join('')}</div>`
    :`<div class="kb">${t('goz.kanallar')}</div><div class="bosd">${CIZ_BOS}<b>${t('goz.kanal_yok')}</b></div>`;
  $$('#kanic .kr').forEach(x=>x.onclick=()=>{KANAL=x.dataset.k;kanalCiz();$('#kank').scrollIntoView({block:'start',behavior:AZ.matches?'auto':'smooth'})});
  if($('#kantum'))$('#kantum').onclick=()=>{KAN_TUM=!KAN_TUM;kanalCiz()};
}

/* ---------- profil, işler ---------- */
function mdHTML(m){
  const sat=m.trim().split('\n');let h='',l=false;
  for(const x of sat){const t=linkli(x.replace(/^\s*[-*]\s+/,'')).replace(/\*\*(.+?)\*\*/g,'<b>$1</b>');
    if(/^\s*[-*]\s+/.test(x)){if(!l){h+='<ul>';l=true}h+=`<li>${t}</li>`}
    else{if(l){h+='</ul>';l=false}if(x.trim())h+=`<p>${t}</p>`}}
  return h+(l?'</ul>':'');
}
async function isSay(){const d=await api().isler();if(d.projeler?.length)PROJ=d.projeler;const n=d.isler.filter(i=>!i.yapildi).length;$('#n-is').textContent=n||'';$('#is-n').textContent=n||'';return d}
$('#isek').onsubmit=async e=>{e.preventDefault();const m=$('#ismet').value.trim();if(!m)return;
  if(await bas(e.submitter||$('#isek .hapd'),()=>api().is_ekle($('#isproje').value,m,''))){$('#ismet').value='';isCiz()}};
async function isCiz(){
  const d=await isSay(), g={};
  if(!$('#isproje').options.length)$('#isproje').innerHTML=(d.projeler||PROJ).map(p=>`<option>${esc(p)}</option>`).join('');
  d.isler.forEach(i=>(g[i.proje]=g[i.proje]||[]).push(i));
  $('#isliste').innerHTML=Object.keys(g).length?Object.entries(g).map(([p,l])=>`<div class="isg"><h5>${esc(p)}</h5>${l.map(i=>`
    <div class="isr${i.yapildi?' ok':''}" data-id="${esc(i.id)}"><button class="iskutu" data-is="${esc(i.id)}" aria-label="${t('goz.yapildi')}">${ic('check')}</button>
     <div class="m">${linkli(i.metin)}</div><small>${esc(i.tarih.slice(8,10))}.${esc(i.tarih.slice(5,7))}${i.inceleme?` · <button class="git" data-inc="${esc(i.inceleme)}">${t('goz.inceleme_k')}</button>`:''}</small>
     <span class="isa"><button class="xb" data-isd aria-label="${t('goz.duzenle')}" title="${t('goz.duzenle')}">${ic('pencil')}</button><button class="xb" data-iss aria-label="${t('goz.sil')}" title="${t('goz.sil')}">${ic('trash')}</button></span></div>`).join('')}</div>`).join('')
    :`<div class="bosd">${CIZ_SIRA}<b>${t('goz.is_yok')}</b></div>`;
  $$('#isliste [data-is]').forEach(b=>b.onclick=async()=>{const r=b.closest('.isr');r.classList.toggle('ok');
    await api().is_isaretle(b.dataset.is,r.classList.contains('ok'));isSay()});
  $$('#isliste [data-inc]').forEach(b=>b.onclick=()=>detay(b.dataset.inc));
  $$('#isliste [data-iss]').forEach(b=>onayli(b,t('goz.sil_q'),async()=>{await api().is_sil(b.closest('.isr').dataset.id);isCiz()}));
  $$('#isliste [data-isd]').forEach(b=>b.onclick=()=>{const r=b.closest('.isr'), i=d.isler.find(x=>x.id===r.dataset.id), m=r.querySelector('.m');
    m.innerHTML=`<input class="g-alan" aria-label="${t('goz.is_metni')}">`; const g=m.firstChild; g.value=i.metin; g.focus();
    const bitir=async kaydet=>{if(g._b)return;g._b=1;const t=g.value.trim();if(kaydet&&t&&t!==i.metin)await api().is_duzenle(i.id,t,null);isCiz()};
    g.onkeydown=e=>{if(e.key==='Enter')bitir(true);if(e.key==='Escape'){e.stopPropagation();bitir(false)}};
    g.onblur=()=>bitir(true)});
}
async function profilCiz(){
  const o=await api().ozet();
  $('#ozet').hidden=!o.metin;
  if(o.metin){const s=o.metin.trim().split('\n').filter(x=>x.trim()&&!/^#\s/.test(x)), u=s.length>3;
    $('#ozet').innerHTML=`<div class="kb">${t('goz.haftalik_ozet')} <span class="mono">${esc(o.tarih.slice(8,10))}.${esc(o.tarih.slice(5,7))}</span>${u?`<div class="sagda"><button class="hapd" id="ozac">${OZ_AC?t('goz.ozet_kapat'):t('goz.ozet_ac')}</button></div>`:''}</div>${mdHTML((OZ_AC||!u?s:s.slice(0,3)).join('\n'))}`;
    if(u)$('#ozac').onclick=()=>{OZ_AC=!OZ_AC;profilCiz()}}
  const p=await api().profil();
  const n=new Date(), ay=gunStr(n).slice(0,7), gay=gunStr(new Date(n.getFullYear(),n.getMonth()-1,1)).slice(0,7), gor=INC.filter(r=>!r.gizli);
  const bu=gor.filter(r=>r.tarih.startsWith(ay)).length, ge=gor.filter(r=>r.tarih.startsWith(gay)).length;
  $('#p-top').textContent=p.toplam; $('#p-alt').textContent=p.toplam<5?t('goz.profil_olusuyor',{n:p.toplam}):t('goz.ay_ozet',{a:bu,b:ge,c:(bu/n.getDate()).toFixed(1)});
  $('#p-or').textContent=p.oruntuler.length||'';
  $('#p-list').innerHTML=p.oruntuler.map(o=>`<div class="or" title="${esc(o.ayrinti)}"><span>${esc(o.ad)}</span><span class="guc5">${Array.from({length:5},(_,i)=>`<i class="${i<Math.min(o.sayi,5)?'d':''}"></i>`).join('')}</span></div>`).join('')||`<div class="bosd"><b>—</b></div>`;
  $('#p-gn').textContent=p.gonderilenler.length||''; $('#p-gk').hidden=!p.gonderilenler.length;
  $('#p-gl').innerHTML=p.gonderilenler.map(g=>{const r=INC.find(x=>x.id===g.id);
    return `<button data-id="${esc(g.id)}">${r&&r.kare?`<img src="${esc(kare(g.id,1))}" alt="">`:'<i></i>'}<span>${esc(kisa(g.ne,90))}</span></button>`}).join('');
  $$('#p-gl button').forEach(b=>b.onclick=()=>detay(b.dataset.id));
  haftaCiz(); kanalCiz();
  const et={};gor.forEach(r=>r.etiketler.forEach(t=>et[t]=(et[t]||0)+1));const ks=Object.entries(et).sort((a,b)=>b[1]-a[1]).slice(0,14);
  $('#konuk').hidden=!ks.length;
  $('#konu').innerHTML=ks.map(([t,c])=>`<button class="cip" data-konu="${esc(t)}">${esc(t)} <em>${c}</em></button>`).join('');
  $$('#konu [data-konu]').forEach(b=>b.onclick=()=>{ETK=b.dataset.konu;YENI_F=false;GIZ=false;sekme('inc',true);kartCiz(true)});
  if(PRO_OYNA&&!AZ.matches){PRO_OYNA=false;
    $$('#hafta-p i').forEach((b,i)=>b.animate([{transform:'scaleY(.02)'},{transform:'none'}],{duration:620,delay:120+i*40,easing:'cubic-bezier(.2,.9,.2,1)',fill:'backwards'}));
    $$('#kanic .kr b').forEach((b,i)=>b.animate([{transform:'scaleX(0)'},{transform:'none'}],{duration:700,delay:150+i*50,easing:'cubic-bezier(.2,.9,.2,1)',fill:'backwards'}))}
}


/* ---------- kişi: ilk açılış kurulum kartı + Ayarlar > Sen / Veri ---------- */
let KUR_SORDU=false;
async function kisiCiz(k){
  k=k||await api().kisi();
  $('#k-ad').value=k.ad;$('#k-proje').value=k.projeler.join(', ');
  $('#k-dil')._sec(k.dil,false);$('#k-ai')._sec(k.ai_saglayici,false);$('#k-git')._sec(k.git_esitle?'1':'0',false);
  $('#k-tavan').value=k.aylik_tavan_dolar||'';$('#k-aktar').value=k.aktar_klasoru;
  $('#k-anahtar').placeholder=k.anahtar?'••••••••':t('ayar.api_anahtari');$('#k-veri').textContent=k.veri;
  PROJ=k.projeler;$('#isproje').innerHTML='';
}
const kisiYaz=async alan=>kisiCiz(await api().kisi_yaz(alan));
$('#k-ad').addEventListener('change',e=>kisiYaz({ad:e.target.value}));
$('#k-proje').addEventListener('change',e=>kisiYaz({projeler:e.target.value}));
$('#k-tavan').addEventListener('change',e=>kisiYaz({aylik_tavan_dolar:e.target.value||0}));
$('#k-aktar').addEventListener('change',e=>kisiYaz({aktar_klasoru:e.target.value}));
$('#k-anahtar').addEventListener('change',async e=>{const ok=await api().anahtar_kaydet(e.target.value);e.target.value='';
  tost(ok?t('goz.anahtar_kaydedildi'):t('goz.anahtar_kaydedilemedi'));kisiCiz()});
Helm.seg($('#k-dil'),v=>kisiYaz({dil:v}));Helm.seg($('#k-ai'),v=>kisiYaz({ai_saglayici:v}));Helm.seg($('#k-git'),v=>kisiYaz({git_esitle:v==='1'}));
$('#k-disa').onclick=async e=>{const f=await bas(e.currentTarget,()=>api().profil_disa());if(f)tost(t('goz.disa_aktarildi'),{alt:f})};
onayli($('#k-sifirla'),t('goz.sifirla_q'),async()=>{await api().profil_sifirla();if(GV==='pro')profilCiz()});
onayli($('#k-sil'),t('goz.her_sey_q'),async()=>{await api().tum_veriyi_sil();location.reload()});
Helm.seg($('#kr-dil'));Helm.seg($('#kr-ai'));
function kurulumAc(){KUR_SORDU=true;const d=$('#kurulum');if(d.open)return;
  api().kisi().then(k=>$('#kr-ai')._sec(k.ai_saglayici,false));d.showModal();$('#kr-ad').focus()}
$('#kur-f').onsubmit=async()=>{const on=id=>document.querySelector(id+'>button.on')?.dataset.v;
  await api().kisi_yaz({ad:$('#kr-ad').value,projeler:$('#kr-proje').value,dil:on('#kr-dil')||'tr',ai_saglayici:on('#kr-ai')||''});
  $('#isproje').innerHTML='';isSay()};
// 1 sn yoklama yalnız Göz sayfası görünürken; tepside/küçükken/başka sayfada hiç çağrı yok (Ayarlar açılınca bir kez: helm/ayarlar.js)
let DZ=0, DSUR=false, GOZ_GOR=false;
const goruluyor=()=>Helm.gorunur('goz');
async function dongu(){
  clearTimeout(DZ);
  const g=goruluyor();if(g&&!GOZ_GOR&&GV==='bugun')requestAnimationFrame(giOyna);GOZ_GOR=g;
  if(DSUR||!g)return;
  DSUR=true;
  try{durumCiz(await api().durum());await incCiz()}catch(e){console.error(e)}
  DSUR=false;
  if(goruluyor())DZ=setTimeout(dongu,1000);
}
Helm.sayfa('goz',{});
// adacık için arka plan yoklaması: sayfa görünmezken 4 sn'de bir, Göz açıkken (iş telefondan her an gelebilir); yalnız adacığı besler
let ARKA=false;
setInterval(async()=>{
  if(goruluyor()||ARKA||DSUR||document.hidden||!window.pywebview?.api?.goz||durum.acik===false)return;
  ARKA=true;
  try{const d=await api().durum();if(d&&!goruluyor()){durum=d;gozAda(d)}}catch(e){console.error(e)}finally{ARKA=false}
},4000);
Helm.degisti(dongu);
window.addEventListener('pywebviewready',()=>isSay());
document.addEventListener('scroll',e=>{const el=e.target.nodeType===1?e.target:null;if(!el)return;
  el.classList.add('kayiyor');clearTimeout(el._k);el._k=setTimeout(()=>el.classList.remove('kayiyor'),900)},true);
// deneme: ?deneme=<senaryo> sahte API ile (tasarim/yenileme/sahte.js); gerçek pencerede yüklenmez
if(new URLSearchParams(location.search).has('deneme')&&!window.pywebview)
  ['tasarim/yenileme/ornek.js','tasarim/yenileme/sahte.js'].reduce((p,s)=>p.then(()=>new Promise(r=>{const x=document.createElement('script');x.src=s;x.onload=x.onerror=r;document.head.appendChild(x)})),Promise.resolve());
