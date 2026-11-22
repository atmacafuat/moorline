// Araç çubuğu menüsü: tıklamak göndermez; sekmeyi gösterir, not alır, Gönder ile yollar.
const $ = (s) => document.querySelector(s);
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const yaz = (m) => new Promise((r) => chrome.runtime.sendMessage(m, r));
const AD = { geldi: "Geldi", indiriliyor: "İndiriliyor", dinleniyor: "Dinleniyor", inceleniyor: "İnceleniyor", hazir: "Hazır", tekrar: "Tekrar", hata: "Hata", iptal: "İptal", bekliyor: "Bekliyor" };
const kisa = (u) => { try { const x = new URL(u); return x.hostname.replace(/^www\./, "") + (x.pathname.length > 1 ? x.pathname.replace(/\/$/, "") : ""); } catch { return u; } };
const once = (t) => { const s = (Date.now() - t) / 1000; return s < 60 ? "şimdi" : s < 3600 ? Math.floor(s / 60) + " dk" : s < 86400 ? Math.floor(s / 3600) + " sa" : Math.floor(s / 86400) + " g"; };
let SEKME = null;

async function ciz() {
  const { sira = [], son = [] } = await chrome.storage.local.get(["sira", "son"]);
  $("#bek").hidden = !sira.length;
  $("#bekl").innerHTML = sira.map((o) => `<div class="sat"><span title="${esc(o.url)}">${esc(o.baslik || kisa(o.url))}</span><button class="xb" data-sil="${esc(o.id)}" aria-label="Sil" title="Sil"><svg class="ic"><use href="#x"/></svg></button></div>`).join("");
  document.querySelectorAll("[data-sil]").forEach((b) => (b.onclick = async () => { await yaz({ tur: "sil", id: b.dataset.sil }); ciz(); }));
  const c = await yaz({ tur: "canli" });
  const og = Object.fromEntries((c?.parti?.ogeler || []).map((o) => [o.oid, o.durum]));
  $("#son").hidden = !son.length;
  $("#sonl").innerHTML = son.slice(0, 5).map((o) => {
    const d = og[o.id];
    const cls = d === "hazir" ? "hazir" : ["indiriliyor", "dinleniyor", "inceleniyor"].includes(d) ? "canli" : "";
    return `<div class="sat"><span title="${esc(o.url)}">${esc(o.baslik || kisa(o.url))}</span><em class="${cls}">${esc(d ? AD[d] || d : once(o.zaman))}</em></div>`;
  }).join("");
}

async function durumCiz() {
  const { acik, anahtar } = await yaz({ tur: "kalp" });
  $("#anahtar").hidden = anahtar;
  $("#kok").classList.toggle("kapali", !acik);
  $("#durum").textContent = acik ? "Açık" : "Kapalı";
  const e = $("#gonder span"); if (e && !$("#gonder").classList.contains("tamam")) e.textContent = acik ? "Gönder" : "Sıraya al";
  return acik;
}

async function gonder() {
  if (!SEKME) return;
  const b = $("#gonder");
  b.disabled = true;
  const r = await yaz({ tur: "gonder", url: SEKME.url, not: $("#not").value.trim(), baslik: SEKME.title || "" });
  if (!r?.ok) {
    $("#uyari").hidden = false; $("#uyari").textContent = "Bu sayfa gönderilemez";
    b.disabled = false; return;
  }
  b.classList.add("tamam");
  b.innerHTML = `<svg class="ic"><use href="#check"/></svg><span>${r.gitti ? "Gönderildi" : "Sırada"}</span>`;
  if (!r.gitti) { $("#uyari").hidden = false; $("#uyari").textContent = "Göz açılınca gider"; }
  const g = $("#goz"); g.classList.remove("kirp"); void g.getBoundingClientRect(); g.classList.add("kirp");
  ciz();
  if (r.gitti) setTimeout(() => window.close(), 1100);
}

(async () => {
  [SEKME] = await chrome.tabs.query({ active: true, currentWindow: true });
  const ok = SEKME && /^https?:/.test(SEKME.url || "");
  $("#baslik").textContent = SEKME?.title || "Sekme";
  $("#adres").textContent = ok ? kisa(SEKME.url) : "Bu sayfa gönderilemez";
  if (SEKME?.favIconUrl && /^https?:|^data:image\//.test(SEKME.favIconUrl)) $("#fav").innerHTML = `<img src="${esc(SEKME.favIconUrl)}" alt="">`;
  $("#gonder").disabled = !ok;
  $("#gonder").onclick = gonder;
  $("#nota").onclick = () => { $("#nota").hidden = true; $("#not").hidden = false; $("#not").focus(); };
  document.addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.shiftKey && ok && !$("#gonder").disabled) { e.preventDefault(); gonder(); } });
  if (ok) $("#gonder").focus();
  $("#jetonk").onclick = async () => { await yaz({ tur: "jeton", jeton: $("#jeton").value }); $("#jeton").value = ""; durumCiz(); };
  durumCiz();
  ciz();
})();
