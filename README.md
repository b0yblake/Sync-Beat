<div align="center">

<img src="docs/images/hero.jpg" alt="SyncBeat. One PC, two headphones, same music. The app window shows Anna's and Ben's headphones, both playing." />

# SyncBeat

**Listen together. SyncBeat plays the sound of one Windows PC on two or more Bluetooth headphones or speakers at the same time.**

English · [Tiếng Việt](README.vi.md)

[![Latest release](https://img.shields.io/github/v/release/b0yblake/Sync-Beat?label=release&color=00786b)](https://github.com/b0yblake/Sync-Beat/releases/latest)
![Platform: Windows 11 x64](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4)
![Built with Rust](https://img.shields.io/badge/built%20with-Rust-B7410E)
[![License: MIT](https://img.shields.io/badge/license-MIT-6F42C1)](LICENSE)

### [⬇ Download for Windows 11](https://github.com/b0yblake/Sync-Beat/releases/latest)

[Get started](#first-song) · [Screenshots](#screenshots) · [Cinema mode](#cinema) · [How it works](#how) · [Questions](#questions) · [Troubleshooting](#trouble) · [Build from source](#dev)

</div>

---

One laptop, one film, two people with Bluetooth headphones. Windows normally plays to only one of them.

SyncBeat plays to both. Select your devices, press one button, and play something in the app you always use.

- **Your own headphones are enough.** Ordinary Bluetooth works. Wired headphones, USB devices and the speakers of the PC can join in.
- **Nothing to set up in your apps.** SyncBeat picks up what Windows is playing, whether it comes from a browser, a music app or a video player.
- **One button.** If exactly two Bluetooth devices are connected, both are already selected.
- **A volume for everyone.** Turning one device up or down does not affect the others.
- **It comes back by itself.** If a device drops out, the others keep playing, and it joins again when it reconnects.
- **Small and private.** A 3.3 MB download without a driver, an account or administrator rights. SyncBeat never goes online and records nothing.

<a id="first-song"></a>

## Get started

You need a PC with Windows 11 (Intel or AMD, 64-bit).

1. **Install.** Download `SyncBeat-Setup-0.8.1-x64.exe` from the [latest release](https://github.com/b0yblake/Sync-Beat/releases/latest) and open it.
2. **Connect.** Connect your headphones or speakers in the Bluetooth settings of Windows.
3. **Share.** Open SyncBeat, select at least two devices and press **Share**. Then play something.

While it plays, you can minimize the window, or click a device to add or remove it. To finish, press **Stop sharing** or close the window. The music keeps playing on one device.

SyncBeat speaks English and Vietnamese. To switch, click the name of the other language in the upper right corner.

> [!WARNING]
> **Turn the volume down before you put your headphones on.** SyncBeat does not limit it.

> [!NOTE]
> The installer is not signed yet, so Windows may show a SmartScreen warning. If you downloaded it from this page, choose **More info**, then **Run anyway**.

<a id="screenshots"></a>

## Screenshots

| Share | Volume and sync | Cinema mode |
|:---:|:---:|:---:|
| <img src="docs/images/share.png" width="270" alt="Two headphones are selected and playing. A large button at the bottom stops sharing." /> | <img src="docs/images/mixer.png" width="270" alt="The same window with the sliders open: volume and delay for each of the two headphones." /> | <img src="docs/images/cinema.png" width="270" alt="A dark room seen from behind the sofa, with a soundbar below the screen and one speaker on each side." /> |
| Select, press, listen. | Hidden until you need it. | Speakers around the screen. |

<sub>Taken with simulated devices.</sub>

<a id="cinema"></a>

## Cinema mode

Do you have two or three Bluetooth speakers? The **Cinema** page places them around your screen.

Voices stay in the center speaker. Each side speaker plays only what belongs to its side, so it stays quiet while people just talk. Click a speaker in the picture to change it, or drag it to another place, then press **Start cinema** and play your film.

The effect is made from an ordinary stereo soundtrack. It is not real 5.1 surround sound. This mode is experimental and has not been confirmed with real speakers yet, so [reports are very welcome](https://github.com/b0yblake/Sync-Beat/issues).

<a id="how"></a>

## How it works

```mermaid
flowchart TB
    app(["Any app"]) --> win["Windows main output"]
    win --> a(["Headphones A"])
    win -. "listens" .-> sync["SyncBeat"]
    sync -- "copy" --> b(["Headphones B"])
    sync -- "copy" --> c(["Speaker C"])
```

Windows keeps playing to one device by itself. SyncBeat listens to that output and plays a copy on every other device you have selected. If SyncBeat ever fails, the first device still has sound.

Every device runs on its own clock, so two of them slowly drift apart. SyncBeat keeps all copies on one timeline and corrects their speed all the time, by amounts too small to hear. In a simulated hour of music with drifting clocks, the copies stayed within 0.05 ms of that timeline after the first minute, without a single gap.

<a id="questions"></a>

## Questions

**How many devices can I use at once?**<br>
SyncBeat sets no limit, but the Bluetooth adapter of your PC does. Two headphones at once are confirmed. More may work, depending on your PC.

**Doesn't Windows 11 already have Shared audio?**<br>
It does, for two LE Audio accessories on a PC whose hardware and driver support LE Audio broadcast ([Microsoft's requirements](https://techcommunity.microsoft.com/blog/windowsosplatform/share-the-moment-listen-together-with-shared-audio/4522401)). SyncBeat uses the ordinary sound outputs of Windows, so classic Bluetooth, wired and USB devices work too.

**Do all devices play at exactly the same moment?**<br>
Copies play a little later than the first device, and Bluetooth devices add a delay of their own that SyncBeat cannot measure. With headphones this hardly matters, because everybody hears only their own. If speakers in one room sound like an echo, open **Volume and sync** and raise the delay of the one that plays too early.

**Does it work with every app?**<br>
It shares what Windows plays. Some apps do not let other programs hear their sound, mostly with copy-protected films. SyncBeat tells you when that happens.

**Is my sound recorded or sent anywhere?**<br>
No. It only passes through the memory of your PC. Settings and a small log stay in `%LOCALAPPDATA%\SyncBeat` and are removed when you uninstall the app.

**What does SyncBeat change in Windows?**<br>
If needed, it moves the main output of Windows to a device you have selected, and leaves it there. A device you share for the first time is turned down to 50% if it was louder, unless Windows was already playing to it. After 30 minutes without sound, SyncBeat stops by itself.

<a id="trouble"></a>

## Troubleshooting

The line above the large button always says what is going on.

| You see | What to do |
|---|---|
| “*Device* disconnected. Sound will return after reconnecting.” | Switch the device on, or reconnect it in Windows. SyncBeat continues by itself. |
| “Can't open *device* yet. Trying again…” | Switch the device off and on again. Close any app that may have exclusive control of it. |
| “Sound on *device* is muted.” | Press **Unmute**. |
| “The app that is playing does not allow sharing. Try another app.” | Try another app or browser. |
| Your headphones are not in the list | Check in the Bluetooth settings of Windows that they are connected. |
| The sound turns thin and quiet | An app is using the microphone of the headphones. Close that app, or choose another microphone in it. |
| The sound stutters | Move the devices closer to the PC, or disconnect other Bluetooth devices. |

Still stuck? [Open an issue](https://github.com/b0yblake/Sync-Beat/issues) and attach `log.txt` from the folder `%LOCALAPPDATA%\SyncBeat`. It contains no device names, no song titles and no sound.

<a id="dev"></a>

## Build from source

SyncBeat is written in Rust. The window uses GPUI, the sound uses WASAPI. You need stable Rust for MSVC (1.100.1 or newer), Visual Studio 2022 with *Desktop development with C++*, and the Windows SDK.

```powershell
git clone https://github.com/b0yblake/Sync-Beat.git
cd Sync-Beat
cargo test --locked
cargo run --locked --release
```

The tests play whole sessions on a pretend PC, where headphones come and go and Windows changes its mind.

<details>
<summary><b>Make the installer</b></summary>

<br>

This also needs NSIS 3 (`winget install NSIS.NSIS`).

```powershell
$hide = "--remap-path-prefix=$env:USERPROFILE\.cargo\registry\src=crates"
cargo build --locked --profile compact --config "target.x86_64-pc-windows-msvc.rustflags=['$hide']"
Copy-Item target/compact/syncbeat.exe SyncBeat.exe
& "${env:ProgramFiles(x86)}\NSIS\makensis.exe" installer.nsi
```

`$hide` keeps the name of your Windows account out of the program. If you have set `CARGO_TARGET_DIR`, the path in the third line is different.

</details>

<details>
<summary><b>Where to find what in the code</b></summary>

<br>

| Files | What they do |
|---|---|
| `src/share.rs` | Finds out which outputs belong to one device and decides which device plays first. |
| `src/desk.rs` | The whole app without Windows and without a window. This is what most tests run. |
| `src/engine.rs`, `src/mix.rs` | The common timeline, sample rates, drift, and fading in and out. |
| `src/cinema.rs` | Splits a stereo film for cinema mode. |
| `src/sound.rs`, `src/system.rs` | WASAPI and all other calls to Windows. |
| `src/ui.rs`, `src/hall.rs`, `src/room.rs`, `src/window.rs`, `src/words.rs` | The window and everything it says, in both languages. |
| `tests/pretend` | The pretend PC. |

</details>

The installer also brings a short [user guide](User-guide.txt). More documents, in Vietnamese: [technical notes](docs/ky-thuat.md), [test sheet and results](Kiem-thu.txt), [why 0.7.0 was rewritten](Bao-cao-0.7.md).

## Feedback

Bug reports and ideas are welcome in [Issues](https://github.com/b0yblake/Sync-Beat/issues). It helps a lot to know which headphones or speakers you use, and whether they worked.

## License

SyncBeat is open source under the [MIT License](LICENSE). You are free to use, change and share it, as long as you keep the copyright notice and the license text. The components it uses have their own licenses, listed in [THIRD-PARTY.txt](THIRD-PARTY.txt).
