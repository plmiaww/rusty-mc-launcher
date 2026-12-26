# Rusty Launcher

[![Rust](https://img.shields.io/badge/rust-1.82+-orange.svg)](https://rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/plmiaww/rusty-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/plmiaww/rusty-launcher/actions/workflows/ci.yml)

Nowoczesny, cross-platform launcher do Minecrafta napisany w języku Rust z graficznym interfejsem opartym na egui/eframe.

## Funkcje

- **Wiele loaderów:** Vanilla, Fabric i Forge
- **Dedykowany katalog gry:** Wszystkie pliki (wersje, biblioteki, assety) w `./minecraft_data`
- **Tryb offline:** Generowanie stabilnego UUID na podstawie nicku gracza
- **Konfigurowalny RAM:** Suwak od 1 do 12 GB
- **Pasek postępu:** Rzeczywisty postęp pobierania bibliotek i assetów
- **Panel logów:** Podgląd stdout/stderr z procesu gry w czasie rzeczywistym
- **Zapis konfiguracji:** Nick, RAM, loader, wersja w `config.json`
- **Otwórz folder gry:** Szybki dostęp do katalogu z plikami Minecrafta

## Wymagania

- Rust (stable) i Cargo
- Java (zainstalowana w systemie lub pobierana automatycznie)
- Połączenie internetowe (do pobierania plików gry)

## Instalacja i budowanie

```bash
# Sklonuj repozytorium
git clone github.com/plmiaww/rusty-mc-launcher
cd rusty-launcher

# Skompiluj w trybie release
cargo build --release

# Uruchom
./target/release/rusty_launcher
```

## Użycie

1. Uruchom `rusty_launcher`
2. Wpisz nick gracza (wymagany, bez spacji)
3. Wybierz loader (Vanilla, Fabric, Forge)
4. Wybierz wersję Minecrafta
5. Ustaw ilość RAM (GB)
6. Kliknij **Graj** — jeśli wersja nie jest zainstalowana, zostanie pobrana przed uruchomieniem

## Technologie

- **Rust** — język programowania
- **egui / eframe** — graficzny interfejs użytkownika
- **tokio** — asynchroniczność
- **reqwest** — klient HTTP
- **serde / serde_json** — obsługa JSON
- **zip** — rozpakowywanie natywów
- **sha1 / md5** — weryfikacja plików i UUID offline

## Struktura projektu

```
src/
  main.rs       — GUI (egui) i punkt wejścia
  lib.rs        — definicja modułów biblioteki
  config.rs     — konfiguracja użytkownika (config.json)
  download.rs   — pobieranie plików z weryfikacją SHA-1
  error.rs      — typy błędów aplikacji
  events.rs     — zdarzenia z wątków w tle do UI
  java.rs       — wykrywanie Javy
  launcher.rs   — typy loaderów i reporter postępu
  modloader.rs  — instalacja loaderów (Fabric/Forge)
  modrinth.rs   — integracja z API Modrinth
  mojang.rs     — manifeście Mojang, client json, komenda uruchomieniowa
  util.rs       — UUID offline, walidacja nicku, ścieżki Maven
```

## Licencja

MIT — patrz plik [LICENSE](LICENSE).
