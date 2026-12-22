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

Aquadimension Neptunia is an underwater total conversion for the PC version of *Hyperdimension Neptunia Re;Birth1*. It retells the game across eight chapters after a global flood and changes exploration, combat, environments, audio, character presentation, and story events to make the underwater setting part of the game rather than a visual filter alone.

> [!NOTE]
> This is an unofficial fan-made modification. A legally obtained copy of the original game and the required swimsuit DLCs are necessary. The original game is not included.

## Download

**[Download Aquadimension Neptunia v1.0.0 (.7z)](https://github.com/ariel-aram/aquadimension-neptunia/releases/download/v1.0.0/Aquadimension.Neptunia.7z)** · [All releases](https://github.com/ariel-aram/aquadimension-neptunia/releases)

The archive is over 450 MB and contains the ready-to-install package. Extract it using 7-Zip or another 7z-compatible program. No separate mod loader or launcher is required.

> [!IMPORTANT]
> Full support is currently limited to the GOG edition. Steam users should read the [compatibility information](#steam-version) before installing.

## Table of contents

- [Features](#features)
- [Requirements](#requirements)
- [Compatibility](#compatibility)
- [DLC](#dlc)
- [Installation](#installation)
- [Technical documentation](#technical-documentation)
- [Troubleshooting](#troubleshooting)
- [Uninstallation](#uninstallation)
- [AI-use disclosure](#ai-use-disclosure)
- [Credits and rights](#credits-and-rights)
- [License](#license)

## Features

### Story and world

The mod contains a new flood-centered story spanning Chapters 1–8: the opening broadcast and first breach; toxic Lastation; Leanbox and Halo Mountain; Lowee Snowfield and Blanc; the BUKOT supermax; flooded Planeptune and the Chapter 6 broadcast; the collapse and recovery; and the agreement at Compa's house. Chapter 5 is intentionally presented as a cutscene sequence. The project has one ending. Existing canon and implementation notes are in the game's shipped mod documentation where included; the public package is focused on the playable release.

### Exploration and oxygen

Each party member has an oxygen gauge. Oxygen drains faster while swimming than while standing or treading water; fin-kick jumps cost oxygen too. Menus and story events pause the drain. Higher character levels extend oxygen capacity. Bubble-vent pickups refill the party. Low oxygen triggers panic behavior, reduces swimming speed, and eventually causes drowning and HP loss. If the field party is lost, the game invokes its normal Game Over flow. The bridge tracks the active field party so reserve characters are not treated as if they were underwater with the leader.

Dungeons and story scenes can be wet, dry, toxic, or cold according to the bridge configuration and progression state. Toxic water intensifies oxygen drain. Cold-water areas affect enemy stats and use a distinct visual treatment; the party does not lose HP or oxygen merely because the water is cold. Certain titles and dungeons intentionally remain dry or switch state during a scene so story transitions and assets display correctly.

### Combat and presentation

Underwater battles adjust enemy stats and give enemies their own oxygen behavior. When enemy oxygen runs out, they lose HP over time. Cold-water encounters weaken and freeze monsters. Characters receive underwater swim, tread, and battle motion adjustments, oxygen-tier faces, and drowning states. The conversion also includes underwater costume presentation based on the required swimsuit DLC, revised dungeon textures and stage dressing, bubble vents, aquatic particle replacements, new event backgrounds and interface treatments, and underwater sound effects.

### Audio and localization

The package includes replacement and added voice content, sound effects, and English/Japanese scene material where available. English is used by default unless Japanese is selected or detected by the configured language mode; untranslated lines remain English. Game music remains under the game's own audio playback path. Voices and other added audio are integrated through the included game data and runtime components.

## Requirements

- PC version of *Hyperdimension Neptunia Re;Birth1* on Windows 10 or 11. The mod was built and tested on the **GOG** version; see [Steam version](#steam-version).
- The game's swimsuit DLC packs `NRB1DLC000000010`, `NRB1DLC000000011`, and `NRB1DLC000000012`. The mod uses those costume assets. See [DLC](#dlc).
- Enough disk space to extract the archive and install the mod. The archive is about +450 MB; the installed package is substantially larger.
- Close the game before installing or uninstalling.

The release has been prepared for Windows. Proton/Wine and macOS compatibility are experimental and unverified; see [Other platforms](#other-platforms).

## Compatibility

| Edition or platform | Status |
|---|---|
| GOG (Windows 10/11) | Built and tested; full support |
| Steam (Windows) | Partial support; runtime features may be disabled |
| Linux / Steam Deck (Wine or Proton) | Unverified |
| macOS | No native build; compatibility layers untested |

### Steam version

Full support is currently for the GOG version only. The Steam game program appears to be a different build. The mod checks this at start: if it does not match, the underwater look, oxygen, party and Share features switch off, and only the story, textures, models and voices load. The first `v1.0.0` archive could crash on the first screen after New Game on such copies; download the current archive if you had that problem. To help add Steam support, send `Underwater\Logs\underwater.log` with your report (it has a `BUILD` line).

### Other platforms

The release has only been prepared for Windows. The DLL proxy chain and OpenGL/ReShade integration may behave differently under Wine or Proton, so Linux/Steam Deck compatibility is not confirmed. The Windows uninstaller batch file does not run on those systems. There is no native macOS build; running the Windows game through a compatibility layer is also untested. Please include your OS, compatibility-layer version, and logs when reporting an issue.

## DLC

| Packs | Behaviour with the mod |
| ----- | ---------------------- |
| `010`, `011`, `012` (swimsuits) | Required. Always on. |
| `016` to `023` | Not adapted to the mod. Held off. |
| All other packs | Optional. Turn them on or off in the title screen's DLC menu. |

The archive contains no unchanged game or DLC files. On the first launch the mod rebuilds the ones it needs from your own game and DLC packs, so content for a pack you do not own is not created. That first launch takes a little longer.

## Installation

1. Install and run the unmodified game once. Install the three required swimsuit DLC packs.
2. Back up your save folder:
   `Documents\My Games\Idea Factory International, Inc\Hyperdimension Neptunia Re;Birth1`
3. Extract `Aquadimension Neptunia.7z`. Open the extracted `Aquadimension Neptunia` folder.
4. Copy **the contents** of that folder into the game's installation directory, alongside `NeptuniaReBirth1.exe`. For example:
   - GOG: `C:\Program Files\GOG Galaxy\Games\Hyperdimension Neptunia ReBirth1`
   - Steam: the game's `steamapps\common\Hyperdimension Neptunia Re;Birth1` folder
5. If Windows asks for permission to write under `Program Files`, allow the copy to finish.
6. Start the game normally. The mod's runtime components load with the game; no separate launcher is required.

If the game runs out of memory, the optional `Memory 4GB (optional).bat` lets it use up to 4 GB.

## Technical documentation

### Package architecture

The package includes a `neptools` loose-file tree for game data overrides and an `Underwater` tree for bridge logic, configuration, effects, scenes, audio, and staged assets. The included DLLs provide loose-file access, the OpenGL/ReShade proxy chain, the underwater bridge, and audio integration. The game’s original archive files are not replaced.

### ReShade and the underwater bridge

The game uses 32-bit OpenGL. ReShade is installed as `opengl32.dll` and forwards OpenGL calls through `opengl32_nepwrap.dll`, which then reaches the system OpenGL implementation. The bridge add-on (`UnderwaterBridge.addon32`) connects game state to the ReShade shader and supplies runtime systems. Keep the included proxy DLLs together and in the game root; moving or renaming one can break the chain.

The underwater shader is `Underwater/reshade-shaders/Shaders/Underwater.fx`. It applies depth-aware water color and fog, a distant water ceiling, caustics, rays, bubbles, plankton, distortion, and vignette to 3D world pixels. Sprites and flat elements receive a separate tint. The bridge supplies scene, dungeon, toxic-water, cold-water, story-event, and oxygen state to the shader. The packaged preset is `Underwater.ini`; ReShade settings and hotkeys are in `ReShade.ini`.

- **Home** opens the ReShade overlay.
- **Scroll Lock** toggles the underwater effects.
- **F10** reloads shader configuration (ReShade's reload key).

`Underwater/UnderwaterBridge.ini` controls bridge behavior, including the language mode, dungeon-specific water state, oxygen simulation, and dry-area exceptions. The package is configured for automatic voice-language selection where Japanese mod lines are available; lines without a Japanese version remain English. Avoid editing the proxy chain unless you know how the game's OpenGL wrapper is configured.

## Troubleshooting

- **The game fails to start:** confirm that `opengl32.dll`, `opengl32_nepwrap.dll`, `ReShade.ini`, `UnderwaterBridge.addon32`, and the other package files are together beside the game executable. Check that the game is closed while copying and that the three required DLC packs are installed.
- **The game looks unmodified:** verify that you copied the contents of the extracted folder into the game root, rather than nesting the whole folder one level down. Confirm that `opengl32.dll` is the included mod file.
- **ReShade overlay does not appear:** press Home and check that the proxy files and `ReShade.ini` are present in the game root. Check `ReShade.log` in the game folder for loader or shader errors.
- **A required DLC warning appears:** install and enable swimsuit DLC packs 010, 011, and 012, then launch again.
- **The mod was installed over another mod:** restore your backup or reinstall the game cleanly, then install Aquadimension Neptunia. Multiple DLL proxy mods may conflict.

The logs `Underwater\Logs\underwater.log` and `ReShade.log` can help diagnose startup and rendering problems. Remove personal information before sharing logs publicly.

## Uninstallation

1. Close the game.
2. In the game folder, run `Uninstall Aquadimension Neptunia.bat`.

The included script removes what this package installed, including the ReShade and bridge files. It does not touch your saves. Files from other mods in `neptools` are left in place; the `Underwater` folder is removed entirely.

## AI-use disclosure

AI tools were used in the production of this mod. They were part of the workflow for artwork, development, and voice lines; the release credits identify the tools and categories more specifically:

- **Artwork:** some backgrounds and icons were generated with fal.ai image models. Gemini was used in work involving user-created art. Other art direction and selection were handled by the mod author.
- **Development:** Claude (Anthropic) assisted with code and development pipelines. The mod author directed and integrated the work.
- **Voice lines:** Fish Audio marketplace/private voices were used for cast lines, and a local `s1-mini` model was used for selected original characters (Buku-chan, Gabie, and Falcom). These are AI-generated lines, not recordings by the original cast voice actors.

AI assistance does not imply that every asset or line was generated by AI. See `CREDITS_Aquadimension_Neptunia.txt` in the extracted package for the release credits and `LICENSE_ReShade.txt` for ReShade's license.

## Credits and rights

The mod is a fan work for *Hyperdimension Neptunia Re;Birth1* by Idea Factory, Compile Heart, and Felistella. The game and its characters, trademarks, and original assets belong to their respective rights holders. Obtain the game and DLC separately. ReShade is by Patrick Mours and is distributed under its BSD-3-Clause license; the package includes `LICENSE_ReShade.txt`.

## License

The original software components of Aquadimension Neptunia are licensed under the [GNU General Public License v3.0](LICENSE).

You are free to use, study, modify, and redistribute the GPL-covered software in accordance with the terms of the license.

Original narrative content, dialogue, artwork, audiovisual materials, and other non-software creative contributions are not covered by this license unless explicitly stated otherwise.

Third-party components remain subject to their respective licenses.

Hyperdimension Neptunia Re;Birth1 and its associated intellectual property belong to their respective rights holders. No rights over proprietary game assets are granted by this license.

Aquadimension Neptunia is an unofficial, independently developed fan modification.

Copyright © 2026 Ariel Aram.

For distributed GPL-covered binaries, the corresponding source code and necessary build materials must be made available in accordance with GPL-3.0.
