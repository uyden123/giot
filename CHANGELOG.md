# Changelog

All notable changes to Giọt are recorded here. Versions are bare semver (`0.1.0`, never `v0.1.0`); a version is minted only when a build is released.

## [0.4.2] - 2026-12-18

### Added
- More of what happens is acted out: inviting a coworker to a shared tree sends the invitation off as a paper plane, someone joining gets a clap, leaving the tree waves it goodbye, and an act that cannot be done (the coworker went offline, the tree is full) has Giọt look around.
- Today's new quests: Giọt sits down a moment and reads them from the notebook. A Pomodoro starts with her bent over her book, and pet mode off with a wave.
- "Giọt tự sắp xếp" in the Nhà tab: she carries a parcel to the house and says so (before, nothing showed).
- Every machine line has a pose: a low battery or a long uptime pants, a full battery cheers, an early start waves good morning, many screens have her look around.

### Changed
- In the notebook's Cài đặt tab, the Lưu button and the note above it stay at the top while the settings scroll under them, so a change can be saved without scrolling back up.

## [0.4.1] - 2026-12-18

### Added
- A coworker's tease now plays out on your screen before the line: a pillow flies in and bonks Giọt (she sees stars and gets dizzy), a water balloon bursts on her head and soaks her, a feather tickles her until she giggles, a paper plane glides in and taps her head. Teasing someone (or teasing back) shows Giọt winding up and throwing the pillow, balloon, feather or plane off the screen.
- Going over to a coworker's: Giọt waves and runs off the side of the screen instead of just disappearing. Coming home she arrives out of breath.
- The shared tree: a new stage gets a cheer, and a ripe harvest shows the fruit she picked.
- Notebook actions are acted out: wearing an accessory or a skin hides Giọt in a sparkly dressing cloud and she spins out in the new look; fertilizer has her walk to the pot and pour the sack; a sticker pack is torn open and the stickers fly out; a purchase comes in a shopping bag; a saved outfit gets a selfie with a flash; a new pot shines; a placed decoration comes as a parcel; a seed is held up with a line about when it will be planted.
- Finished quests, a giant stage, a new achievement or a found egg get a cheer (or a clap) while Giọt is already on screen, and a Pomodoro stop a stretch.

## [0.4.0] - 2026-12-18

