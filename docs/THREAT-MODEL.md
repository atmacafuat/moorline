# Moorline threat model (local network surface)

> **Note (2026-12):** the Python PC backend (`pc/goz.py`, `pc/guven.py`, `pc/helm.py`, `pc/surec.py`, `pc/helm/*.py`)
> was removed; Moorline.exe (`masaustu/`, Rust/Tauri) replaced it: pairing/TLS `masaustu/src/sunucu.rs`, Göz
> `goz.rs`/`goz_is.rs`, Wake `wake.rs`/`wake_sagtik.rs`, shell `kabuk.rs`/`main.rs`, Kumanda core `kumanda.rs`.
> File:line references to `pc/*.py` below point to the audited commit, not the current tree.

Status: audit of the code as of commit `3bf288f` (2026-11-23). Read-only review; nothing was run.
"Not verified" means the claim follows from reading the code but was not confirmed at runtime.

## 1. Scope and assets

Moorline connects one iPhone app ("Moorline", iOS target `Goz` + share extensions `GozPaylas`, `WakePaylas`) to one
Windows PC. PC side: `pc/` (Python + pywebview: Göz, Wake, Helm shell), `kumanda/` (Rust remote control core),
`flux/` (.NET second display), `odak/` (.NET phone-as-webcam).

Assets worth protecting:

- **PC code execution / power state** (Kumanda launches programs, shuts down, reboots, locks).
- **Phone camera feed** (Odak) and **PC screen content** (Flux).
- **User files** in transit (Wake, both directions) and shared photos/videos/links (Göz).
- **Personal data** on the PC: reviews, taste profile, notes, task list (`%APPDATA%\Moorline`).
- **Money**: Göz triggers paid Anthropic API calls per item and per question.
- **Pairing secrets**: Göz device UUID, Kumanda HMAC key, Flux/Odak 6-digit codes.

## 2. Attacker models

| ID | Attacker | Capabilities assumed |
|---|---|---|
| A1 | Malicious device on the same Wi-Fi | Sends arbitrary TCP/HTTP to the PC and phone; answers/advertises Bonjour/mDNS; passive sniffing is realistic on open/shared-PSK networks; active MITM via ARP spoofing / rogue AP. |
| A2 | Malicious web page in a browser on the PC | Can make cross-origin requests to `127.0.0.1` / LAN IPs (no custom headers without preflight), can use DNS rebinding to become same-origin with `127.0.0.1:<port>`. Recent Chrome "Local Network Access" prompts may block some of this (not verified, not relied on). |
| A3 | Low-privilege local process on the PC | Another process of the same user, or a process of **another Windows user** on the same machine. Loopback is shared by all users. Can connect to `127.0.0.1:*` and to `usbmuxd` (`127.0.0.1:27015`). |
| A4 | Other app on the iPhone | Can connect to the phone's loopback ports while it runs (iOS keeps background apps suspended, so this is narrow). |

Out of scope: an attacker with the same Windows user's full rights (they already own the PC), a jailbroken phone,
physical access.

## 3. Listener inventory

