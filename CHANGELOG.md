# Changelog

All notable changes to Giọt are recorded here. Versions are bare semver (`0.1.0`, never `v0.1.0`); a version is minted only when a build is released.

## [0.1.0] - 2026-12-14

First release.

### Added
- Giọt, a chibi water drop drawn entirely in code, lives on the Windows 10/11 desktop in layered overlay windows that never take focus and let clicks through transparent pixels. One `giot.exe` (about 1.9 MB), raw Win32 with a single message loop, per-monitor DPI v2, single instance, tray icon only.
- Reminders follow the work-day schedule in `config.toml` (work days, shift, lunch, interval with jitter, daily goal, skip dates). Giọt skips a turn while the screen is locked, the user is away, or an app is fullscreen, presenting or in quiet hours; nags are capped and a stretch alert fires after long sitting.
- Ten entrance types (peek, rise from the taskbar, rope, corner wave, taskbar sit, parachute, shy, window edge, doze, window ride) picked by weight among the unlocked ones, never the same twice in a row.
- 21 parametric expressions, an emotion model (joy, energy, sulks) with a plumpness that shows how well the user drinks, four relationship levels that only go up, and a memory of the user (title, streaks, absences, answers, anniversaries).
- The 9-chapter story "Hành trình về biển", told one chapter per appearance as cups and levels unlock it and replayable from the tray, including the trip day with a seaside postcard and the return with "Mùa 2" lines.
- Side characters with their own voices and scenes: Trà Sữa (weekly rival with a chase around the screen edge), Cục Đá (summer cousin who melts and says "Đi đây."), Mây Mẹ (from chapter 3 and on anniversaries) and Con Trỏ (the real cursor, high fives and hugs). Before chapter 3 an anniversary is celebrated by Giọt alone.
- 632 dialogue lines, 26 scenes and 28 sourced water quiz questions in data files; lines that mention a later chapter wait until it is told.
- Mouse play: petting, poking (ten fast pokes split Giọt into three drops), dragging, throwing, shaking, cup clicks, right click for later. From level 3 windows are platforms: Giọt walks, sits swinging and lies on window tops, rides moving windows and gets flung by a hard drag.
- A garden of five plants that grows with every cup through seven stages to harvest, droops after a dry day, and can be turned off.
- Ambient moments, hide-and-seek, high fives and seasonal accessories (Christmas hat, Tết scarf on the lunar calendar, summer sunglasses, goal crown).
- "Giọt sang nhà hàng xóm": opt-in LAN visits over UDP broadcast inside the work shift only, with untrusted-input validation (size, version, room, private source IP, sanitized NFC nicknames, rate limit, 50 neighbors, 3-minute expiry), nothing about colleagues written to disk, and a retry after a failed bind.
- Tray menu: drink, garden, retell, room list (LAN), pause one hour or the rest of the day, start with Windows (HKCU Run), open and reload config, quit.
- `config.toml` with Vietnamese comments and clamped values, `memory.toml` with a `.bad` backup on corruption and no save over a locked file, a size-capped `giot.log` for errors only.
- Optional PNG skins from `%APPDATA%\giot\skins\<name>` with size and frame limits and a fallback to the drawn Giọt.
- Preview flags `--demo`, `--demo <id>`, `--demo-story`, `--demo-level`, `--demo-mood`, `--demo-garden`, `--demo-cast`, `--demo-hide` and `--demo-lan` that write nothing and open no socket.
- Once nothing is on screen every window, buffer, font and skin frame is released and the working set is trimmed.

[0.1.0]: https://github.com/uyden123/giot/releases/tag/0.1.0
