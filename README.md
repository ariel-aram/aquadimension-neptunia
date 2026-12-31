<h1 align="center">Aquadimension Neptunia</h1>

<p align="center">
  <img src="assets/logo.png" alt="Aquadimension Neptunia logo" />
</p>

<p align="center">
  <a href="https://github.com/ariel-aram/aquadimension-neptunia/releases"><img src="https://img.shields.io/github/v/release/ariel-aram/aquadimension-neptunia?label=Release" alt="Release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/Software%20license-GPL--3.0-blue" alt="Software license: GPL-3.0" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4" alt="Windows 10 and 11" />
  <img src="https://img.shields.io/badge/Tested%20edition-GOG-86328A" alt="Tested edition: GOG" />
</p>

An underwater total conversion for the PC version of *Hyperdimension Neptunia Re;Birth1*. A global flood changes the story, told across eight chapters, and with it exploration, combat, environments, audio and character presentation.

This is an unofficial fan mod. You need your own copy of the game and its three swimsuit DLC packs.

## Contents

- [Download](#download)
- [Requirements](#requirements)
- [Installation](#installation)
- [Launcher](#launcher)
- [What the mod changes](#what-the-mod-changes)
- [Controls and settings](#controls-and-settings)
- [Compatibility](#compatibility)
- [Troubleshooting](#troubleshooting)
- [Uninstallation](#uninstallation)
- [How it works](#how-it-works)
- [AI use](#ai-use)
- [Credits and license](#credits-and-license)

## Download

From the [latest release](https://github.com/ariel-aram/aquadimension-neptunia/releases/latest):

| File | What it is |
|---|---|
| `AquadimensionNeptuniaLauncher.exe` | Installs, updates and removes the mod, and starts the game |
| `Aquadimension.Neptunia.7z` (about 780 MB) | The mod itself, for installing by hand |

The launcher downloads the mod for you, so most players only need the `.exe`. Changes in each version are listed in the [release notes](https://github.com/ariel-aram/aquadimension-neptunia/releases).

## Requirements

- *Hyperdimension Neptunia Re;Birth1* for PC, on Windows 10 or 11. Built and tested with the GOG version.
- The swimsuit DLC packs `NRB1DLC000000010`, `011` and `012`.
- Enough disk space for the 780 MB archive and the installed mod, which takes several gigabytes.

The Visual C++ runtimes the mod needs are included. Python is not needed.

## Installation

Run the unmodified game once first, with the three swimsuit packs installed. If you use other mods, back them up: the mod adds `dinput8.dll`, `opengl32.dll` and a `neptools` folder.

**With the launcher:** open `AquadimensionNeptuniaLauncher.exe` and choose **Install**. Later versions appear as **Update**.

**By hand:**

1. Close the game.
2. Back up your saves: `Documents\My Games\Idea Factory International, Inc\Hyperdimension Neptunia Re;Birth1`
3. Extract the `.7z` archive with 7-Zip.
4. Copy the contents of the extracted `Aquadimension Neptunia` folder into the game folder, next to `NeptuniaReBirth1.exe`.
5. Start the game as usual.

To update, copy the new files over the old ones. Saves and settings are kept.

The first start takes longer: the mod rebuilds some files from your own game and DLC packs. The archive contains no unchanged game files.

## Launcher

A single 64-bit program that needs nothing else installed. It:

- finds your GOG or Steam copy, or lets you choose the folder;
- installs, updates, installs older versions and removes the mod, checking every download;
- continues a stopped download;
- backs up your saves before every change it makes to them, and can repair a damaged save slot;
- keeps separate save sets for the original game, the mod and testing, with export and import;
- checks your PC, and compares every installed file with the release and repairs only the wrong ones;
- has the Nepedia, an encyclopedia of the mod's world that opens in Chapter 5;
- has a recording mode: borderless 1080p at 60 or 144 FPS;
- changes the mod's settings and plays its music;
- collects the logs into one zip on your desktop, with your Windows user name removed;
- shows a Discord status, which you can turn off;
- updates itself when a release carries a newer launcher.

If an older launcher does not offer the update, install or update the mod and press **Play** once: the mod carries the current launcher and replaces the old one, which opens as the new one when you close the game. You can also copy it yourself from `Underwater\Launcher` in the game folder.

It is not code-signed, so Windows may warn before running it. The source is in [`app/`](app/), with [build instructions](app/README.md).

## What the mod changes

**Story.** Eight chapters after the flood, from the first breach through Lastation, Leanbox, Lowee and Planeptune to the recovery. Chapter 5 is told in cutscenes. There is one ending.

**Air.** Every party member has an air gauge. Swimming drains it faster than standing, and higher levels hold more. Bubble vents refill the party. Low air causes panic and slower swimming, then drowning.

**Water.** Dungeons and scenes are wet, dry, toxic or cold, and some change as the story goes on. Toxic water drains air faster. Cold water weakens and freezes monsters.

**Battles.** Monsters have their own air and lose health when it runs out.

**Presentation.** Swim animations, swimsuits, new textures and backgrounds, underwater effects and sounds, and new voice lines in English and Japanese. Lines without a Japanese version play in English.

**PC port.** Resolution follows your screen up to 4K, frame rate runs from 60 to 144 FPS, and controller support is improved. A free camera and controller vibration are optional and off by default. The sound follows your output device.

## Controls and settings

| Control | Action |
|---|---|
| Page Up / RT | Float up (open field only) |
| Page Down / LT | Float down (open field only) |
| F5 / both sticks pressed | Free camera on or off (open field only, turn it on in Settings first) |
| Home | Open the ReShade overlay |
| Scroll Lock | Turn the underwater effects on or off |

In the free camera the left stick or walking keys move, the right stick or a mouse drag looks around, Page Up / RT and Page Down / LT go up and down, D-pad up and down or the mouse wheel zoom, and Shift or X moves faster.

The launcher's Settings page covers most options. By hand:

| File | Controls |
|---|---|
| `Underwater\Fixes.ini` | Frame rate, resolution, controller, sound, textures, memory |
| `Underwater\UnderwaterBridge.ini` | Voice language, water and air behaviour |
| `Underwater.ini` | Look of the underwater effects |

The files are created at the first start. Delete one to restore its defaults. If something acts strangely at a high frame rate, set `FrameRate=60`.

## Compatibility

| Edition or platform | Status |
|---|---|
| GOG, Windows 10/11 | Tested, fully supported |
| Steam, Windows | Not fully supported, untested |
| Linux, Steam Deck (Wine or Proton) | Untested |
| macOS (CrossOver or Whisky) | Untested |

### Graphics chips

| Graphics | Status |
|---|---|
| NVIDIA | Tested |
| Intel integrated | Tested on one chip (Intel UHD) |
| AMD, Intel Arc | Untested |

On a laptop with two chips, Windows decides which one runs the game. The launcher's **Graphics chip** setting can ask for the faster one. The speed optimisations are on for NVIDIA only. AMD and Intel Arc players can try **Speed optimisations: Any card** and go back if the game is slower or the picture is wrong. Reports are welcome.

### Steam version

The Steam game program appears to be a different build. The mod checks this at start and shows a warning. To prevent crashes it then turns off the underwater look, air and drowning, party and Share changes and the game fixes. Story and voices still load, but swimsuits and other changes may be missing or look wrong.

To help add Steam support, send `Underwater\Logs\underwater.log` with your report.

### Wine and Proton

Nobody has confirmed that this works. Wine ignores the mod's DLLs unless you set:

```
WINEDLLOVERRIDES="dinput8=n,b;opengl32=n,b;x3daudio1_7=n,b"
```

In Steam, add it to the launch options, followed by ` %command%`. The uninstaller needs Windows.

## Troubleshooting

| Problem | What to do |
|---|---|
| The game does not start | Copy all the release files into the game folder again |
| The game looks unmodified | Copy the *contents* of the extracted folder, not the folder itself |
| "Required downloadable content missing" | Install swimsuit packs 010, 011 and 012 |
| A missing `MSVCR120.dll` or `VCRUNTIME140.dll` | Copy all the release files again |
| See-through hair on old AMD or Intel graphics | Known in the original game; update the graphics driver |

When reporting a problem, include your store, your DLC list, `Underwater\Logs\underwater.log` and `ReShade.log`. Remove personal information first.

DLC packs `016` to `023` are not adapted to the mod and are held off. Other packs can be switched in the title screen's DLC menu.

## Uninstallation

In the launcher, choose **Remove**. By hand, close the game and run `Uninstall Aquadimension Neptunia.bat` in the game folder. It removes only what the mod installed. Saves and other mods' files are left alone.

## How it works

The game's archive files are never changed. Replacement files sit in `neptools\`, and the mod's scenes, sounds and shaders in `Underwater\`.

ReShade is installed as `opengl32.dll` and passes calls through `opengl32_nepwrap.dll` to the system's OpenGL. An add-on, `UnderwaterBridge.addon32`, reads the game's state and tells the shader (`Underwater.fx`) when and how to draw water. Keep these DLLs together in the game folder.

On the GOG version the mod raises the game's memory limit from 2 GB to 4 GB from the second start. It changes one flag in `NeptuniaReBirth1.exe` and keeps the original as a copy. `LargeMemory=0` in `Fixes.ini` turns this off.

## AI use

- **Images:** some backgrounds and icons were made with fal.ai models. Gemini was used on user-made art.
- **Voices:** Fish Audio marketplace and private voices, and a local `s1-mini` model for selected characters. These are not the original voice actors.
- **Music and menu sounds:** some story music and the menu sounds were reworked with Stable Audio models.
- **Code:** written with Claude (Anthropic), directed by the mod author.

## Credits and license

*Hyperdimension Neptunia Re;Birth1* is by Idea Factory, Compile Heart and Felistella. The game, its characters and its assets belong to their rights holders.

The mod uses [ReShade](https://reshade.me) by Patrick Mours (BSD-3) and [Neptastic](https://github.com/tlaik/neptastic) by tlaik (MIT). Some backgrounds were enlarged with Real-ESRGAN (BSD-3). Full credits are in `CREDITS_Aquadimension_Neptunia.txt` in the archive.

The mod's original software is licensed under the [GNU GPL v3.0](LICENSE). Its story, dialogue, artwork and audio are not covered by that license unless stated otherwise. Third-party components keep their own licenses.

Copyright © 2026 Ariel Aram.
