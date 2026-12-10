# Security decisions (binding, 2026-11-23)

Inputs: `THREAT-MODEL.md`, `SECURITY-DESIGN.md`, `SECURITY-REVIEW-SOL.md`. Where they disagree, this file wins.

> **Note (2026-12):** the Python backend these decisions were first implemented in is gone; Moorline.exe (`masaustu/`)
> implements them: certificate generated in Rust (`sunucu.rs`, no `cryptography` package), and the UI is served by the
> `moorline://` protocol with a CSP header (`main.rs`, `sayfalar::CSP`) instead of the pywebview HTTP page server.

1. **One pinned HTTPS endpoint on the PC** (Göz server) for Göz, Wake and Kumanda operations. iOS is always the TLS client. Kumanda's own HTTP listener stops listening on the LAN; it is reached only through the Göz endpoint over authenticated local IPC (loopback + token file with a user-only ACL).
2. **Certificate:** generated on first run with the `cryptography` package (added as a dependency; bundled by the installer later). Self-signed EC P-256, long-lived. No HTTP fallback, ever. Pin = SHA-256 of the whole DER certificate (simplest, avoids SPKI representation bugs).
3. **Enrollment:** pairing window is opened only by the user on the PC (button). It shows a QR with `{host, port, cert fingerprint, one-time secret}`; secret is single-use, expires in 2 minutes, attempts throttled. The PC UI shows the new device and the user approves it. Result: per-device random bearer token (stored hashed on PC, in Keychain on iOS) + per-device independent Kumanda key. Manual-entry fallback: none in v1 (QR only).
4. **Revocation:** per-device revoke in Settings invalidates token + Kumanda key and closes sessions.
5. **Hard migration:** legacy `X-Cihaz` TOFU pairing, Kumanda remote pairing and six-digit Wi-Fi modes are removed. Everyone re-pairs once.
6. **Permissions default-deny:** a new device gets no Kumanda capability until the PC user enables each one; enforced server-side.
7. **Flux and Odak Wi-Fi modes are disabled in v1** (USB only). Authenticated stream transport (high-entropy paired keys, fresh ECDH, AEAD framing) is a post-release item.
8. **Local APIs:** no originless-loopback bypass. Göz local endpoints and the pywebview data server require the local token; `Host` header must be `127.0.0.1`/`localhost` with the expected port (anti-rebinding).
9. **Resource bounds:** socket/handshake timeouts, bounded concurrent unauthenticated connections, upload size and concurrency caps.
10. **Odak shared memory:** ACL restricted to the current user (+ the service identity it needs).
11. **UI:** add a CSP to the pywebview pages; escape all inserted text (review F11).
12. **Firewall:** rules scoped to Private profile + local subnet.
13. **Conch (phone audio) Wi-Fi path is disabled in v1**, same reason as #7 (no unpaired plain TCP). Conch = Bluetooth (Windows A2DP sink, OS pairing) + USB broadcast (PC dials the phone's loopback port 5310 through usbmux). The PC listens on no port for Conch; the iOS broadcast extension never dials the PC over the network. Protocol: `protocol-conch.md`.

Out of scope for v1 (documented as known limitations): same-user malicious processes, physically unlocked phone.
