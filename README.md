<div align="center">

<img src="docs/screens/q9-icon.png" alt="Q9" width="104">

# Q9 · QBiX Team

**Local Russian typing assistant for Windows**

Autocorrect, word completion and punctuation for everyday typing.

![Windows 10 and 11 x64](https://img.shields.io/badge/Windows-10%20%2F%2011-171717?style=flat-square&logo=windows)
![Rust](https://img.shields.io/badge/Core-Rust-171717?style=flat-square&logo=rust)
![WPF](https://img.shields.io/badge/Desktop-WPF-171717?style=flat-square)
![Offline](https://img.shields.io/badge/Inference-Offline-171717?style=flat-square)
![GPLv3 for QBiX code](https://img.shields.io/badge/QBiX%20code-GPLv3-171717?style=flat-square)
![Version](https://img.shields.io/badge/Version-0.13.1-171717?style=flat-square)

**English** · [Русский](README.ru.md) · [Downloads](https://github.com/VoKiLike/q9/releases) · [QBiX Team](https://qbixteam.ru/)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screens/dark.png">
  <img src="docs/screens/light.png" alt="Q9 main window" width="880">
</picture>

</div>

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

<p align="center"><img src="docs/screens/dark-glass.png" alt="Compact tray menu and suggestion bubble" width="470"></p>

Windows 11 supports the system Acrylic effect when available. Other environments use a solid backdrop.

## Download and start

1. Download the Windows x64 installer or portable ZIP from [Releases](https://github.com/VoKiLike/q9/releases).
2. Install or extract the entire portable folder. Launch `Q9.exe`. Requires Windows 10/11 x64 and .NET Framework 4.8.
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

For a confirmation-only experience, turn automatic replacement off and leave typo suggestions on. The default **Balance** mode prioritizes both coverage and precision. **Cautious** reduces unwanted replacements. Release 0.13.1 is an unsigned preview build.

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
    A["Windows input and UI Automation"] --> B["WPF desktop agent"]
    B --> C["Rust correction engine"]
    C --> D["Dictionary + Strikh-1 + INT8 character model"]
    D --> C
    C --> B
    B --> E["Suggestion or verified replacement"]
```

Q9 processes a bounded text fragment in memory. It does not record typed phrases or operate a cloud service. Settings and manually entered exclusions are stored under `%LOCALAPPDATA%\QBiX\Q9`. Password detection depends on the information supplied by each editor. The sensitive-input warning is heuristic and cannot guarantee protection.

Corrections work at the end of accessible editable text. Some applications cannot provide caret geometry or text reliably, so features may be unavailable in those fields. Actual underlining is an overlay and does not change document formatting. See the [architecture](docs/ARCHITECTURE.md) and [remaining compatibility tests](docs/NEXT.md).

## Build from source

Use Windows x64, Rust stable with Cargo, and .NET Framework 4.8 (the system C# compiler). In PowerShell, run:

```powershell
cargo test --workspace --locked
.\build.ps1
```

Launch `release\Q9\Q9.exe`. To create release packages with Inno Setup 6:

```powershell
.\build.ps1 -Package -Iscc 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
```

The six small runtime data files in `data/` are included because the engine and tests depend on them. Training checkpoints, corpora, training logs, local experiments, build outputs and installers are kept outside Git. See [data provenance and build details](docs/DATA.md).

| Directory | Purpose |
|---|---|
| `core/` | Rust engine and CLI |
| `agent/` | Native Windows DLL |
| `desktop/` | WPF interface and Windows input integration |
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

Original QBiX Team contributions are licensed under **GPL-3.0-only** with a limited [combination permission](licenses/Q9-component-terms.txt) for the identified Halo-derived components and runtime assets. Halo, data and fonts retain their applicable licenses. See [LICENSE](LICENSE), [NOTICE.md](NOTICE.md) and [third-party licenses](licenses/) for details and attribution.

<div align="center">

**Q9 · QBiX Team**
[Website](https://qbixteam.ru/) · [Русская версия](README.ru.md)

</div>
