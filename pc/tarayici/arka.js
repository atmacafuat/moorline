// Göz'e gönder 2.0: sıra (Göz kapalıyken bekler), sağ tık, köşeye bırakma, kalp atışı. Protokol: ../PROTOKOL.md (v10)
// Göz yerel ucu (yalnız 127.0.0.1, düz HTTP): her istekte X-Yerel-Jeton (Helm ▸ Göz ayarları ▸ Eklenti anahtarı)
const GOZ = "http://127.0.0.1:8788";
let akis = Promise.resolve();

const al = async (k, v) => (await chrome.storage.local.get({ [k]: v }))[k];
const sira = () => al("sira", []);
const jh = async () => ({ "X-Yerel-Jeton": await al("jeton", "") });

async function rozet(metin, renk, sure) {
  await chrome.action.setBadgeBackgroundColor({ color: renk });
  await chrome.action.setBadgeTextColor?.({ color: "#F6F7F9" });
  await chrome.action.setBadgeText({ text: metin });
  if (sure) setTimeout(bekleyen, sure);
}

async function bekleyen() {
  const n = (await sira()).length;
  await chrome.action.setBadgeBackgroundColor({ color: "#5D626A" });
  await chrome.action.setBadgeText({ text: n ? String(n) : "" });
}

async function yolla(o) {
  try {
    const r = await fetch(GOZ + "/oge", {
      method: "POST",
      headers: { ...(await jh()), "X-Tur": "link", "X-Id": o.id, "X-Ad": "", "X-Kaynak": "chrome", "X-Not": encodeURIComponent(o.not || ""), "Content-Type": "text/plain" },
      body: o.url,
    });
    // Kalıcı ret (400, 413 ...) sırayı tıkamasın: düşür. 401/403 (anahtar yok ya da yanlış) bekler.
    return r.ok || (r.status >= 400 && r.status < 500 && r.status !== 401 && r.status !== 403);
  } catch {
    return false;
  }
}

// Sıranın her değişikliği (ekle, sil, gönderildi) tek zincirde: araya giren silme başka öğeyi düşürmesin.
function zincir(f) {
  const s = akis.then(f);
  akis = s.catch(() => {});
  return s;
}

// Sırayı sırayla boşaltır; ilk hatada durur. Gönderilen öğe kimliğiyle çıkarılır, çift gönderim olmaz.
async function bosaltIc() {
  let q = await sira();
  while (q.length && (await yolla(q[0]))) {
    const o = q[0], son = await al("son", []);
    son.unshift({ ...o, zaman: Date.now() });
    q = (await sira()).filter((x) => x.id !== o.id);
    await chrome.storage.local.set({ sira: q, son: son.slice(0, 8) });
  }
}
const bosalt = () => zincir(bosaltIc).catch(() => {});

async function gonder(url, not = "", baslik = "") {
  if (!/^https?:\/\//i.test(url || "")) {
    await rozet("!", "#5D626A", 2000);
    return { ok: false, sebep: "link değil" };
  }
  const o = { id: crypto.randomUUID(), url, not, baslik };
  await zincir(async () => { await chrome.storage.local.set({ sira: [...(await sira()), o] }); await bosaltIc(); }).catch(() => {});
  const gitti = !(await sira()).some((x) => x.id === o.id);
  await (gitti ? rozet("OK", "#0B0C0E", 1500) : rozet("!", "#5D626A", 2000));
  return { ok: true, gitti, id: o.id };
}

async function kalp() {
  try {
    const r = await fetch(GOZ + "/kalp", { method: "POST", headers: await jh() });
    const j = r.ok ? await r.json() : {};
    await chrome.storage.local.set({ goz: { acik: !!j.acik, anahtar: r.status !== 401, zaman: Date.now() } });
    return !!j.acik;
  } catch {
    await chrome.storage.local.set({ goz: { acik: false, zaman: Date.now() } });
    return false;
  }
}

function kur() {
  chrome.contextMenus.removeAll(() =>
    chrome.contextMenus.create({ id: "goz", title: "Göz'e gönder", contexts: ["page", "link", "image", "video"] }));
  chrome.alarms.create("tekrar", { periodInMinutes: 1 });
}

// resim: kaynak adresi; video: çoğu sitede blob: olduğu için sayfa adresi
function hedef(i) {
  if (i.linkUrl) return i.linkUrl;
  if (i.mediaType === "image" && /^https?:/.test(i.srcUrl || "")) return i.srcUrl;
  if (i.mediaType === "video" && /^https?:/.test(i.srcUrl || "") && !/\.m3u8|blob:/.test(i.srcUrl)) return i.srcUrl;
  return i.pageUrl;
}

chrome.runtime.onInstalled.addListener(() => { kur(); kalp(); });
chrome.runtime.onStartup.addListener(() => { kur(); kalp(); bosalt().then(bekleyen); });
chrome.contextMenus.onClicked.addListener((i) => gonder(hedef(i)));
chrome.alarms.onAlarm.addListener(async () => { if (await kalp()) await bosalt(); bekleyen(); });

// menü (menu.js) ve bırakma alanı (birak.js) buraya yazar
chrome.runtime.onMessage.addListener((m, _k, cevap) => {
  (async () => {
    if (m.tur === "gonder") return cevap(await gonder(m.url, m.not, m.baslik));
    if (m.tur === "kalp") {
      const a = await kalp(); if (a) await bosalt(); await bekleyen();
      return cevap({ acik: a, anahtar: (await al("goz", {})).anahtar !== false });
    }
    if (m.tur === "jeton") { await chrome.storage.local.set({ jeton: String(m.jeton || "").trim() }); return cevap({ acik: await kalp() }); }
    if (m.tur === "sil") {
      await zincir(async () => chrome.storage.local.set({ sira: (await sira()).filter((x) => x.id !== m.id) }));
      await bekleyen();
      return cevap({ ok: true });
    }
    if (m.tur === "canli") {
      try { return cevap(await (await fetch(GOZ + "/canli", { headers: await jh() })).json()); } catch { return cevap(null); }
    }
    cevap(null);
  })();
  return true;
});
bekleyen();
