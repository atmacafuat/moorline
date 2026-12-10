# Moorline security design (proposal)

> **Note (2026-12):** the Python PC backend (`pc/goz.py`, `pc/guven.py`, `pc/helm.py`, `pc/surec.py`, `pc/helm/*.py`)
> was removed; Moorline.exe (`masaustu/`, Rust/Tauri) replaced it: pairing/TLS `masaustu/src/sunucu.rs`, Göz
> `goz.rs`/`goz_is.rs`, Wake `wake.rs`/`wake_sagtik.rs`, shell `kabuk.rs`/`main.rs`, Kumanda core `kumanda.rs`.
> The `pc/*.py` targets named in this proposal (e.g. `pc/guven.py`, `pc/helm/kumanda.py`) no longer exist; the design
> is implemented in those Rust files (`kumanda/pc/src/*` likewise moved into `masaustu/src/kumanda.rs`).

Companion to `THREAT-MODEL.md` (finding IDs F1..F20). Goal: most protection for the least change.
Constraints: iOS uses ATS (`NSAllowsLocalNetworking`) and Bonjour; no CA on a home LAN; pairing happens once.

## 1. Decision: TLS with a pinned PC key for HTTP, existing AEAD framing for streams

| | A. TLS + pinned self-signed PC cert | B. App-layer HMAC per request + AEAD for streams |
|---|---|---|
| Confidentiality of Göz/Wake payloads (photos, files, notes) | yes | no (HMAC only authenticates) unless we also encrypt bodies by hand |
| Authenticates the PC to the phone (F2, F4 relay) | yes, by pin | only if responses are signed too (more code on both sides) |
| Large files (Wake, up to GBs) | streaming, no change to upload/download code; TLS AES-GCM with AES-NI / Apple hardware is far above Wi-Fi speed | body MAC must be computed before a background `URLSession` upload (hash whole file first) and verified after the PC has written it; downloads need a trailer MAC |
| iOS background uploads (share extensions) | supported: background sessions deliver `serverTrust` challenges to the delegate | supported, but header must carry precomputed body hash |
| PC effort | Python `ssl` wraps the existing `ThreadingHTTPServer` (~20 lines per server) | new signing/verify code in every handler |
| Raw TCP streams (Flux, Odak) | phone would need its own TLS identity (iOS cannot easily mint a `SecIdentity`) | Flux already has ECDH + AES-GCM in both languages; reuse it |

**Recommendation: hybrid.**
- **HTTP (Göz 8787, Wake 8791): TLS 1.3 with one long-lived self-signed ECDSA P-256 PC key, pinned on the phone by
  SPKI SHA-256.** Inside TLS, the phone authenticates with a per-device random token (bearer). Hostname is not checked;
  the pin is the identity, so DHCP/IP changes and Bonjour stay as they are.
- **Kumanda (8790): keep plain HTTP + existing HMAC request signing**, but stop delivering the key over plaintext:
  the key is provisioned through the TLS pairing (below). Adding TLS to `tiny_http` (`ssl-rustls` feature) is optional later.
- **Streams (Flux 5200, Odak 5000/5001): app-layer**, reuse Flux's ECDH + HKDF + HMAC confirmation + AES-256-GCM frame
  format. Per-frame overhead is 4 + 16 bytes and one AES-GCM call; added latency is far below 1 ms at these bitrates
  (estimate, not measured). Replace the 6-digit code in the confirmation key with the paired device key when available.

## 2. Pairing (once, QR)

1. Helm shows "Pair phone": PC creates a one-time pairing secret `ps` (16 random bytes, 120 s, single use) and renders a QR:
   `moorline://pair?v=2&pin=<b64url spki_sha256>&ps=<b64url ps>&n=<pc name>` (plus a 26-char base32 text form for manual entry).
2. Phone scans (VisionKit `DataScannerViewController` or AVFoundation), finds the PC via Bonjour `_goz._tcp`, opens
   `https://<ip>:8787/eslestir` and **rejects any server whose SPKI hash != pin** (kills F2 and the F4 relay).
3. Phone sends `ps`; PC answers with `{"cihaz": id, "jeton": 32 random bytes, "kumanda": {"id","anahtar"}}`.
   PC stores only `sha256(jeton)` and registers the Kumanda key in the core via a new `/yerel/cihaz` call.
