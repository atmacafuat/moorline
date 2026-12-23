# Moorline protocol v2 (iPhone ↔ PC), security phase

Binding decisions: `SECURITY-DECISIONS.md`. This document is the complete contract the iOS apps (Göz app, its share
extensions, Wake, the "PC" / Kumanda tab) must follow. Older documents (`protocol-goz.md`, `protocol-kumanda.md`) still
describe the **payloads** of the Göz and Wake endpoints; everything about transport, pairing and authentication in them
is replaced by this file. PC implementation: `masaustu/src/sunucu.rs` (TLS, pairing, auth), `masaustu/src/goz.rs` + `goz_is.rs` (Göz),
`masaustu/src/wake.rs` (Wake).

## 1. Summary

- One endpoint on the PC: **HTTPS on port 8787** (Göz server). Göz, Wake and Kumanda all go through it.
  Port 8791 (old Wake) and 8790 (Kumanda) are no longer reachable from the network. Plain HTTP is never accepted.
- The PC presents a long-lived **self-signed ECDSA P-256 certificate**. The phone pins **SHA-256 of the whole DER
  certificate**. No CA, no hostname check: the pin is the identity.
- Pairing is **QR only**, opened by the user on the PC, and **approved by the user on the PC**.
- Each device gets a random **bearer token** (all requests) and an independent **Kumanda key** (HMAC for Kumanda requests).
- Kumanda permissions are **default deny**; the PC user enables each capability per device.
- Flux and Odak Wi-Fi modes are disabled in v1 (USB only). The iOS apps must hide/disable their Wi-Fi options and must not
  listen for or accept Wi-Fi stream connections.

## 2. Discovery

- Bonjour `_goz._tcp`, port 8787, instance `Göz <PC name>` (unchanged). `_kumanda._tcp` is **no longer advertised**.
- Bonjour data is unauthenticated: treat every resolved address only as a candidate. A candidate is accepted only after a
  TLS handshake whose certificate matches the stored pin (section 4). Try all addresses (Bonjour + the `h` list from the
  QR), keep the first that matches.

## 3. Pairing (QR)

### 3.1 QR payload

The PC (Moorline ▸ Göz ▸ Settings ▸ "Eşleştir") shows a QR code (byte mode, ECC level M) whose text is a URL:

```
moorline://pair?v=2&h=<ip>[,<ip>...]&p=<port>&f=<pin>&s=<secret>&n=<pc name>
```

| key | meaning |
|---|---|
| `v` | protocol version, must be `2` (reject anything else) |
| `h` | comma-separated IPv4 addresses of the PC (may be stale; also use Bonjour) |
| `p` | HTTPS port (8787) |
| `f` | pin: SHA-256 of the DER certificate, **64 lowercase hex chars** |
| `s` | one-time secret: 16 random bytes, **base64url without padding** (22 chars) |
| `n` | PC name, percent-encoded (display only) |

Rules for the phone:
- Only scan from the app's own scanner screen. Never enroll because a `moorline://` deep link was opened; if the app
  registers the scheme at all, it may only prefill the scanner flow and must ask the user.
- Never log, persist or put the secret on the pasteboard. Discard it after the enrollment request.
- The secret is valid for **120 s**, works **once**, and the window closes after **5 wrong attempts** (user reopens it).

### 3.2 Enrollment request

Over a pinned TLS connection (section 4) to `h`/Bonjour address and port `p`:

```
POST /eslestir
Content-Type: application/json

{"sir": "<s from QR>", "ad": "<device name, max 40 chars, e.g. iPhone · Ayşe>"}
```

- `200` → `{"cihaz": "<8 hex id>", "jeton": "<bearer token, base64url, 43 chars>", "kumanda": "<base64, 32 bytes>",
  "ad": "<PC host name>", "durum": "bekliyor"}`
- `401 {"hata":"sir"}` → wrong, expired, already used or no pairing window open. Ask the user to show a new QR.

The token and the Kumanda key appear on the network **only in this response**. Store in the Keychain
(`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`), together with the pin, device id, PC name and last good address:
`{pin, cihaz, jeton, kumanda, ad, hosts}`. Share extensions need the same record (Keychain access group; see section 9).

### 3.3 Approval

The new device is **not approved** yet. Every endpoint returns `403 {"hata":"onay"}` until the PC user presses
"Onayla". The phone shows "Approve on the PC" and polls `GET /durum` every 2 s (max ~5 min):
- `403 {"hata":"onay"}` → still waiting
- `200` → approved, pairing done
- `401 {"hata":"jeton"}` → the PC user rejected it; wipe the stored record, back to the scanner.

## 4. TLS and pinning (every request, every session)

