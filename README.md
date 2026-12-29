<p><img src="docs/icon.png" width="96" height="96" alt=""></p>

# SYNQ

**English** | [Українська](README.uk.md)

AirPods connect to Windows as you open the case. Open the case next to the computer, and the sound is already in your ears. No Bluetooth settings, no wandering through menus.

### [Download SYNQ-Setup.exe](https://logo-ua.github.io/synq/download/SYNQ-Setup.exe)

Version 2.1.1, 0.5 MB. Windows 10 and 11, 64-bit.<br>
Website: **[logo-ua.github.io/synq](https://logo-ua.github.io/synq/)**

[![SYNQ: AirPods connect to Windows as you open the case](docs/shots/plate-en.webp)](https://logo-ua.github.io/synq/)

## Installing

1. **Open SYNQ-Setup.exe.** Windows may say that it does not know the publisher, because the installer has no paid signature. Press “More info”, then “Run anyway”.
2. **Press Install.** Choose a language and press the one big button. Administrator rights are not needed.
3. **Open the case.** If your AirPods are not in Windows yet, add them once in the Bluetooth settings. After that, just open the case.

If the browser refuses to keep an `.exe` file, take [the same installer in a ZIP archive](https://logo-ua.github.io/synq/download/SYNQ-Setup.zip).

## What it can do

- **Hears the case itself.** AirPods tell everything nearby that the lid is open. SYNQ listens for this signal and answers only to a case next to the computer.
- **Moves the sound.** The sound goes to the AirPods at once, whatever was playing it before.
- **One click, or Win + Alt + A.** Connects and disconnects by hand, also when the AirPods are already in your ears.
- **Stays out of the way.** No plate over a full-screen game or a presentation.
- **Half a megabyte.** Only an icon next to the clock: no browser inside and no window to close.
- **Which AirPods.** AirPods and AirPods Pro, whose case has a lid. AirPods Max connect with a click.
- **Open source.** The code is published under the MIT License.

## What goes online

SYNQ does not go online at all. It only listens to Bluetooth around the computer.

Made by [Gamer Centre](https://logo.ua). News: [t.me/Gamer_Centre](https://t.me/Gamer_Centre).

AirPods is a trademark of Apple Inc. SYNQ is not affiliated with Apple.

## Source code

It is all Rust, without a browser and without anybody else’s windows: an icon next to the clock, a plate at the top of the screen, and an “About” window drawn by the same C++ code as the window of the installers. That is why `synq.exe` is about 0.6 MB. In version 1 the program was called Khvylia.

### Building

It is built on Linux, straight for Windows. Checked on Ubuntu 24.04 with Rust 1.100 and NSIS 3.09. Rust is installed with [rustup](https://rustup.rs). On a Windows computer the same should work in Ubuntu 24.04 inside WSL, but this has not been tried yet.

```sh
sudo apt install g++-mingw-w64-x86-64-posix nsis
rustup target add x86_64-pc-windows-gnu

cargo build --release --target x86_64-pc-windows-gnu
setup/pack.sh                            # SYNQ-Setup.exe and SYNQ-Setup.zip
```

The finished program is `target/x86_64-pc-windows-gnu/release/synq.exe`.

### What is where

| File | What is in it |
|---|---|
| `src/brain.rs` | decides what to do. It knows nothing about Windows, so every situation can be played out in a check |
| `src/signal.rs`, `src/radio.rs` | what AirPods tell everything around them, and how to hear it over Bluetooth |
| `src/audio.rs`, `src/devices.rs` | connecting the sound, and the list of headphones in Windows |
| `src/tray.rs`, `src/stage.rs`, `src/paint.rs`, `src/screen.rs` | the icon next to the clock, the plate, and how they are drawn |
| `src/app.rs` | ties everything together |
| `src/about.rs`, `src/dash` | the “About” window and the drawing code shared by all Gamer Centre programs |
| `res` | icon, version, manifest, font |
| `examples/look.rs` | draws the plate and the icons into pictures, on any system: `cargo run --example look -- <folder>` |
| `pretend` | made-up sound and Bluetooth, to try the program without real AirPods; only for checks |
| `setup` | the installer, shared by all the programs: the script `setup.nsi`, the part of SYNQ in `apps/synq.nsh`, the window `gc.dll` (code in `gc.cpp`) |
| `native` | what draws the window of the installer: colours, shapes, font |
| `tools/licenses.py` | gathers the licences of third-party parts into `licenses.txt` |

### Changing things

- Words in five languages: `src/words.rs`.
- Colours of the plate: at the beginning of `src/paint.rs`. Icon: `res/icon.ico`.
- Version number: `Cargo.toml`, `res/synq.rc`, `setup/pack.sh`.
- Words, colours, marks and the installer are made for all the programs at once by the `dash` folder of a separate archive, `DASH-source.zip`, which is not part of this repository.

### Checks

```sh
cargo test
```

### Where it lives on a computer

- Program: `%LOCALAPPDATA%\Programs\SYNQ`
- Log: `%LOCALAPPDATA%\SYNQ\log.txt`
- Settings: `HKCU\Software\SYNQ`
- Language: `HKCU\Software\Gamer Centre\SYNQ`, value `Language` (`en`, `uk`, `ru`, `ro`, `he`); without it the program speaks English

### Third-party parts

Their licences are gathered in [`licenses.txt`](licenses.txt): Rust libraries for Windows, the fonts Exo 2 and Rubik.

### Licence

The code of SYNQ is under the [MIT License](LICENSE): you may use it, change it and pass it on, as long as that text stays with it. Third-party parts keep their own licences, listed above.