4. Phone stores `{pin, cihaz, jeton, kumanda key}` in the Keychain. Every later request: TLS pinned + `Authorization: Bearer`.
5. No TOFU any more: unknown/absent tokens get 401. Helm lists devices with "revoke". Multiple devices become possible.

The 6-digit code is not kept as a Wi-Fi fallback because without a PAKE it can be cracked offline after one MITM'd
attempt (same limit as F9). USB-only pairing (Flux/Odak) may keep the code.

## 3. Component changes

Sizes are rough added/changed lines.

### 3.1 Göz + Wake (F1, F2, F7, F8, F10)
- PC `pc/guven.py` (new, ~150): create/load PC key + self-signed cert on first run (`%APPDATA%\Moorline\pc.key`,
  user-only ACL), SPKI hash, pairing secret, device registry `cihazlar.json` (`id`, name, `sha256(jeton)`, created, last seen),
  `ssl.SSLContext` factory. Needs the `cryptography` package for cert generation (stdlib cannot create certs; whether it is
  already installed is not verified).
- PC `pc/goz.py` (~60): wrap socket in `TekSunucu` with the context; replace `eslesti()` with a token check
  (`hmac.compare_digest` against stored hashes); add `POST /eslestir`; add private-IP filter (copy Wake's `izin()` check);
  for loopback requests also require `Host` ∈ {`127.0.0.1:8787`, `localhost:8787`} (F7).
  Browser extension stays on loopback; it keeps working because the extension sends no rebinding `Host`.
- PC `pc/helm/wake.py` (~25): same TLS context; `izin()` uses the token registry; write `Zone.Identifier`
  (`[ZoneTransfer] ZoneId=3`) alternate data stream on received files (F10, ~8 lines).
- PC `pc/helm/*.js|css` + `arayuz.html` (~120): pairing screen with QR (vendored small JS QR encoder, no network),
  device list with revoke.
- iOS `ios/Ortak/Guven.swift` (new, ~170): Keychain record, `URLSessionDelegate` that pins SPKI
  (`SecTrustCopyCertificateChain` → `SecCertificateCopyKey` → `SecKeyCopyExternalRepresentation` → SHA-256, compare),
  QR scan view, parsing of the pair URL.
- iOS `Gonderici.swift`, `Bulucu.swift`, `WakeOrtak.swift`, `WakeAlici.swift` (~80): `https://`, pinning delegate on both the
  foreground and background sessions, `Authorization` header instead of `X-Cihaz`, discovery accepts an address only if TLS pin matches.
- iOS share extensions (`GozPaylas`, `WakePaylas`, ~30 each): need pin + token. Today they share data through named
  pasteboards because there is no App Group. Preferred: Keychain access group (whether it works with the current free
  signing is not verified); fallback: team-scoped named pasteboard as today (accepted risk, F15).
- ATS: no `Info.plist` change; `NSAllowsLocalNetworking` already allows local addresses and the pin is enforced in code.

### 3.2 Kumanda (F4, F5, F6, F13, F14)
- `kumanda/pc/src/cekirdek.rs` (~120):
  - Remove remote `/eslestir` (or keep it behind a "legacy pairing" switch, default off). Add `POST /yerel/cihaz {id, anahtar, ad, izinler}`.
  - **`/yerel` secret**: on start, write 32 random bytes to `%APPDATA%\Kumanda\yerel.jeton` (per-user ACL); every `/yerel`
    request must send `X-Yerel: <token>`. Stops other Windows users and sandboxed processes (F5). Helm reads the file
    (`pc/helm.py` `kumanda_istek`, `pc/helm/kumanda.py` `_post`, ~10 lines).
  - **Permission model, default deny**: each device has `izinler` (set of action ids + groups `ses`, `medya`, `kilitle`,
    `uyku`, `guc` (restart/shutdown), `uygulama:<id>`). New pairings get `ses`, `medya`, `kilitle` only. Remote `/durum`
    lists only allowed actions; `/calistir` checks before acting; audit line in `kayit.txt` stays.
  - `eylemler.txt` gets column 8 `uzak` (`1` = may be granted remotely, default empty = PC-only). The shipped defaults stay
    commented out.
  - Response MAC header `X-Imza` = HMAC(key, nonce || status || body) so the phone can ignore forged 401s (F13, ~15 + iOS ~15).
  - Move body reading out of the single accept loop or set a read timeout (F14, ~15).
- `kumanda/pc/src/ui.rs` + `pc/helm/kumanda.js` (~80): per-device permission toggles.
- iOS `ios/Goz/KumandaAg.swift` (~-40/+30): take key from unified pairing; drop code entry; verify response MAC.

### 3.3 Odak (F3, F17)
- Port Flux's handshake and `Sec` framing: `odak/panel/Engine.cs` (~120, copy `Wire.PcHandshake` / `Sec` from
  `flux/pc/Wire.cs`), `ios/Odak/OdakNet.swift` + `OdakStreamer.swift` (~150, copy `AesYon` + handshake from `FluxNet.swift`).
  Both channels (5000, 5001) use the same handshake; HKDF info `"odak v1"`. The video channel currently writes a raw byte
  stream; it must be cut into frames before encryption (exact current framing not verified).
