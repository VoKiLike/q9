<div align="center">

<img src="docs/screens/q9-icon.png" alt="Q9" width="104">

# Q9 v1.2.0 · QBiX Team

**Local Russian typing assistant for Windows**

Autocorrect, word completion and punctuation for everyday typing.

![Windows 10 and 11 x64](https://img.shields.io/badge/Windows-10%20%2F%2011-171717?style=flat-square&logo=windows)
![Rust](https://img.shields.io/badge/Core-Rust-171717?style=flat-square&logo=rust)
![GPUI](https://img.shields.io/badge/Desktop-GPUI-171717?style=flat-square)
![Offline](https://img.shields.io/badge/Inference-Offline-171717?style=flat-square)
![GPLv3 for QBiX code](https://img.shields.io/badge/QBiX%20code-GPLv3-171717?style=flat-square)
![Version](https://img.shields.io/badge/Version-1.2.0-171717?style=flat-square)

**English** · [Русский](README.ru.md) · [Downloads](https://github.com/VoKiLike/q9/releases) · [QBiX Team](https://qbixteam.ru/)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screens/dark.png">
  <img src="docs/screens/light.png" alt="Q9 main window" width="880">
</picture>

</div>

## Wrong keyboard layout

**[Watch the 25-second trailer](https://github.com/VoKiLike/q9/releases/download/v1.2.0/Q9-v1.2.0-Trailer.mp4)**

Try typing `Lf xnj` followed by Space with Auto enabled. Q9 can restore **Да что** together and switch to Russian. If the entire question arrives at once, `Lf xnj ns&` becomes **Да что ты?**. The detector considers up to five words within the last 26 characters. Short words need context. The 1.17 MiB model runs locally.

On the existing 50,000-word Russian benchmark, automatic recovery rose from 82.86% to 92.50%. This measures isolated words of 3–24 letters. [Full evaluation](docs/QA.md).

Type `Ghbdtn` and press Space. Q9 corrects it to `Привет` and asks the focused window to switch to Russian. The reverse works too, turning `руддщ` into `hello`. Use standard US English and Russian Windows layouts.

Open **Раскладка** to select Auto, Suggestions or Off. Layout correction has its own setting. Auto applies strong matches at word boundaries. Tab accepts a suggestion. Double-tap Shift to convert the last word manually. Press Backspace immediately after a change to undo it. Language switching, double Shift and the chime have individual toggles.

![Layout settings](docs/screens/layout.png)

Detection runs offline on the CPU. Q9.exe stays in the tray and loads the GPUI window on demand. [Measurements and limitations](docs/QA.md).

**Upgrading from v1.1.0**. Exit Q9 from the tray, run the [Windows x64 installer](https://github.com/VoKiLike/q9/releases/download/v1.2.0/Q9-1.2.0-setup-x64.exe) and keep the existing installation folder. Your settings, exclusions and personal dictionary stay in place.

**Future updates**. Check GitHub manually in Settings or enable downloads at startup and once a day. Installed copies can apply verified updates on full exit. Both automatic options default to off. Q9 checks versions, asset sizes and SHA-256 digests from GitHub. Typed text and personal words stay on your PC. Portable users can extract the new [ZIP](https://github.com/VoKiLike/q9/releases/download/v1.2.0/Q9-1.2.0-portable-x64.zip) separately or switch to the installer.

## See Q9 in action

<p align="center"><img src="docs/screens/typing-demo.gif" width="635" alt="Real Q9 sample field showing Russian typo correction and a Tab completion"></p>

The animation captures the built-in sample field using the actual Q9 engine. Type `Превет` and press Space to get `Привет`, or type `прив` and accept the suggested completion with Tab.

## Features

| Feature | What Q9 does |
|---|---|
| Autocorrect | Offers or applies Russian spelling corrections at word boundaries. |
| Completion | Suggests the remainder of a word near the caret. Accept with Tab. |
| Punctuation | Fixes misplaced spaces around commas and recognizes selected cases with the separate conjunctions а and но. |
| Undo and control | Backspace can undo a recent change. Esc dismisses a suggestion. |
| Personal dictionary | Preserve names, technical terms and your own spellings. Exclude apps by process name. |
| Local processing | The compact models and dictionary run on the CPU. No account, GPU or internet connection is required for typing. |
| Windows integration | System tray, pause/resume, optional startup, light and dark themes. |
| Sensitive input | Recognized password fields are skipped. Optional Enter confirmation detects some patterns that resemble credentials or card numbers. |

## Three styles, two themes

| Dark · Geometric (Unbounded) | Light · Geometric |
|:---:|:---:|
| <img src="docs/screens/dark-settings.png" alt="Dark settings" width="420"> | <img src="docs/screens/light-settings.png" alt="Light settings" width="420"> |
| **Slavonic (Ruslan Display)** | **Minecraft (Press Start 2P)** |
| <img src="docs/screens/slavic.png" alt="Slavonic style" width="420"> | <img src="docs/screens/pixel.png" alt="Minecraft style" width="420"> |


Windows 11 supports the system Acrylic effect when available. Other environments use a solid backdrop.

## Download and start

1. Download the Windows x64 installer or portable ZIP from [Releases](https://github.com/VoKiLike/q9/releases).
2. Install or extract the entire portable folder. Launch `Q9.exe`. Windows 10/11 x64. Settings use Direct3D 11.
3. Try the sample input and choose your correction mode in Settings.
4. Close the window to keep Q9 in the tray. Left-click the tray icon to reopen it, right-click for the menu.

| Shortcut | Action |
|---|---|
| Space / punctuation | Evaluate a completed word |
| Tab | Accept the visible suggestion |
| Esc | Dismiss a suggestion |
| Backspace | Undo the previous Q9 change within 1.5 seconds, before the next keystroke |
| Ctrl + Alt + Space | Pause or resume |
| Ctrl + Alt + Q | Exit |

For a confirmation-only experience, turn automatic replacement off, leave typo suggestions on and select **Подсказки** under **Раскладка**. The default **Balance** mode prioritizes both coverage and precision. **Cautious** reduces unwanted replacements. The 1.2.0 installer is unsigned.

## Strikh-1 (Штрих-1)

QBiX Team trained a compact Russian typo ranker (625 parameters) and a 273-parameter decision filter. A separate INT8 character language model provides contextual candidate scoring and word completion. The packed dictionary contains about 3.4 million Russian word forms.

| Mode | Correct replacements | Incorrect replacements | Recall | Precision |
|---|---:|---:|---:|---:|
| More corrections | 2,687 | 244 | 46.12% | 91.68% |
| **Balance** | **2,628** | **208** | **45.11%** | **92.67%** |
| Cautious | 2,126 | 107 | 36.49% | 95.21% |

Measured on the project's regression benchmark of 119,620 aligned positions and 5,826 spelling errors. Incorrect replacements include both incorrect targets and interventions on already correct input. These figures describe this benchmark and exclude punctuation. See [evaluation and limitations](docs/QA.md).

## Architecture and privacy

```mermaid
flowchart LR
    P["GPUI · Q9Panel.exe"] -->|settings.json| B
    A["Windows input and UI Automation"] --> B["Rust / Win32 · Q9.exe"]
    B --> C["Rust correction engine"]
    C --> D["Dictionary + Strikh-1 + INT8 character model"]
    D --> C
    C --> B
    B --> E["Suggestion or verified replacement"]
```

Q9 processes a bounded text fragment in memory. It does not record typed phrases or operate a cloud service. Settings and manually entered exclusions are stored under `%LOCALAPPDATA%\QBiX\Q9`. Password detection depends on the information supplied by each editor. The sensitive-input warning is heuristic and cannot guarantee protection.

Corrections work at the end of accessible editable text. Some applications cannot provide caret geometry or text reliably, so features may be unavailable in those fields. Actual underlining is an overlay and does not change document formatting. See the [architecture](docs/ARCHITECTURE.md) and [remaining compatibility tests](docs/NEXT.md).

## Build from source

Use Rust 1.100, Cargo, a Windows x64 linker and the Windows SDK with `fxc.exe`. See [the verified GNU toolchain](docs/DATA.md).

```powershell
cargo test --release --workspace --locked
.\build.ps1
```

Launch `release\Q9\Q9.exe`. To create release packages with Inno Setup 6:

```powershell
.\build.ps1 -Package -Iscc 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
```

The seven runtime data files in `data/` are included because the engine and tests depend on them. Training checkpoints, corpora, training logs, local experiments, build outputs and installers are kept outside Git. See [data provenance and build details](docs/DATA.md).

| Directory | Purpose |
|---|---|
| `core/` | Rust engine and CLI |
| `agent/` | Native Windows DLL |
| `desktop/` | Rust, GPUI settings and native Windows integration |
| `data/` | Packed runtime dictionary, inference weights and tables |
| `tools/` | Offline training, preparation and evaluation scripts |
| `tests/` | API, UI and installer checks |
| `packaging/` | Inno Setup and source packaging |
| `docs/` | Architecture, data provenance, QA and screenshots |

## Local API

The optional development server can be started from the application folder:

```powershell
.\rusklm.exe info
.\rusklm.exe fix "он " "превет"
.\rusklm.exe serve --port 8765
```

The server listens on localhost. Use `GET /health` or `POST /v1/complete`, `/v1/fix`, `/v1/guard` with JSON. It is separate from the desktop typing assistant.

## Contributing

Issues with reproducible examples are welcome. Include the Q9 version, Windows version, application, correction mode, expected text and actual result. Use synthetic text when reporting privacy-sensitive issues.

## Credits and licensing

Q9 is developed by **QBiX Team**. The project draws on the makes-sense keyboard research in Halo and adapts it to Russian typing on Windows. The Russian model weights were trained locally.

Original QBiX Team contributions are licensed under **GPL-3.0-only** with a limited [combination permission](licenses/Q9-component-terms.txt) for the identified Halo-derived components and runtime assets. Halo, data and fonts retain their applicable licenses. The complete v1.2.0 distribution includes distinct licensing terms, including the Halo Supplemental Terms. See [LICENSE](LICENSE), [NOTICE.md](NOTICE.md) and [third-party licenses](licenses/) for details and attribution.

<div align="center">

**Q9 · QBiX Team**
[Website](https://qbixteam.ru/) · [Русская версия](README.ru.md)

</div>
