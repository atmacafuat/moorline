<p align="center">
  <img src="site/img/icon.png" width="96" height="96" alt="">
</p>
<h1 align="center">Moorline</h1>
<p align="center">Control your Windows PC from your iPhone, and move files, text and sound between them.<br>Free, open source, no account.</p>
<p align="center">
  <a href="https://github.com/atmacafuat/moorline/releases/latest"><b>Download</b></a> ·
  <a href="https://atmacafuat.github.io/moorline/">Website</a> ·
  <a href="#install">Install</a> ·
  <a href="SECURITY.md">Security</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="site/img/remote-dark.webp">
  <img src="site/img/remote-light.webp" alt="Moorline on Windows: volume, brightness, media, power and app shortcuts for the phone">
</picture>

## What it does

| | |
| --- | --- |
| **Remote** | Touchpad and keyboard, volume, brightness, media keys, app shortcut grid, lock, sleep, restart, shut down and Wake-on-LAN. Live CPU, memory and NVIDIA GPU load on the phone. |
| **Transfer** | Files and folders both ways: the share sheet on the iPhone, right-click or drag and drop on the PC. Share a web page to Transfer and it opens in the PC's browser. |
| **Clipboard** | With sync turned on and Moorline open on the phone, copied text is shared between the two. The PC keeps the last 20 copies from both in memory only, keeps one phone's text out of another phone's list, and skips what Windows password managers mark as private. |
| **Sound** | Phone audio through your PC speakers, over Bluetooth or USB. |
| **Göz** (optional) | Share a Reel, Short or article and get a short AI review of it. Uses your own API key. |
| **Display, Camera** (early) | The iPhone as a second screen or webcam over USB. [Extra drivers needed](#second-screen-and-camera). |

<table>
  <tr>
    <td><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/transfer-dark.webp"><img src="site/img/transfer-light.webp" alt="Transfer page with a file arriving from the phone"></picture></td>
    <td><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/clipboard-dark.webp"><img src="site/img/clipboard-light.webp" alt="Clipboard page with recent copies"></picture></td>
  </tr>
  <tr>
    <td><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/sound-dark.webp"><img src="site/img/sound-light.webp" alt="Sound page connected over Bluetooth"></picture></td>
    <td><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/goz-dark.webp"><img src="site/img/goz-light.webp" alt="Göz page with reviewed posts"></picture></td>
  </tr>
</table>

Screens show sample data. The interface is available in English and Turkish.

## Install

You need both halves: the Windows app and the iPhone app.

### Windows

1. Download `Moorline_<version>_x64-setup.exe` from the [latest release](https://github.com/atmacafuat/moorline/releases/latest) and run it. It installs for the current user, without admin rights.
2. The installer is not code-signed, so Windows may warn about an unknown publisher. Choose **More info**, then **Run anyway**.
3. For Sound, Display and Camera, install the [.NET 10 Desktop Runtime](https://dotnet.microsoft.com/download/dotnet/10.0).
4. For USB features, install [Apple Devices](https://apps.microsoft.com/detail/9np83lwlpz9k) from the Microsoft Store.

Built and tested on Windows 11, 64-bit. The app updates itself.

### iPhone

Moorline is not on the App Store, so you sign it with your own Apple ID.

1. Download [`Moorline.ipa`](https://github.com/atmacafuat/moorline/releases/latest/download/Moorline.ipa) to your computer.
2. Install it with [Sideloadly](https://sideloadly.io) or [AltStore](https://altstore.io).
3. Open Moorline on the PC and scan its QR code with the phone. Approve the phone on the PC when the six digits match.
4. Switch on the permissions you want this phone to have. They are all off at first.

Needs iOS 26 or later. With a free Apple ID the app has to be signed again every seven days.

### Second screen and camera

These two work over USB only, and the installer does not set up their Windows drivers yet. Both scripts need an administrator PowerShell and a copy of this repository.

- **Display** needs an NVIDIA graphics card (it encodes with NVENC) and the virtual display driver in [`flux/surucu`](flux/surucu): run `kur.ps1`. Without the driver it stops with an error instead of mirroring your main screen.
- **Camera** needs the virtual camera in [`odak/vcam`](odak/vcam): build it with `build.bat` (Visual Studio 2026 Community with C++ tools), then run `kur.ps1`. Keep the folder where it is: Windows and the installed app both use the files in `odak/vcam/bin`. If you move it, run `kur.ps1` again.

## Security

Moorline works on your local network only. The phone talks to one HTTPS endpoint on the PC (port 8787) and accepts only the certificate it saw when you paired. Each phone has its own token that you can revoke, and PC control stays off until you allow it for that phone.

It does not protect you from other programs running as your Windows user, or from someone holding your unlocked phone. Details: [security decisions](docs/SECURITY-DECISIONS.md), [threat model](docs/THREAT-MODEL.md), [protocol](docs/PROTOCOL-V2.md). To report a problem privately, see [SECURITY.md](SECURITY.md).

An optional firewall rule for private networks is in `pc/tools/guvenlik_duvari.ps1` (run as administrator).

## Build from source

Windows app (Rust, .NET 10 SDK, Node.js):

```powershell
dotnet build pc/ses/Ses.csproj -c Release
dotnet build flux/pc/Flux.csproj -c Release
dotnet build odak/panel/Odak.csproj -c Release
cd masaustu
cargo build --release
```

iPhone app (macOS, Xcode 26, [XcodeGen](https://github.com/yonaskolb/XcodeGen)):

```sh
cd ios
xcodegen generate
open Goz.xcodeproj
```

Every push to `main` that touches `ios/` also builds an unsigned `.ipa` on GitHub Actions.

| Folder | What is in it |
| --- | --- |
| `masaustu` | Windows app: Rust and Tauri |
| `pc` | Its interface, the Sound helper and tests |
| `kumanda` | Remote control core |
| `flux`, `odak` | Display and Camera helpers for Windows |
| `ios` | iPhone app: SwiftUI |
| `site` | Website |

Code comments and some internal docs are in Turkish.

## License

[Apache 2.0](LICENSE)