- Lockout like Flux (5 misses → 30 s), renew code after successful pairing, and use the paired device key when present.
- **Stop-gap if this is not done before going public: hide/disable the Wi-Fi toggle (USB only).** ~5 lines.

### 3.4 Flux (F9, F16)
- `flux/pc/Wire.cs` + `ios/Flux/FluxNet.swift` (~20 each): confirmation key `mk = kOnay || deviceKey` when the phone is
  paired (32 random bytes from §2), else `kOnay || code`. Offline brute force becomes infeasible. `ver: 3` in HELLO.
- USB/loopback stays unencrypted (accepted; F16/F17 need local access).

### 3.5 Helm shell / pywebview (F11, F18, F19)
- Add a CSP `<meta>` to `arayuz.html` (`default-src 'self'; script-src 'self'; object-src 'none'`); inline scripts must move
  to files or get hashes (~size depends on current inline script, not measured).
- Audit every `innerHTML` site for `esc()` (≈90 sites in `pc/arayuz.html` and `pc/helm/*.js`).
- Bridge: move dangerous methods (Kumanda `eylemler_yaz`/run, API key save, file open) behind an explicit confirm in Python.
- Ensure release launchers never set `GOZ_DENEME`.

### 3.6 Firewall
- Installer adds rules for 8787 and 8791 scoped to `remoteip=LocalSubnet`, `profile=private` (same style as `kur.rs:41`).
  Kumanda's rule should also drop `profile=any` in favor of `private`.

## 4. Old phone versions / migration

There are no public users yet and PC + phone ship from the same repo, so a **hard cut-over** is cheapest:
- PC protocol v2 refuses plaintext on 8787/8791 (TLS-only listener; a plain HTTP request fails the handshake) and Kumanda
  refuses unprovisioned devices with `401 {"hata":"cihaz"}`, which already sends the old app to its pairing screen.
- New phone app shows "Update Moorline on the PC" when the pin/TLS handshake fails with a non-TLS response.
- Existing `eslesme.txt` and `%APPDATA%\Kumanda\cihazlar` entries are deleted on first v2 start (re-pair once via QR).
- If a softer path is ever needed: peek the first byte on 8787 (`0x16` = TLS) and serve legacy plaintext only while a
  "legacy phone" switch is on in Helm, default off, auto-off once a v2 device pairs. Not recommended.

## 5. Priority

**Before going public (must):**
1. Göz/Wake: remove TOFU, token per device, TLS + SPKI pin on phone, QR pairing (F1, F2). ~650 lines total PC+iOS.
2. Odak: disable Wi-Fi mode (5 lines) or ship the Flux-style encryption (~270 lines) (F3).
3. Kumanda: `/yerel` token file (F5); default-deny permissions with power/apps off (F6); key provisioned via TLS pairing,
   remote `/eslestir` off (F4). ~250 lines.
4. Göz: private-IP filter + loopback `Host` check (F7, F8). ~15 lines.
5. Firewall rules limited to local subnet / private profile. ~15 lines.
6. README/SECURITY.md note: LAN-only design, what is and is not protected.

**After (should):**
- Flux paired-key confirmation (F9); Kumanda response MAC + loop timeout (F13, F14); Mark-of-the-Web on Wake files (F10);
  CSP + XSS audit + bridge confirmations (F11); SSRF guard for LAN URLs and a default monthly API cap (F12);
  Keychain access group for extensions (F15); review `Global\TelKamFrame` DACL (F20); optional TLS for Kumanda.
