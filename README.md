# Rusty Launcher

[![Rust](https://img.shields.io/badge/rust-1.82+-orange.svg)](https://rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/plmiaww/rusty-mc-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/plmiaww/rusty-mc-launcher/actions/workflows/ci.yml)

Modern Minecraft launcher written in Rust with a graphical interface based on egui/eframe, featuring a Polyfrost-inspired dark theme.

## Features

- **Multiple loaders:** Vanilla, Fabric and Forge
- **Dedicated game directory:** All files (versions, libraries, assets) in `./minecraft_data`
- **Offline mode:** Stable UUID generation based on player username
- **Configurable RAM:** Slider from 1 to 12 GB
- **Progress bar:** Real-time download progress for libraries and assets
- **Log panel:** View game stdout/stderr in real time
- **Settings persistence:** Username, RAM, loader, version, Java path saved in `config.json`
- **Open game directory:** Quick access to Minecraft files
- **Java auto-detection:** Automatically finds Java on your system
- **Version list:** Fetches available versions from Mojang API

## Requirements

- Rust (stable) and Cargo
- Java (installed on system or auto-detected)
- Internet connection (for downloading game files)

## Installation and Building

```bash
<<<<<<< HEAD
# Clone the repository
git clone https://github.com/plmiaww/rusty-mc-launcher.git
cd rusty-mc-launcher
=======
# Sklonuj repozytorium
git clone github.com/plmiaww/rusty-mc-launcher
cd rusty-launcher
>>>>>>> 41ad3542a30e6c35afae1a51f435f4c1e4200dac

# Build in release mode
cargo build --release

# Run
./target/release/rusty_launcher
```

## Usage

1. Run `rusty_launcher`
2. Enter your player name (required, no spaces)
3. Select loader (Vanilla, Fabric, Forge)
4. Select Minecraft version
5. Set RAM amount (GB)
6. Click **PLAY** — if the version isn't installed, it will be downloaded first

## Technologies

- **Rust** — programming language
- **egui / eframe** — graphical user interface
- **tokio** — asynchronous runtime
- **reqwest** — HTTP client
- **serde / serde_json** — JSON handling
- **zip** — native extraction
- **sha1 / md5** — file verification and offline UUID
- **dunce** — path canonicalization
- **rfd** — file dialogs
- **chrono** — timestamps

## Project Structure

```
src/
  main.rs       — GUI (egui) and entry point
  lib.rs        — library module definitions
  config.rs     — user configuration (config.json)
  download.rs   — file downloading with SHA-1 verification
  error.rs      — application error types
  events.rs     — background task events
  java.rs       — Java detection
  launcher.rs   — loader types and progress reporter
  modloader.rs  — mod loader installation (Fabric/Forge)
  modrinth.rs   — Modrinth API integration
  mojang.rs     — Mojang manifest, client JSON, launch command
  util.rs       — offline UUID, username validation, Maven paths
```

## License

<<<<<<< HEAD
MIT — see [LICENSE](LICENSE).
=======
MIT — patrz plik [LICENSE](LICENSE).
>>>>>>> 41ad3542a30e6c35afae1a51f435f4c1e4200dac
