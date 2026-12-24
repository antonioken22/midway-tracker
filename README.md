# Midway Tracker

A fast, lightweight native Windows tracker for all **184 Dota 2 Midway of Madness** souvenirs—with hero tracking and Carry/Support build guides.

<table>
  <tr>
    <td align="center" valign="top" width="50%">
      <b>Souvenir Grid, Search &amp; History</b>
    </td>
    <td align="center" valign="top" width="50%">
      <b>Hero Tracker, Builds &amp; 1–30 Skills</b>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="assets/demo-tracker.gif" alt="Souvenir Tracker Demo" width="100%" />
    </td>
    <td align="center" valign="top" width="50%">
      <img src="assets/demo-guides.gif" alt="Heroes & Build Guide Demo" width="100%" />
    </td>
  </tr>
</table>

## Download & Run

1. Download **`midway-souvenirs.exe`** from the [**Latest Release**](https://github.com/antonioken22/midway-tracker/releases/latest).
2. Double-click to run on **Windows 10 / 11 (64-bit)**—no install, DLLs, or extra files needed.
3. Starts at **`0 / 184`** and auto-saves your progress in `%LOCALAPPDATA%\Dota2MidwaySouvenirTracker\`.

## Features

- **184 Souvenirs Grid** — Dota-style 12-column layout that auto-sorts obtained souvenirs to the top.
- **Instant Search** — Filter by hero name or souvenir name.
- **Heroes to Play** — See which heroes still have missing souvenirs, sorted by most needed.
- **Carry & Support Guides** — Top winrate items, antiques, Shard/Scepter (hover for recipes), and Level 1–30 skill builds for all 31 heroes.
- **Undo / Redo / History** — Full persisted edit history (`Ctrl+Z` / `Ctrl+Y`) with clickable revert and reset confirmation.

## Controls

| Action | Effect |
| :--- | :--- |
| **Hover** | Show souvenir name + heroes (or item recipe / skill level in Guide) |
| **Left-click** | Toggle obtained / unobtained |
| **Right-click** | Edit name, hero pool, custom icon, or open **Build Guide** |
| **`Ctrl+Z` / `Ctrl+Y`** | Undo / Redo |

## Build from Source

```powershell
cargo build --release
```
