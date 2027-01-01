<p align="center">
  <img src="assets/logo.png" alt="Henosis" width="128">
</p>

<h1 align="center">Henosis</h1>

<p align="center">All-in-one livestream app for Windows, written in Rust. Free, no API keys.</p>

> [!WARNING]
> **Pre-alpha, version 0.0.1.** Expect bugs, unfinished features and changes between versions. Several features are not yet tested on real streams. Do not rely on it for an important live.

<p align="center">
  <a href="https://tako.id/Henosis">Donate</a>
</p>

<p align="center">
  <b>English</b> · <a href="README.id.md">Bahasa Indonesia</a>
</p>

## Features

The first module is **LiveChat**. Every part of it can be turned on or off.

- YouTube, TikTok, Twitch and Kick chat in one window, with platform logos, emotes, connection status and viewer counts.
- Combined, stacked or side-by-side layout. Row style, colors, role icons and logos are adjustable.
- All, Gift and Bot tabs, search, and filters for bots, `!` commands and specific users.
- Gift and donation cards (Super Chat, TikTok gifts, Twitch subs, bits and raids, Saweria, Tako) with gift pictures.
- Resizable pop-out: transparent or bubble background, always on top, click-through, edge snapping, optionally hidden from screen capture.
- OBS overlay with 8 themes and a live preview. Edit it in the app or in a browser, or upload your own CSS.
- Separate OBS gift alert overlay with its own link.
- Read chat on your phone by scanning a QR code.
- OBS WebSocket: reconnect when you go live, connection, bitrate and dropped-frame warnings.
- A notice when a platform cannot be reached from your country.
- A ↺ button on changed options to restore the default.
- YouTube Shorts as a second live when you double stream.
- Color emoji come as a download pack you can remove to save space.
- Export, import and delete your data.
- English and Indonesian.

## Requirements

- Windows 10 or 11, 64-bit.
- OBS Studio for the overlays.

## Install

1. Download `Henosis-Setup.exe` from [Releases](https://github.com/GalacticID/Henosis/releases) and run it. It installs for your user only, without admin rights.
2. Or download `Henosis.exe` alone and run it from any folder.

The files are not code-signed, so Windows SmartScreen or Defender may warn you. Check that they came from this repository before allowing them. Checksums are in `SHA256SUMS.txt`.

On first start Henosis downloads the emoji pack (about 11 MB) from the [noto-emoji](https://github.com/googlefonts/noto-emoji) repository. Remove it in *Settings > General > Modules*; updates will not bring it back.

Updates are checked only when you ask (or at startup if you turn that on) and installed only when you press *Update now*.

## Setup

1. **Accounts**: turn on a platform and enter the channel name.
2. **OBS Overlay**: press *Copy overlay URL* and add it in OBS as a Browser Source.
3. **Gift alerts**: press *Copy alert URL* and add it as a second Browser Source.
4. **Phone**: allow phones on the same Wi-Fi, allow it in Windows Firewall, scan the QR code.
5. **OBS**: in OBS open *Tools > WebSocket Server Settings*, enable it, and copy the password into Henosis.
6. **Saweria**: enter your stream key.
7. **Tako**: choose *Public link* (shared quota) or *Private link* (your own relay, guide inside the app). Paste the Webhook URL into the Tako dashboard, copy the Webhook Token from Tako into Henosis, save, then press *Test Notification*.

## Usage

| Key | Action |
|---|---|
| Ctrl+F | Search chat |
| Ctrl+P | Open or close the pop-out |
| Ctrl+Shift+L | Lock or unlock the pop-out (click-through) |

All three can be changed in *Settings > Hotkeys*. Settings are applied with the Save bar.

## Troubleshooting

| Problem | What to do |
|---|---|
| Overlay is blank in OBS | Keep Henosis open, check that the local server is on, and copy the URL again after creating new keys. |
| Pop-out is hidden behind a game | Use borderless or windowed mode. Nothing can draw over exclusive fullscreen. |
| Platform shows as unreachable | Your provider or country may block it. Henosis cannot bypass blocks. |
| Tako donations do not arrive | Check the Webhook URL and Token. The public link also has a daily limit that resets at 00:00 UTC. |
| Phone cannot open the page | Same Wi-Fi, and allow Henosis in Windows Firewall. |

Still stuck? Email henosis.app+bugreport@gmail.com and include the contents of the Log tab.

## Privacy

Henosis has no accounts and no telemetry. It connects to:

- the streaming platforms you turn on, and their image servers for emotes, badges and gift pictures;
- the Tako relay, only when Tako is on (donation data passes through it);
- `cloudflare.com`, to read your country code when a platform is unreachable (can be turned off);
- GitHub, to download the emoji pack, and to check for and download updates.

YouTube, TikTok, Twitch viewer counts, Kick and Saweria use **unofficial** endpoints that can change at any time.

## Data and uninstall

Settings live in `%APPDATA%\Henosis`. The OBS password, stream key and tokens are stored as **plain text** (only the TikTok session is encrypted on Windows), so do not share that folder, or URLs containing `?k=`. *Settings > Info > Data* exports settings (without passwords and tokens), imports them, or deletes everything. The uninstaller also deletes this folder unless you untick the box.

## Build from source

Needs [Rust](https://rustup.rs) 1.95 or newer.

```
cargo build --release
```

The result is `target/release/Henosis.exe`. The public Tako link only exists if the relay address is set at build time through the `HENOSIS_RELAY` environment variable (in GitHub Actions, a secret or variable with the same name).

To add a language, copy `lang/en.json` to `%APPDATA%\Henosis\lang\<code>.json`, translate it and restart. To ship it with the app, add it to `BUILTIN` in `src/i18n.rs`.

| Folder | Contents |
|---|---|
| `src/platforms/` | platform connectors |
| `src/ui/` | windows (egui) |
| `src/hub.rs` | chat, gift and status history |
| `src/server.rs`, `web/` | overlays, editor, phone page |
| `src/obs.rs` | OBS WebSocket |
| `relay/` | Tako webhook relay: Cloudflare Worker and Node server |
| `assets/tutorial/` | overlay CSS guide and example |
| `installer/` | Windows installer |

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for how to add features, and for how releases are published.

## AI disclosure

This project is built with AI assistance. Not everything has been reviewed or tested yet.

## License

Code: [MIT](LICENSE). Montserrat font: [SIL OFL](assets/fonts/OFL.txt). Inter font: [SIL OFL](assets/fonts/Inter-LICENSE.txt). Noto Color Emoji (downloaded pack) and [Plus Jakarta Sans](assets/fonts/PlusJakartaSans-OFL.txt): SIL OFL. Platform logos are trademarks of their owners.

Role icons:

- <a href="https://www.flaticon.com/free-icons/sword" title="sword icons">Sword icons created by Magnific - Flaticon</a>
- <a href="https://www.flaticon.com/free-icons/star" title="star icons">Star icons created by Ilham Fitrotul Hayat - Flaticon</a>
- <a href="https://www.flaticon.com/free-icons/heart" title="heart icons">Heart icons created by Magnific - Flaticon</a>
- <a href="https://www.flaticon.com/free-icons/check-mark" title="check mark icons">Check mark icons created by Iamkikirizky - Flaticon</a>