- URL scheme is always `https://<ip>:<port>`. Never `http://`, never a fallback.
- In `urlSession(_:didReceive:completionHandler:)` (session- **and** task-level, including background sessions and both
  share extensions) for `NSURLAuthenticationMethodServerTrust`:
  1. `let chain = SecTrustCopyCertificateChain(trust)`; take the leaf (index 0). Missing → cancel.
  2. `SHA256(SecCertificateCopyData(leaf))` → lowercase hex; compare with the stored pin in constant time.
  3. Equal → `.useCredential, URLCredential(trust: trust)`. Otherwise → `.cancelAuthenticationChallenge`.
  - Do **not** call `.performDefaultHandling`, do not accept "valid public CA certificate OR pin", do not check the
    hostname/IP (the PC address changes with DHCP).
- No pin stored → no request (except the pairing flow, which uses the pin from the QR).
- Redirects: the PC never redirects; refuse them (`willPerformHTTPRedirection` → `completionHandler(nil)`).
- TLS 1.2 or 1.3; the server certificate never changes unless the user deletes the PC data — a pin mismatch is shown as
  "PC identity changed, pair again" and must never be auto-accepted.
- ATS: `NSAllowsLocalNetworking` (already in `Info.plist`) allows the local HTTPS loads; the pin is enforced in code.

## 5. Authentication header

Every request after pairing carries:

```
Authorization: Bearer <jeton>
```

`X-Cihaz` is gone (ignored). Keep the token out of URLs, logs, analytics, the pasteboard and UI.

## 6. Endpoints

All on `https://<pc>:8787`, all need the bearer token of an **approved** device.

### 6.1 Göz
Same paths, headers (except `X-Cihaz`) and JSON bodies as `protocol-goz.md`:
`GET /durum`, `POST /oge` (+ `HEAD /oge/<id>` resume), `GET /incelemeler`, `GET /kare/<id>/<n>`, `GET /profil`,
`GET /isler`, `POST /is`, `GET /ozet`, `POST /geri`, `GET /canli`, `POST /sira`, `POST /inceleme`, `POST /hata`,
`POST /soru`, `POST /goruldu`.

`GET /durum` returns `{"ad": "<PC>", "uygulama_surum": "<x.y.z>"}` (PC app version). A missing `uygulama_surum` means an
older PC app.

### 6.2 Wake (moved from port 8791 to 8787)
Same paths and payloads as before (`masaustu/src/wake.rs`, `protocol-goz.md` "Wake"):
`GET /wake/durum`, `POST /wake/al`, `GET /wake/kuyruk`, `GET /wake/dosya/<id>`, `POST /wake/aldim/<id>`.

### 6.3 Kumanda (through Göz; the phone never talks to 8790)

Requests additionally carry an HMAC signature with the device's Kumanda key (32 bytes from pairing):

```
X-Zaman: <unix seconds>
X-Nonce: <16 random bytes, 32 hex chars, new for every request>
X-Imza:  hex( HMAC-SHA256( key, METHOD + "\n" + PATH + "\n" + X-Zaman + "\n" + X-Nonce + "\n" + BODY ) )
```

- `PATH` is the exact request path, e.g. `/kumanda/calistir` (no query). `BODY` is the exact bytes sent (empty for GET).
- Clock window ±30 s; a nonce is accepted once.

| request | response |
|---|---|
| `GET /kumanda/durum` | `{"ad": "<PC>", "eylemler": [...], "ses": {"seviye": 0-100\|null, "sessiz": bool} \| null, "izinler": [...]}` |
| `POST /kumanda/calistir` `{"id": "<action id>"}` | `{"durum":"basladi"}` · `{"durum":"zaten"}` · `{"durum":"bekliyor","sure":5}` (restart/shutdown after 5 s) · `{"durum":"hata","neden":"bulunamadi"\|"baslatilamadi"}` |
| `POST /kumanda/vazgec` `{}` | cancels the pending restart/shutdown: `{"durum":"iptal","id":"kapat"}` or `{"durum":"hata","neden":"bekleyen yok"}` |
| `POST /kumanda/ses` `{"islem": "+"\|"-"\|"sessiz"}` | `{"seviye": n\|null, "sessiz": bool}` |
| `GET /kumanda/ag` | Wake-on-LAN info, any approved device, no permission: `{"mac":"<12 hex>","yayin":"<IPv4 broadcast>"}` or `{}`. Also returned as `ag` in the `POST /eslestir` reply. Phone stores it and, with the PC off, sends a magic packet (6x `FF` + MAC x16, 102 bytes) by UDP to port 9 (broadcast address and 255.255.255.255). |

`eylemler` items: `{"id","ad","simge" (SF Symbol),"tur": "uygulama"|"guc","acik"?: bool,"one"?: true,"onay"?: true}`.
**Only actions the device is permitted to run are listed.** `ses` is `null` without the `ses` permission.

