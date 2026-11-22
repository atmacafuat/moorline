# Moorline

Moorline: control your PC from your iPhone and use the phone as a second display or camera.

Work in progress.

License: Apache-2.0

## Security (v1)

LAN-only. The phone talks to one HTTPS endpoint on the PC (port 8787, self-signed certificate pinned on the phone),
paired once by QR and approved on the PC; every device has its own revocable token, and PC-control actions are off
until enabled per device. Kumanda and other local APIs listen on 127.0.0.1 only and require a local token.
Flux/Odak streaming over Wi-Fi is disabled (USB only). Not protected: other programs running as the same Windows user,
an unlocked phone in someone else's hands. Details: `docs/SECURITY-DECISIONS.md`, `docs/PROTOCOL-V2.md`.
Optional firewall rule (Private profile, local subnet): `pc/tools/guvenlik_duvari.ps1` (admin).