| # | Component | Where it listens | Interface | Discovery | Auth today | Encryption |
|---|---|---|---|---|---|---|
| L1 | Göz HTTP (`pc/goz.py`) | PC TCP **8787** | `0.0.0.0` (`127.0.0.1` in test mode), `goz.py:2410` | Bonjour `_goz._tcp` "Göz <pc>", zeroconf, `goz.py:2457` | `X-Cihaz` UUID, first device wins (TOFU) `goz.py:2162-2181`; loopback without `Origin` = no auth `goz.py:2130` | none (HTTP) |
| L2 | Wake HTTP (`pc/helm/wake.py`) | PC TCP **8791** | `0.0.0.0`, `wake.py:1134` | none of its own; phone reuses Göz address | private/loopback source IP + same `X-Cihaz` as Göz, `wake.py:526-547`; preview endpoint loopback + random token `wake.py:49,569-573` | none |
| L3 | Kumanda core (`kumanda/pc/src/cekirdek.rs`) | PC TCP **8790** | `0.0.0.0`, `cekirdek.rs:60`; non-private sources dropped `cekirdek.rs:89-92,137` | Windows `DnsServiceRegister` `_kumanda._tcp` (`os.rs:412`), also re-advertised by Göz (`goz.py:2460`) | pairing: 6-digit code → 32-byte key returned in clear (`cekirdek.rs:211-243`); then HMAC-SHA256 signed requests with ±30 s window + nonce cache (`cekirdek.rs:189-209`). `/yerel/*`: loopback + `X-Yerel: 1` + `Host` loopback (`cekirdek.rs:99-117`) | none (HMAC integrity on requests only) |
| L4 | Flux phone listener (`ios/Flux/FluxNet.swift`) | **phone** TCP **5200** | all interfaces (NWListener), `FluxNet.swift:283` | Bonjour `_flux._tcp` `FluxNet.swift:287` | USB: `{"code":"usb"}` only from loopback (`FluxNet.swift:376-392`). Wi-Fi: ECDH P-256 + HMAC confirmation keyed with on-screen 6-digit code, 5 misses → 30 s lock | Wi-Fi: AES-256-GCM per frame, counter nonces (`FluxNet.swift:15-53`, `flux/pc/Wire.cs`). USB: none |
| L5 | Odak phone listeners (`ios/Odak/OdakNet.swift`, `OdakStreamer.swift`) | **phone** TCP **5000** (video), **5001** (control) | `127.0.0.1` by default; `0.0.0.0` when "Wi-Fi" is on (`OdakNet.swift:170-185`) | none (PC types IP) | loopback: none. Wi-Fi: first line `AUTH <6 digits>` in clear (`OdakStreamer.swift:595-610`, `odak/panel/Engine.cs:253`) | none |
| L6 | pywebview internal server (`pc/helm.py`) | PC TCP random port | `127.0.0.1`, `helm.py:571-574` | none | none (bottle static files; `ilham/` re-rooted to user data `helm.py:522-524`) | none |
| L7 | Göz browser extension path | uses L1 from `127.0.0.1` | — | — | `Origin` absent or `chrome-extension://` = local, no auth | none |
| L8 | Windows right-click / spool (`wake.py:203-300`) | no socket: HKCU `*\shell\Wake` + `Directory\shell\Wake`, spool file `wake-giden.txt`, named event/mutex `Local\moorline.goz[.wake]` | per-session | — | none (same-user objects) | n/a |
| L9 | Helm ↔ child processes | stdin/stdout pipes to `flux --headless`, `odak --headless`, `kumanda --hub` | process-private | — | n/a | n/a |
| L10 | Odak virtual camera | shared memory `Global\TelKamFrame` (`odak/vcam/shared.h:30`) created by the Frame Server DLL | machine-wide | — | DACL set by the DLL (not verified) | n/a |
| L11 | usbmuxd (Apple) | PC `127.0.0.1:27015` (third-party) | loopback | — | none | none |

Firewall: only Kumanda installs a rule, scoped to `remoteip=LocalSubnet` (`kumanda/pc/src/kur.rs:41`). Göz/Wake run
under `python(w).exe` and rely on whatever the user answered in the Windows Defender prompt (could be "Public" too;
not verified on this machine).

## 4. Secrets: generation and storage

| Secret | Generated | Stored PC | Stored phone | Checked per request |
|---|---|---|---|---|
| Göz/Wake device id | `UUID()` on phone (`ios/Ortak/Sira.swift:54-58`) | `%APPDATA%\Moorline\eslesme.txt` plaintext (`goz.py:26`) | `cihaz.txt` in app container + named pasteboard `<prefix>.goz.cihaz` (team-scoped, `Sira.swift:147`) | yes, but it is a static bearer value sent in clear; Göz comparison is `==` (`goz.py:2177`), Wake uses `hmac.compare_digest` |
| Kumanda pairing code | `BCryptGenRandom` → `% 1_000_000` (`cekirdek.rs:393-396`, `os.rs:38`), 60 s, single use | memory | user types it | n/a |
| Kumanda device key | 32 bytes `BCryptGenRandom` (`cekirdek.rs:232-236`) | `%APPDATA%\Kumanda\cihazlar` hex plaintext (`cekirdek.rs:480-485`) | Keychain, `AfterFirstUnlockThisDeviceOnly` (`ios/Goz/KumandaAg.swift:57`) | yes, HMAC over method, path, time, nonce, body |
| Flux code | `Int.random` (system CSPRNG) on phone (`FluxNet.swift:71`), renewed after each successful Wi-Fi pairing | `flux` settings (`Cfg.Code`, per session) | memory | per connection (handshake) |
| Odak code | `Int.random` (`OdakStreamer.swift:592`), renewed only on Wi-Fi toggle or after 5 misses | `odak` settings | memory | per connection, compared with `==` in clear |
| Wake preview token | `secrets.token_hex(16)` per run (`wake.py:49`) | memory | n/a | yes |

Git history (6 commits) was grepped for `sk-ant-` and private-key headers: no hits. Data files (`eslesme.txt`,
`cihazlar`, `ayar.json`) live outside the repo.

## 5. Findings

Severity is for the realistic home/shared-Wi-Fi use case. IDs are referenced from `SECURITY-DESIGN.md`.

### Critical

**F1. Göz/Wake: anyone on the LAN can become "the paired phone".** `goz.py:2162-2181`
- If `eslesme.txt` does not exist (fresh install, after "forget"), the first request with *any* `X-Cihaz` value
  is written as the paired device. No code, no user confirmation. An A1 attacker who polls `GET /durum` wins the race.
