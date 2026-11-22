// Köşeye bırakma: sayfada link/resim sürüklenince sağ altta küçük Göz çıkar; yalnız oraya bırakılan gönderilir.
// Sayfanın kendi sürükle-bırakına dokunmaz (yalnız kendi alanında preventDefault).
(() => {
  if (window.top !== window || document.getElementById("goz-birak")) return;
  const kok = document.createElement("div");
  kok.id = "goz-birak";
  kok.style.cssText = "all:initial;position:fixed;right:20px;bottom:20px;z-index:2147483647;pointer-events:none";
  const g = kok.attachShadow({ mode: "closed" });
  const font = chrome.runtime.getURL("font/InstrumentSerif-Regular.ttf");
  g.innerHTML = `<style>
@font-face{font-family:GozSerif;src:url(${font})}
.a{width:112px;height:112px;border-radius:24px;background:#0B0C0E;color:#F6F7F9;display:grid;place-items:center;align-content:center;gap:6px;
  box-shadow:0 0 0 1px rgba(246,247,249,.14),0 18px 40px -12px rgba(0,0,0,.6);opacity:0;transform:translateY(16px) scale(.92);
  transition:transform .38s cubic-bezier(.32,1.25,.5,1),opacity .2s,box-shadow .2s;pointer-events:none;font:400 20px/1 GozSerif,Georgia,serif}
.a.ac{opacity:1;transform:none;pointer-events:auto}
.a.ust{transform:scale(1.06);box-shadow:0 0 0 2px #E0452A,0 0 60px -6px rgba(224,69,42,.55),0 18px 40px -12px rgba(0,0,0,.6)}
svg{width:46px;height:46px}
.k{transform-box:fill-box;transform-origin:center;transition:transform .4s cubic-bezier(.32,1.25,.5,1)}
.k1{transform:rotate(-14deg)}.k2{transform:rotate(-4deg)}.k3{transform:rotate(8deg)}
.ust .k1{transform:rotate(-22deg) translateX(-3px)}.ust .k3{transform:rotate(14deg) translateX(3px)}
.kirp .k3{animation:kirp .32s cubic-bezier(.16,1,.3,1)}
@keyframes kirp{45%{transform:rotate(8deg) scaleY(.12)}}
@media (prefers-reduced-motion:reduce){*{transition:none!important;animation:none!important}}
</style><div class="a" role="button" aria-label="Göz'e bırak"><svg viewBox="0 0 100 100"><rect class="k k1" x="30" y="22" width="34" height="54" rx="7" fill="#61666E"/><rect class="k k2" x="34" y="22" width="34" height="54" rx="7" fill="#979CA4"/><g class="k k3"><rect x="38" y="22" width="34" height="54" rx="7" fill="#F6F7F9"/><circle cx="57" cy="45" r="8" fill="#E0452A"/></g></svg><span>Göz</span></div>`;
  const a = g.querySelector(".a"), yazi = g.querySelector("span");
  let z, derin = 0;
  const linkVar = (e) => [...(e.dataTransfer?.types || [])].some((t) => t === "text/uri-list" || t === "text/plain");
  const ac = () => { if (!kok.isConnected) document.documentElement.appendChild(kok); clearTimeout(z); a.classList.add("ac"); };
  const kapa = (ms = 0) => { clearTimeout(z); z = setTimeout(() => { a.classList.remove("ac", "ust"); yazi.textContent = "Göz"; }, ms); };
  document.addEventListener("dragstart", (e) => { if (e.target.closest?.("a[href],img")) ac(); }, true);
  document.addEventListener("dragenter", (e) => { derin++; if (linkVar(e)) ac(); }, true);
  document.addEventListener("dragleave", () => { if (--derin <= 0) { derin = 0; kapa(400); } }, true);
  document.addEventListener("dragend", () => { derin = 0; kapa(150); }, true);
  document.addEventListener("drop", () => { derin = 0; kapa(150); }, true);
  a.addEventListener("dragenter", (e) => { e.preventDefault(); a.classList.add("ust"); });
  a.addEventListener("dragover", (e) => { e.preventDefault(); e.dataTransfer.dropEffect = "copy"; clearTimeout(z); a.classList.add("ust"); });
  a.addEventListener("dragleave", () => a.classList.remove("ust"));
  a.addEventListener("drop", async (e) => {
    e.preventDefault(); e.stopPropagation(); derin = 0;
    const d = e.dataTransfer;
    const url = (d.getData("text/uri-list") || d.getData("text/plain") || "").split(/\s+/).find((x) => /^https?:\/\//.test(x));
    a.classList.remove("ust");
    if (!url) { yazi.textContent = "Link yok"; return kapa(900); }
    const r = await chrome.runtime.sendMessage({ tur: "gonder", url, not: "", baslik: "" });
    yazi.textContent = r?.gitti ? "Gönderildi" : r?.ok ? "Sırada" : "Olmadı";
    a.classList.remove("kirp"); void a.offsetWidth; a.classList.add("kirp");
    kapa(1100);
  });
})();