### Changed
- Giọt looks like water: a light core and a deeper belly, a slow caustic and a sheen, a rim lit on the light side, shaded arms and legs with round hands and feet, a glass cup whose water tilts as it sloshes, and deeper eyes with two catchlights (on every character).
- One light from the upper left for everything, and soft shadows on the ground: under Giọt, the visitor, the cast, the pot, the house and props, fading as they leave the ground.
- The world follows the time of day: cool in the morning, golden late in the afternoon, dim blue at night, a little warmer in Tết week and cooler in winter. Bubbles, cards and the notebook keep their colors.
- Giant plants: each tree-like kind grows its own shape (a dome, an umbrella, a pergola of grapes, a bonsai's tiers, a teepee of melons and nine more) from a few large leaf masses with the fruit on them, and no two plants of one kind look alike.
- Trà Sữa has a glossy cup and shiny pearls, Cục Đá looks like ice, and Mây Mẹ is a fluffy cloud with a shaded underside.
- Bubbles and paper cards have a soft shadow, a new bubble pops out of its tail, and a hovered button lifts. Text in bubbles, cards and the notebook is firmer and easier to read.
- Hearts, sparkles, stars and coins glow and pop in, a landing splashes a crown of drops, droplets stretch as they fly, each drink sheds a few drops, and an elated Giọt or a golden day glows softly.
- The notebook shows the items themselves: skins and accessories on a small Giọt (who waves when you point at her), pots, seeds as their fruit, fertilizer jars and decorations, and the item's gray silhouette while it is locked. Tabs slide when switched, the dew counts up, and "Hàng xóm" has a drawing while no coworker is there.
- Drawing cost: a giant plant draws faster than in 0.3.3; Giọt and a bubble take about 1.5 to 1.7 times as long per frame.

## [0.3.3] - 2026-12-17

### Fixed
- Teases, visits and invitations from a coworker who shares a tree were mostly dropped: the tree's gossip, sent once a minute, used up the per-sender limit (four datagrams per ten minutes). The gossip no longer counts, and the limit is eight.
- "Rời cây chung" did not stick: a minute later a member's copy, which still lists us, brought the tree back. It now takes two clicks and the tree left stays left.
- Joining a tree that had already ripened paid every past season (dew and a fruit each) on the first copy from the room. Those seasons now count as picked before we came.
- Answering a tree invitation twice reset our own waterings, and answering one while raising another tree replaced that tree; the same invitation clicked twice also waited twice.
- A left click on the tray icon with the notebook open closed it and opened it again at once (the press took the foreground first).
- Coworker acts took up to several minutes to show: the socket was read only every 30 seconds, a show waiting for the stage started only at the next Tick, and coworker shows kept five minutes away from each side of a reminder. The socket is now read every two seconds, what you just did plays as soon as Giọt is free, what a coworker did plays right after the current show, and only the minute before a due reminder holds it back.
- In Mèo Mướp's visit Giọt chased the cat; now the cat chases Giọt, as the scene says (the speaker of a `chase` step is the chaser).

## [0.3.2] - 2026-12-17

### Fixed
- A tease, a visit or a tree invitation never appeared on a coworker's screen while their notebook was open (or pet mode or the Pomodoro companion was on): coworker appearances were held back like reminders. They now wait only for a locked or idle screen, a pause, a fullscreen app, the end of the shift, or the five minutes around a reminder; an overdue reminder held back by the open notebook no longer counts.

### Added
- "Gần đây" in the "Hàng xóm" tab: what was sent and received lately with the time, and how many appearances wait for Giọt to be free.

## [0.3.1] - 2026-12-17

### Changed
- A plant now bears fruit after about 65 cups (about eight work days at the default goal) instead of 190. Fertilizers are rescaled to match, and a harvest pays 20 dew (a golden one 40) instead of 8 (20).
- The shared tree grows in seasons: at 100 waterings it ripens, every member picks a fruit and gets dew, and the group sows the next plant.
- Coworker quests (tease a coworker, send Giọt over) and three coworker achievements; their stickers come from the Bạn bè set.
- Teases that pile up while Giọt is busy show as one appearance naming everyone, and coworker appearances keep five minutes away from a reminder.
- A reminder that comes while Giọt is visiting a coworker opens with Giọt running home.
- A coworker who changes nickname keeps watering the shared tree under the new name.
- The quest "Mở Giọt từ khay hệ thống {n} lần" is now `Chọn "Gọi Giọt ra" {n} lần`, since a left click on the tray icon opens the notebook.

### Fixed
- Quests that only coworkers can finish ("Đón bạn ghé thăm") were drawn even with the LAN off.

## [0.3.0] - 2026-12-17

### Added
- Coworker play over the LAN, in the new notebook tab "Hàng xóm" and in tray ▸ "Cả phòng hôm nay" ▸ a coworker: tease a coworker's Giọt (throw a pillow, splash water, tickle, a paper plane) and they can tease back; send Giọt over to visit for a while; raise a tree together, where every cup anyone in the group drinks waters it. Giọt also sneaks off to tease someone on its own, at most once a day. Needs LAN on and the coworkers on 0.3.0.
- Right click the drop tab at the screen edge to put it away, or toggle it in tray ▸ Giọt.

### Changed
- A left click on the tray icon opens the notebook (and a second one closes it); "Gọi Giọt ra" in the tray menu calls Giọt out as the left click used to.
- Plants are drawn more lifelike: leaves fold along the midrib with light from the upper left, stems and trunks are shaded, tree canopies are layers of leaves with twigs inside, fruit is round and shiny, the sunflower disk is a real seed spiral, the cactus is ribbed and the bonsai pads are needle tufts.

### Fixed
- Quest titles in the notebook showed `{n}` instead of the target.

## [0.2.0] - 2026-12-17

### Added
- Ten minigames in the tray submenu "Chơi với Giọt" (catch drops, bubble pop, whack Trà Sữa, keepy-uppy, memory drops, rock paper scissors, cup shuffle, reflex, fishing and a quiz run), each in a small play area with Giọt cheering beside it. From level 2 Giọt may invite you to one (once a day, can be turned off). Best scores are kept; a game never starts by itself and a due reminder waits until it ends.
- 24 random events at ambient moments from level 1: butterflies, soap bubbles, a paper plane, juggling, dancing, a skateboard, fishing at the taskbar, rain and umbrella, a sneeze, reading, meditation, a balloon, a tightrope, a selfie, a kite, a snowman, lì xì in Tết week and more, some only in their season.
- Six new entrances (bounce in, teleport, balloon descent, edge slide, vine swing, cloud beam).
- Giọt is always alive: a jelly body that squashes and stretches, water that sloshes in the cup, idle fidgets while she waits, faces that blend instead of snapping and a rare golden day.
- New mouse play: double click for a spin or a backflip, the wheel puffs her up like a balloon (and pops her), tickle, a lingering cursor makes her blush, circling her makes her dizzy, a click while she flies keeps her bouncing, and Trà Sữa, Cục Đá and Mây Mẹ answer a click.
- 29 hidden surprises (gestures, holidays, clock times, cup counts, rare moments) with their own short scenes, and 26 achievements, all in the new tray submenu "Bộ sưu tập".
- A garden of 21 plants (16 new, three of them secret) that are each unique, can bear golden fruit or rainbow flowers, and can be played with: rustle the leaves, flick away pests, welcome visiting bees, ladybugs and snails, pull weeds. The pot size is set by `[garden] scale`.
- About 1100 more lines of dialogue, many of them fresh lines for the everyday reminders, and 36 more water quiz questions (64 in all).
- Preview flags `--demo-game <id>`, `--demo-event <id>` and `--demo-egg <id>`.
- `[behavior]` keys `fps`, `ambient_per_day`, `minigames` and `minigame_invites`.
- Rewards: giọt sương (dew) earned from cups, quests, games, harvests and more; a shop with a daily rotating stock for 20 Giọt skins, 40 wearables, 30 pots, seeds, 8 fertilizers, 50 decorations and sticker packs; plants that grow into giants.
- A notebook-styled corner panel "Sổ tay của Giọt" (bag, style, garden, house, shop, quests and stickers, achievements, a settings editor that keeps config.toml comments, about) with a small handle at the bottom-right.
- Three daily quests from a pool of 60, a weekly quest, an 80-sticker book, Giọt's little house, 15 performances, a weekly diary card, a Pomodoro companion, an opt-in pet mode, machine-state remarks, "Bạn có biết?" with about 3000 facts, four new side characters, story seasons 2 and 3, 8 more entrances and 10 more mouse gestures.
- LAN: per-adapter sends, nickname keying, wider LAN-only acceptance, `[lan] peers`, a read-only firewall check, "Kiểm tra LAN" diagnostics and event-only log lines.
- Optional update check (`[update] auto_check`, off by default; manual from the panel and tray): github.com only, SHA-256 verified, applied only after confirmation.

### Changed
- Frames follow `[behavior] fps` (30 to 100, also after reloading the config) and a layer whose pixels did not change is no longer redrawn on screen.
- The tray menu is grouped into submenus (Nhiệm vụ hôm nay, Giọt, Tập trung, Kể chuyện hay) and gains "Mở sổ tay", "Kiểm tra LAN" and "Kiểm tra cập nhật".
- Motion is smoother: layer windows keep a steady size on a grid, the character is placed at sub-pixel positions and timer jitter is smoothed out of the frame time.
- The pot and plant are larger by default (`[garden] scale = 1.6`).
- New sounds for pops, dings and boops when `sound` is on.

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

[0.2.0]: https://github.com/uyden123/giot/compare/0.1.0...0.2.0
[0.1.0]: https://github.com/uyden123/giot/releases/tag/0.1.0