- After pairing, the only credential is the static UUID sent in cleartext in every request (`ios/Ortak/Gonderici.swift:15`).
  Any sniffer (A1) learns it once and keeps it forever; there is no rotation or revocation besides deleting the file.
- Impact with the UUID: read all reviews, profile and notes (`/incelemeler`, `/profil`, `/isler`, `/ozet`, `/canli`, `/kare`);
  delete/hide/re-run reviews (`/inceleme`, `/hata`, `/sira`); spend API credit (`/oge`, `/soru`); upload up to 500 MB per item
  (`goz.py:34`); on Wake (same token, `wake.py:539-541`): drop arbitrary files into `Downloads\Wake`, list and
  **download every file the user queued for the phone** (`/wake/kuyruk`, `/wake/dosya/<id>`) and mark it delivered (`/wake/aldim`).

**F2. Phone trusts any host that answers on `_goz._tcp` / the remembered IP.** `ios/Ortak/Bulucu.swift:85-112`
- Discovery accepts the first address whose `/durum` returns 200 JSON. There is no PC identity check. An A1 attacker
  advertising "Göz <name>" (or taking over the last IP) receives the `X-Cihaz` secret and every shared photo/video/link,
  and can feed fake reviews. Same for Wake (`ios/Ortak/WakeOrtak.swift:9-12`, derives from the Göz address).

**F3. Odak Wi-Fi mode: camera stream and code in cleartext; code reusable; unlimited guessing.**
`OdakStreamer.swift:592-610`, `OdakNet.swift:246-274`, `odak/panel/Engine.cs:253`
- `AUTH 123456\n` travels in clear; video (5000) and control (5001) are unencrypted. A sniffer gets the code and live
  camera video. With the code, a new client **replaces** the current one (`OdakNet.swift:276-290`), so A1 can take over the
  camera feed and control (torch, zoom, `wifi_enabled`, ...).
- 5 wrong guesses only regenerate the code; there is no lockout or delay, so online brute force is ~10^6 connection
  attempts with nothing to stop it (time per attempt not measured).
- The code is not renewed after a successful login, so a sniffed code stays valid until Wi-Fi mode is toggled.

### High

**F4. Kumanda pairing leaks the device key and is relayable.** `cekirdek.rs:211-243`, `ios/Goz/KumandaAg.swift:125-140`
- `/eslestir` returns the 32-byte key in clear JSON over HTTP. A passive A1 present during pairing gets a permanent key
  (= remote shutdown/reboot/lock/app launch).
- The phone finds the PC by Bonjour `_kumanda._tcp` with no identity check (`ios/Goz/GozApp.swift:108`); a fake PC receives
  the typed code and can relay it to the real PC within 60 s, obtaining a key.

**F5. Kumanda `/yerel/*` is reachable by every local process, including other Windows users.** `cekirdek.rs:110-117, 399-409`
- Protection is loopback + `X-Yerel: 1` + `Host` check. That stops browsers (A2) but not A3. A3 can `POST /yerel/eylemler`
  to write any `exe`/`arg` into `eylemler.txt`, then `POST /yerel/calistir {"kuru":false}` → **code execution as the
  logged-in user** (via `os::baslat`, `os.rs:176`). It can also read the current pairing code (`/yerel/durum`), mint one
  (`/yerel/kod`), add/remove devices.

**F6. Kumanda remote permissions: every paired device gets every action.** `cekirdek.rs:146-187, 282-336`
- No per-device or per-action permission; power actions are built in (`kilitle`, `uyku`, `yeniden`, `kapat`) and the
  default `eylemler.txt` enables AnyDesk and Claude launch if installed (`cekirdek.rs:603-606`). Combined with F4 this
  turns a sniffed pairing into remote power control. (The action list itself is a whitelist: the phone cannot pass a path.)

**F7. Göz loopback trust is bypassable by DNS rebinding (read).** `goz.py:2130-2138`
- "Local" = source `127.0.0.1` and no `Origin` (or extension origin). After rebinding a page to `127.0.0.1:8787`,
  same-origin `GET`s carry no `Origin`, so `/incelemeler`, `/profil`, `/canli`, `/isler` are readable by A2.
  `Host` is not checked (Kumanda does check it). Browser LNA prompts may mitigate (not verified).
  POSTs are likely safe because browsers send `Origin` on POST (not verified for every browser).
- Any A3 process is fully trusted on Göz (by design for the extension; no token).

### Medium

**F8. Göz listens on all interfaces without a private-IP filter.** `goz.py:2410` — Wake and Kumanda filter non-private
sources; Göz does not. With a "Public" firewall answer, Göz is reachable on café Wi-Fi / any routed interface.
Combined with F1 this is the easiest remote entry.

