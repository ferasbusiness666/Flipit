# Flipit

Convert images from the Windows right-click menu. Select one or many files, right-click, then
**Flipit → to PNG** (or JPG, WebP, BMP, GIF, ICO, TIFF). Done, no window.

- One standalone `flipit.exe`, no runtimes to install, no admin rights.
- Many files at once are converted in parallel by a single Flipit process.
- A notification says when it's done; batches of more than 10 files show a progress window.
- Never overwrites: `photo.png` becomes `photo (1).png` if needed.

## Install

Download from [Releases](https://github.com/ferasbusiness666/flipit/releases):

- **Flipit-Setup-x.y.z.exe**: installs for your user, adds the menu and a Start menu entry.
  Uninstall from Settings → Apps.
- **flipit.exe** (portable): put it anywhere, then run `flipit.exe --register` once.
  `flipit.exe --unregister` removes the menu. Don't move the exe after registering (or register again).

On Windows 11 the menu is under **Show more options**.

## Use

- **to PNG / to JPG / …** converts right away with your default settings.
  A file's own format isn't offered.
- **More options…** opens a small window for this batch: format, quality, resize, output folder,
  and whether to move the originals to the Recycle Bin.
- **Settings**: start Flipit from the Start menu (or run `flipit.exe` with no arguments).
  Saved to `%APPDATA%\Flipit\config.toml`.

Command line: `flipit.exe --to <png|jpg|webp|webp-lossless|bmp|gif|ico|tiff> FILES…`,
`flipit.exe --more FILES…`.

Animated GIF/WebP: only the first frame is converted.

## Build

Needs Rust (stable). On Windows:

```
cargo build --release
```

Output: `target\release\flipit.exe`. Installer (needs [NSIS](https://nsis.sourceforge.io)):
`makensis /DVERSION=0.1.0 installer\flipit.nsi`.

On Linux you can run the converter tests with `cargo test`, and check the Windows build with
`rustup target add x86_64-pc-windows-gnu`, a MinGW compiler (`gcc-mingw-w64-x86-64`) and
`cargo check --target x86_64-pc-windows-gnu`.

GitHub Actions builds, tests and packages every push. Pushing a `v*` tag publishes a release.

## License

Free to use, including at work. Flipit is source-available, not open source: you can read the
code and send pull requests, but you may not copy the code into other projects or publish
modified versions. See [LICENSE](LICENSE) and [CONTRIBUTING.md](CONTRIBUTING.md).
