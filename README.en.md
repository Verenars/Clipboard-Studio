# Clipboard Studio

**A native clipboard manager for Apple Silicon Macs** · macOS 26+ · Rust 2024 · [MIT](LICENSE) · [Türkçe](README.md)

Press **Control + V** to open a shelf of recent clips on the display under your pointer. Click a card to paste it back into the previous app. The interface is in Turkish.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/pano-koyu.png">
  <img src="docs/pano.png" alt="Clipboard Studio showing sample code, a link, text, an image and a Finder selection">
</picture>

- Search by app, date, board, file extension or content. Try `app:Safari tür:bağlantı son:7g` for links copied from Safari in the past week.
- Pin clips, group them on boards, combine text into a draft or convert a color between HEX and RGB.
- Preview a file with Space, extract text from an image on your Mac with Apple Vision or save a card as a file.
- Queue selected clips with **⇧⌘C** and paste the next one with **⌃⌥⌘V**.

## Try it locally

Use an Apple Silicon Mac with macOS 26 or later, a current Xcode installation and [rustup](https://rustup.rs/). Run these commands at the root of the downloaded source tree.

```sh
rustup update stable
cargo pack-studio
open -n "dist/adhoc/Clipboard Studio.app" --args --demo
```

The demo uses sample cards and a separate pasteboard. The default build signs locally without a certificate. Build on the Mac where you will run it. This repository distributes source code only.

Quit the demo with **⌘Q** and run `open "dist/adhoc/Clipboard Studio.app"` to start recording new copies. Allow clipboard access for history. One-click paste needs separate macOS permission to control the destination app. Without it, use **⌘V** after selecting a clip. Change the default shortcut in **Ayarlar → Panel kısayolu** if it conflicts with another app. Win + V works when your Windows key maps to Control.

## Privacy

History, pins and boards are held in memory by default and disappear when you quit. Preferences are stored locally. Optional disk history and backups are **unencrypted**. Locking a board limits visibility inside the app. Filtering can miss sensitive data. Pause capture with **⌘T** in the panel before copying secrets.

[Security](SECURITY.md) · [Contributing](CONTRIBUTING.md) · [User guide in Turkish](docs/kullanim.md) · [Build and test guide in Turkish](docs/gelistirme.md) · [Benchmarks](docs/performans.md)