**F9. Flux Wi-Fi: code recoverable offline by a fake phone.** Documented in `docs/protocol-flux.md` ("Bilinen sınır").
A1 advertising `_flux._tcp` gets the PC to connect, receives `Ppc = HMAC(kOnay||code, ...)` (`Wire.cs:101`) and brute-forces
the 6 digits offline. It can then impersonate the PC to the real phone (show attacker video) until the phone renews the code.
Screen content stays confidential (AES-GCM), so impact is spoofing, not disclosure.

**F10. Wake writes received files without Mark-of-the-Web.** `wake.py:690-760` — files land in `Downloads\Wake` with
no `Zone.Identifier`, so SmartScreen / Office Protected View do not treat them as internet files. With F1, an attacker can
plant `.exe`/`.lnk`/`.docm` that look like files the user sent from the phone. Names are well sanitized
(`ad_temizle`/`alt_klasor`, tests at `wake.py:1378-1383`), so path traversal is not possible.

**F11. pywebview JS bridge amplifies any XSS into code execution (not verified).** `helm.py:528` exposes `Kopru(ARKA)`;
reachable methods include Kumanda `eylemler_yaz` + run (`pc/helm/kumanda.py`), Wake file open/explorer, API key storage.
Review content (titles, notes generated from attacker-controlled pages/videos) is rendered with `innerHTML` in many
places (`pc/arayuz.html`, `pc/helm/*.js`). An `esc()` helper exists and is widely used (`arayuz.html:347`), but every
template was not audited. No Content-Security-Policy is set.

**F12. Göz as SSRF/cost proxy.** Paired (or F1) attacker can submit `http(s)://` links that the PC fetches in page mode
and summarises (`goz.py:689+`, `goz.py:822-830`), including LAN addresses; and can drive API spend (`/soru`, `/oge`).
Monthly cap defaults to `0` (`goz.py:2066`; meaning of 0 = no cap, not verified). URLs must start with `http(s)://`,
so yt-dlp/gallery-dl argument injection is not possible (`goz.py:122-124`).

### Low

**F13. Unauthenticated responses.** Kumanda signs requests only; a MITM can fake `/durum` or return
`401 {"hata":"cihaz"}`, which makes the phone delete its key (`KumandaAg.swift:178`) — forced unpair (DoS).

**F14. Kumanda single-threaded accept loop.** `cekirdek.rs:88-104` — a slow body (up to 8 KiB) from any private IP
blocks all requests (DoS). Wrong pairing codes from A1 trigger the 60 s lock even when no code is active (pairing DoS).

**F15. Secrets at rest in plaintext files.** `eslesme.txt`, `%APPDATA%\Kumanda\cihazlar` (hex keys). Readable by the same
user only (default ACLs; not verified). On the phone the Göz id is also on a team-scoped named pasteboard.

**F16. Loopback-only phone listeners (A4).** Flux accepts unencrypted `{"code":"usb"}` and Odak accepts any client from
`127.0.0.1` on the phone; another iOS app could connect while it runs. iOS suspends background apps, so the window is small.

**F17. USB path via usbmuxd (A3).** Any local process can open `127.0.0.1:27015` and tunnel to phone ports 5000/5001/5200,
i.e. read the Odak camera stream or drive Flux while the phone is plugged in and the screen is open.

**F18. pywebview file server (A2/A3).** Random loopback port serves the code directory and `ilham/` (reviews, frames) with
no token and no `Host` check (`helm.py:522-574`). A2 needs to guess the port and rebind; A3 of another user could read data.

**F19. Test hook.** `POST /deneme/js` evaluates JS in the window, only when `DENEME` is set and from loopback (`goz.py:2224`).
Fine for tests; make sure release builds never set `GOZ_DENEME`.

**F20. Odak shared memory DACL** (`Global\TelKamFrame`): not reviewed (DLL source sets it); a local process able to
write it could inject webcam frames. Not verified.

### Already good (keep)

- Flux Wi-Fi: ECDH + HKDF + key confirmation + AES-256-GCM with counter nonces and length in AAD; constant-time compares;
  attempt lockout on the phone; fake phone cannot finish a session.
- Kumanda: HMAC request signing with timestamp + nonce replay cache; constant-time verify (`verify_slice`); private-IP
  filter; `/yerel` `Host` check against rebinding; body limits.
- Wake: private-IP filter, constant-time token compare, robust filename/folder sanitising, disk-space check, partial
  files cleaned up, preview endpoint gated by loopback + random token.
- Göz: `Origin`-based block of normal web pages for POSTs; upload size cap; id sanitising; `SO_EXCLUSIVEADDRUSE`.
- Odak listens on loopback only unless the user enables Wi-Fi.