Permissions (`izinler`), all off for a new device, toggled only on the PC (Moorline ▸ Göz ▸ Settings ▸ device):
`ses` (volume keys) · `kilitle` (lock) · `uyku` (sleep) · `guc` (restart + shutdown + cancel) · `uygulama:<id>` (one app) · `deck` (shortcut grid: read + press) · `deck_duzen` (edit grid keys) · `ac` (open a web link, `C-PROTOKOL.md` §6).
With no permissions the PC tab shows an empty state: "Enable actions on the PC (Moorline ▸ Göz ▸ Settings)".

**Shortcut grid (deck).** Stored in `%APPDATA%\Kumanda\deck.json` (replaces `eylemler.txt`; on first start the old file is imported once and left in place).
`{"surum":1,"uygulamalar":[<former eylemler.txt rows>],"sayfalar":[{"ad","tuslar":[12 × null | {"ad","simge","kisa":<eylem>,"uzun"?:<eylem>}]}]}`.
`eylem` (`tur`): `uygulama {id}` (catalog app, open or bring to front) · `ac {hedef}` (file/URL; from the phone only `http(s)`) · `tus {tuslar:"ctrl+shift+esc"}` · `metin {metin}` (≤500 chars, Unicode) · `medya {islem: oynat|ileri|geri|ses+|ses-|sessiz}` · `coklu {adimlar:[…≤10, may contain bekle {ms}, total wait ≤10 s]}` · `sayfa {sayfa:n}` (phone-side page change).

| request | permission | response |
|---|---|---|
| `GET /kumanda/deck` | `deck` | the deck without `exe`/`arg`/`surec` |
| `POST /kumanda/deck/bas` `{"sayfa":n,"konum":0-11,"uzun"?:bool}` | `deck` (+ `uygulama:<id>` for every app the action touches) | `{"durum":"basladi"\|"zaten"\|"sayfa","sayfa"?:n}` · `{"durum":"hata","neden":…}` |
| `POST /kumanda/deck/tus` `{"sayfa":n,"konum":0-11,"tus":{…}\|null}` | `deck_duzen` | the new deck (as `GET`) · 400 `{"hata":"gecersiz","neden":…}` |

`sayfa` = page count appends a page; trailing empty pages are dropped. Multi actions return `basladi` immediately and run on the PC.

## 7. Errors

| status | body | phone action |
|---|---|---|
| 401 | `{"hata":"jeton"}` | token unknown or revoked: wipe the Keychain record, go to pairing |
| 403 | `{"hata":"onay"}` | paired but not yet approved on the PC: show "Approve on the PC", poll |
| 401 | `{"hata":"sir"}` | (`/eslestir` only) bad/expired/used QR secret |
| 401 | `{"hata":"zaman"\|"nonce"\|"imza"\|"tekrar"}` | Kumanda signature problem: check clock, new nonce, retry once |
| 403 | `{"hata":"izin"}` | Kumanda action not permitted for this device |
| 503 | `{"hata":"kapali"}` | Kumanda core not running on the PC |
| 503 | `{"hata":"mesgul"}` | too many uploads at once (limit 4): retry later with resume |
| 413 / 400 / 404 / 409 | as in `protocol-goz.md` | unchanged |
| TLS failure / pin mismatch | — | never retry over HTTP; "PC identity changed, pair again" |

## 8. Revocation and sessions

- The PC user can remove a device at any time ("Kaldır" / "Reddet"). Token and Kumanda key become invalid together,
  open connections of that device are closed immediately (an upload or download in progress aborts).
- The next request gets `401 {"hata":"jeton"}` → wipe the record and show pairing.
- Multiple devices may be paired; each has its own token, key and permissions.

## 9. iOS implementation notes

- Use one pinning delegate type for: discovery probe, foreground session, background upload/download sessions, Wake,
  Kumanda and both share extensions (`GozPaylas`, `WakePaylas`).
- Share extensions need `{pin, jeton, hosts}`: preferred a Keychain access group shared with the app. Do not pass the
  token through named pasteboards.
- Background `URLSession` uploads work with pinning (server trust challenges are delivered to the session delegate).
- Remove: `X-Cihaz` UUID, old "first device wins" pairing, Kumanda six-digit code pairing and its UI, `_kumanda._tcp`
  browsing, any `http://` URL, Flux/Odak Wi-Fi mode UI and listeners.
- Migration: on first launch of the new app, delete old pairing state and show the QR pairing screen. An old app talking
  to a new PC fails the TLS handshake (no HTTP fallback), which is intended.

## 10. Server limits (for client timeouts)

- TLS handshake must finish within 10 s; idle socket timeout 60 s; at most 64 concurrent connections.
- At most 4 concurrent large uploads (`POST /oge`, `POST /wake/al`), `/oge` body ≤ 500 MB, Kumanda bodies ≤ 8 KB.
- One request per connection is fine (the Göz server answers HTTP/1.0-style and closes); Wake downloads of folders use
  chunked transfer encoding as before.

## 11. Known limitations (v1, out of scope)

Same-user malicious processes on the PC, a physically unlocked phone. Bonjour advertisements are not authenticated
(the pin covers this).
