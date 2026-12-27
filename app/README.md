# Aquadimension Neptunia Launcher

A Windows launcher for the mod: it finds the game, installs, updates, sets up and removes the mod, starts the game and plays the mod's music. Built with [GPUI](https://gpui.rs).

**Players need only `AquadimensionNeptuniaLauncher.exe`.** No Rust, Cargo, Python, 7-Zip or Visual C++ runtime. Windows 10 or 11, 64-bit.

## What it does

- **Find**: GOG (registry), Steam (all libraries), the usual folders, or a folder you choose. It tells the GOG program from others and checks for the three swimsuit DLCs.
- **Install and update**: takes the newest `.7z` from this repository's releases, or a `.7z` you already have. A stopped download continues. Every file is checked against the release's own list before the first one goes into the game. If the last step is cut off, the app finishes it later without a new download.
- **Other versions**: every published version can be installed. For an older one, the newer version is taken out completely first; its settings go back to their defaults.
- **Play**: starts the game, stops the music and gets out of the way. Changes are closed while the game runs. Version 1.0.0 cannot go full screen, so for it the game's `FullScreen` setting is turned off and put back afterwards.
- **Music**: plays the tracks the mod added, straight from the installed sound bank (`neptools/sound/SOUND.delta`). The list is `TRACKS` in `src/library/music.rs`.
- **Look**: Water, Sludge or Cold, in the colours of the mod's own three waters.
- **Set up**: three presets (Light, Balanced, Full) and every setting on its own. Needs version 1.1.0 or newer.
- **Remove**: runs the uninstaller of the installed version. Files of other mods that the install replaced come back.
- Saves are copied to `%LOCALAPPDATA%\Aquadimension Neptunia\Save backups` before each install and removal. The app never deletes those copies.

## What a release must have

The app lists all published releases of this repository (no drafts, no pre-releases) and offers the highest version as the newest. Each needs:

- a tag like `v1.1.0`
- one asset ending in `.7z`, made by `package_mod.py --sevenz`
- GitHub's own SHA-256 for that asset (GitHub adds it by itself)

A new archive under the same tag is offered as "a newer build" to players who installed with the app.

## Build

For developers only. Needs Rust (stable, MSVC) and the Visual Studio C++ build tools.

```
powershell -ExecutionPolicy Bypass -File build.ps1
```

This runs the tests and writes `dist\AquadimensionNeptuniaLauncher.exe`.

`cargo run --example cli -- inspect "GAME FOLDER"` does the same work without the window; see `examples/cli.rs`.

`src/library/` does the work on the game folder and has no window; `src/window/` is the app you see.

| File | Part |
|---|---|
| `src/library/game.rs` | finds the game, reads the state of its folder |
| `src/library/release.rs` | newest release, download |
| `src/library/install.rs` | install, finish, remove, save copies |
| `src/library/saves.rs` | checks and repairs save slots |
| `src/library/settings.rs` | settings files, options, presets |
| `src/library/music.rs` | finds, decodes and plays the tracks |
| `src/library/logs.rs`, `discord.rs`, `system.rs` | log bundle, Discord status, what only Windows can tell |
| `src/window/main.rs` | the window's state and shell |
| `src/window/play.rs`, `player.rs`, `settings_page.rs`, `help.rs` | one file for each page |
| `src/window/session.rs` | what happens while the game runs |
| `src/window/ui.rs`, `theme.rs`, `tank.rs`, `mark.rs` | controls and looks |
| `tools/third_party.py` | writes `THIRD_PARTY.txt`; run it after the dependencies change |

A setting that the mod gains later goes into `OPTIONS` in `src/library/settings.rs`. Settings that an installed version does not have are hidden.

## While the game runs

While the window is open the Discord status says "In the launcher"; during the game it says "Playing the underwater mod". It is re-sent every 20 seconds, so it returns when Discord starts late or restarts.

Play closes the window. A windowless copy of the app (`--watch`) starts the game, shows the Discord status and opens the window again when the game closes. The status is Discord Rich Presence: it appears on the player's profile, it is not drawn over the game, and it can be turned off on the Settings page.

## Saves and logs

The app copies the save folder before every install and removal. The Help page checks each slot (the game's own MD5), repairs a damaged one from its newest good copy, or restores a whole copy. **Gather logs** puts the mod's and the app's logs into one zip on the desktop, with the Windows user name taken out.

Downloads come in 8 MB pieces over four connections, written straight into one file. A stopped download keeps the finished pieces, and the result is checked against the published SHA-256.
