# Giọt architecture and behavior contract

> updated 2026-12-14 · 0.1.0 (unreleased)

Giọt is a lib + bin crate on one UI thread with a blocking `GetMessageW` loop. Every decision and every per-frame simulation step is a pure function (no Win32, no clock reads, no fs) so it can be unit-tested; the Win32 shell only gathers snapshots, calls the core, renders the layers the core asks for, and executes the returned `Effect`s. Every visible thing is its own per-pixel-alpha layered window. Dialogue, scenes, story, quiz and the config template are embedded TOML with closed vocabularies, so a typo fails a test instead of shipping.

Authority: this document records the intended behavior and structure of Giọt and fixes everything the pub signatures in `src/` cannot say. The "§" references to Vietnamese headings (for example § Mối quan hệ, § Cửa sổ là sân chơi) are names of the product's feature areas, used as labels only. Signatures in `src/` are the contract for code shape: when this file and a signature disagree, the signature wins and this file gets fixed.

## Module map

| File | Responsibility |
|---|---|
| `src/main.rs` | `#![windows_subsystem = "windows"]`, calls `giot::run()` |
| `src/lib.rs` | module tree, `run()` |
| `src/geom.rs` | `PointF`, `RectF`, `RectI` |
| `src/anim.rs` | easing/interpolation shared by every motion script |
| `src/frame.rs` | shell/core contract: `FrameInput`/`FrameOutput`/`FrameRequest`, `LayerId` (z order), `MonitorInfo`, `monitor_at`, `Effect`, `MouseEvent`, `WindowInfo`, `LanInbox` |
| `src/event.rs` | `AppEvent`, `TimerId`, `TrayEvent`, `MenuCmd` |
| `src/tuning.rs` | every product tuning number, `ANNIVERSARIES` |
| `src/time.rs` | `Date`/`TimeOfDay`/`LocalDateTime`/`Weekday`, days-from-civil math, `Clock` trait, `FakeClock` |
| `src/scheduler.rs` | reminder schedule, nags, pauses, away/return, sitting alert, timer plan (pure); work-day helpers |
| `src/emotion.rs` | joy/energy/plumpness/sulk, mood, expression resolution (pure) |
| `src/relationship.rs` | affection awards, 4 levels, `Feature` gating, anniversaries |
| `src/config.rs` | `Config` types + defaults, parse/sanitize/load-or-create |
| `src/memory.rs` | `Memory` aggregate, atomic save, corrupt-file recovery, day rollover, drink/pet/hide recording |
| `src/paths.rs` | `%APPDATA%\giot\` layout and resolution |
| `src/log.rs` | capped `giot.log`, panic hook |
| `src/autostart.rs` | HKCU Run value |
| `src/dialogue.rs` | dialogue schema, `Ctx` tables, validators; line selection, expansion, bubble splitting, time slots, app categories |
| `src/story.rs` | chapter metadata (parse/validate), unlock queue, trip day, replay list |
| `src/scene.rs` | scene schema (parse/validate), `SceneRun` cursor |
| `src/quiz.rs` | quiz schema (parse/validate), pick |
| `src/physics.rs` | gravity, bounce, throw, wall splat, squash spring (pure) |
| `src/interaction.rs` | gestures: click, pet, poke streaks, drag/throw/shake, hand touch (pure) |
| `src/platform.rs` | window-top platform choice, landing, riding |
| `src/garden.rs` | plant kinds, growth stages, droop/recover, harvest (pure); wire names |
| `src/ambient.rs` | daily ambient-moment plan, 15-minute rule, kind pick (pure) |
| `src/seasonal.rs` | Noel/Tết/summer flags, verified Tết table, worn accessories (pure) |
| `src/lan.rs` | packet codec, untrusted-input validation, neighbor table, `LanLink` socket wrapper; `sanitize_text` |
| `src/render/mod.rs` | tiny-skia helpers, RGBA->BGRA swap, layer clipping, PNG review sheet |
| `src/render/text.rs` | fontdue loading/fallback, measure/wrap/draw, release; `nfc`, `font_dir` |
| `src/bubble.rs` | bubble layout, placement/flip, typewriter, buttons, hit test, name tag |
| `src/render/postcard.rs` | trip-day postcard art + handwriting |
| `src/render/props.rs` | rope, parachute/pop, big bottle, Zzz, rain, splash, vapor, Thùng Rác; one-shot `lifetime` |
| `src/render/tray_icon.rs` | glass icon with water level and "z" |
| `src/character/skin.rs` | PNG skin loading and state mapping |
| `src/character/mod.rs` | `Character` trait, `DrawParams` (incl. `talking`/`leaving`), `Pose`, `HitRegions`, `BodyAnchors`, `CharacterId`, skin loading |
| `src/character/expression.rs` | `Expression` -> `ExpressionParams` table; names |
| `src/character/face.rs` | shared face drawing, head turn (`draw_face_with`, `turn_offset`) |
| `src/character/giot.rs` | Bé Giọt art (+ visitor tint, split easter egg) |
| `src/character/accessory.rs` | accessory kinds/slots, wire names, drawing and layout (`extent`, `slot_anchor`) |
| `src/render/particles.rs` | stateless particle emitters and bursts |
| `src/cast/mod.rs` | cast factory, default expressions, shared cast rig (`face_params`) |
| `src/cast/tra_sua.rs`, `cuc_da.rs`, `may_me.rs` | cast art |
| `src/render/garden.rs` | pot and parametric plants, droop, butterfly, sparkle, rain, apricot branch |
| `src/entrance/mod.rs` | `Entrance` trait, directive/event/ctx types, registry, availability, weighted pick, the React timing every entrance shares (`react_len`, `react_gesture`); `EntranceId::min_level` |
| `src/entrance/peek_side.rs`, `rise_taskbar.rs`, `hang_rope.rs`, `wave_corner.rs`, `sit_taskbar.rs` | entrance state machines |
| `src/entrance/parachute.rs`, `shy.rs`, `window_edge.rs`, `doze.rs`, `window_ride.rs` | entrance state machines |
| `src/activity.rs` | ambient/stretch/water/celebrate/leave/high-five motions (Entrance trait) |
| `src/hide_seek.rs` | hide-and-seek spot choice and state machine |
| `src/win/mod.rs` | wide strings, dispatcher seam, hinstance, DPI/COM init, fine timer, working-set trim, exe path, open file; `SystemClock`, `mono_ms`, `unpack_point` |
| `src/win/app_window.rs` | hidden app window, `map_message`, timers, message loop, summon |
| `src/win/single_instance.rs` | named mutex |
| `src/overlay.rs` | `LayerWindow`: layered window + grow-only DIB + present/hide/restack, capture, mouse -> `AppEvent` |
| `src/sound.rs` | synthesized "bloop" WAV, `PlaySoundW` |
| `src/tray.rs` | tray icon/tooltip/balloon/menu (menu model and tooltip pure); `decode_callback`, `Tray::new` |
| `src/win/sysinfo.rs` | idle, notification state, cursor + button, monitors, window enumeration, foreground exe; `idle_from_ticks`, `classify_window` |
| `src/world.rs` | pure aggregate state + event handlers |
| `src/director.rs` | what to show when (`ShowRequest`) |
| `src/show.rs` | running show: actors, bubble, scene runner, garden, postcard; private parts `show/actor.rs` (drivers, motions, actor layer rect and drawing with the clip), `show/talk.rs` (bubbles, script cursor), `show/flow.rs` (task runner), `show/input.rs` (gestures, answers, ignore) |
| `src/stage.rs` | layer presenter `LayerStack`: one surface per `LayerId`, reused RGBA buffers, show/hide per frame, re-stack, full release; generic over `LayerHost`/`LayerSurface`, so it imports nothing from Win32 (the shell's host wraps `overlay::LayerWindow`) |
| `src/demo.rs` | `--demo*` flags |
| `src/app.rs` | startup, APP/QUEUE/DEFERRED dispatcher, effect execution, LAN socket, deferred modal work |
| `assets/*.toml` | embedded data; content is split into sections under header comments |
| `tests/schema.rs` | schema gate: assets parse, template == defaults, memory round-trips |
| `tests/common/mod.rs`, `tests/content_dialogue.rs`, `tests/content_scenes.rs` | content rules over the embedded assets: structure and coverage minimums |
| `tests/render_sheet.rs` | `#[ignore]` full PNG sheet into `$GIOT_SHEET_DIR` |
| `README.md`, `CHANGELOG.md`, `docs/*` | user docs, release history, this document |

## Runtime & event flow

```mermaid
flowchart LR
  OS[Windows messages] --> WP1[app_window wndproc: map_message]
  OS --> WP2[overlay wndproc: capture + GetMessagePos]
  WP1 -->|AppEvent| PE[win::post_event]
  WP2 -->|AppEvent::Mouse| PE
  PE --> Q[(QUEUE)]
  Q --> D{APP free and Some?}
  D -->|no: return, outer drain picks it up| X[ ]
  D -->|yes| DR[drain loop, one event at a time]
  DR -->|Timer Tick + LanInbox| T[World::on_tick]
  DR -->|Timer Anim| F[frame_request -> FrameInput -> World::on_frame]
  DR -->|Tray / Menu / Summon / Clock jumps / Config| H[World handlers]
  T --> E[Effects]
  F --> L[LayerSpecs + Effects]
  H --> E
  L --> R[World::render per layer -> LayerWindow::present -> restack]
  E --> SH[shell executes: sound, tray, save, timers, trim, LAN socket]
  E -->|ShowTrayMenu / OpenConfigFile| DF[(DEFERRED)]
  DR -->|APP borrow dropped| RUN[deferred runner, IN_MODAL]
  DF --> RUN
  RUN -->|TrackPopupMenu result| PE
```

Startup (`app::run`): `log::install_panic_hook` -> `win::mono_ms()` (fixes the monotonic origin) -> `win::init_dpi_awareness` -> `win::init_com` -> parse demo flags (`demo::parse_args`; an error is logged and ballooned, and `demo::fallback` picks the run: a mistyped `--demo*` flag still previews as `--demo`, any other stray argument runs normally) -> (not demo) `single_instance::acquire`, else `summon_running_instance` and exit -> `Paths::resolve` + `ensure_dir` -> `log::init` -> `Config::load_or_create` -> `Memory::load` (`LoadOutcome::Unavailable` -> the session never saves) -> `World::new` (code-drawn Giọt; the shell hands over the configured skin with `World::set_character` before the first frame of each show) -> `win::set_dispatcher` -> `AppWindow::create` (events queued meanwhile wait: APP is still `None`; `session_notification_error()` -> `log::error` when `Some`, lock detection then relies on idle time) -> `Tray::new` + `add` (kept even when `add` fails) -> install `App` into APP -> drain the queue once -> balloons for config/memory errors -> `World::on_clock_jump(now)` effects -> arm timers from `World::timer_plan` -> `win::trim_working_set` -> `run_message_loop`. Shutdown (`Effect::Quit`, `EndSession { ending: true }`): `World::on_end_session` -> save memory (not demo, not after `Unavailable`), close the LAN socket, remove the tray icon, drop layers, `post_quit`.

Event sources: the app window, through `app_window::map_message` (table in its doc): `WM_TIMER`, `TRAY_CALLBACK` (`tray::decode_callback`), registered `TaskbarCreated` and `giot-summon`, `WM_TIMECHANGE`, `WM_POWERBROADCAST` suspend/resume, `WM_WTSSESSION_CHANGE` (lock and console/remote disconnect -> `SessionLock`; unlock and connect -> `SessionUnlock`), `WM_DISPLAYCHANGE`/`WM_DPICHANGED`/work-area change -> `DisplayChanged`, `WM_ENDSESSION { ending }`, `WM_CLOSE`. Overlay windows: mouse messages (`overlay::mouse_kind`), `WM_CAPTURECHANGED`, `WM_MOUSELEAVE`. Mouse events are buffered by the dispatcher and handed to the next `on_frame` in arrival order.

Shell-owned state in `App` (besides `World`): `AppWindow`, `Tray`, layer windows + per-layer RGBA buffers, `Fonts`, cached `monitors`, the `locked` flag (from `SessionLock`/`SessionUnlock`), armed-timer flags, `Option<LanLink>` plus the LAN retry (a failed bind keeps the wanted port and tries again on a Tick after `LAN_RETRY_MS`; one balloon for the first failure; `lan_close`, a successful open and quit cancel it; the world is never told), paths. Every handler that needs "now" reads `win::SystemClock` once per event.

## Reentrancy rules

`panic = "abort"`: a double `RefCell` borrow kills the process, so these are hard rules.

1. Thread-locals in `app.rs`: `APP: RefCell<Option<App>>`, `QUEUE: RefCell<VecDeque<AppEvent>>`, `DEFERRED: RefCell<VecDeque<Deferred>>`, `IN_MODAL: Cell<bool>`, with `enum Deferred { TrayMenu { model: MenuModel, x: i32, y: i32 }, OpenConfig(PathBuf) }` private to `app.rs`. The only other thread-local state a wndproc touches is `Cell`s (the dispatcher fn pointer in `win`, the hand-cursor flag in `overlay`).
2. Every wndproc converts its message to an `AppEvent` and calls `win::post_event`. The dispatcher pushes it (borrow QUEUE, `push_back`, drop), then drains only if `APP.try_borrow_mut()` succeeds and APP is `Some`; otherwise it returns and the outer drain (or the one-off drain after `App` is installed) picks the event up.
3. The drain pops one event at a time (borrow QUEUE, `pop_front`, drop) and handles it with APP borrowed. QUEUE is never borrowed across any call.
4. Messages needing a synchronous answer never touch APP: `WM_MOUSEACTIVATE` -> `MA_NOACTIVATE`, `WM_NCHITTEST` -> `DefWindowProcW`, `WM_SETCURSOR` -> left to `DefWindowProcW` (the real cursor shape is never replaced), `WM_ERASEBKGND` -> 1, `WM_PAINT` -> validate, `WM_QUERYENDSESSION` -> TRUE.
5. Calls that synchronously send messages back (`SetCapture`, `ReleaseCapture`, `ShowWindow`, `SetWindowPos`, `DestroyWindow`, `UpdateLayeredWindow`, `Shell_NotifyIconW`, `SetForegroundWindow`) are allowed while APP is borrowed: their reentrant messages only queue (rule 2).
6. Calls that pump messages or run a modal loop (`TrackPopupMenu`, `ShellExecuteExW`, any message box) never run under the borrow. `Effect::ShowTrayMenu` and `Effect::OpenConfigFile` are turned into a `Deferred` while APP is borrowed (the menu model is built there: `tray::build_menu(&world.menu_state(autostart::is_enabled()))`) and pushed to DEFERRED. After a drain finishes and the APP borrow is dropped, the runner pops one item (DEFERRED borrow released before executing), sets `IN_MODAL`, executes it, clears `IN_MODAL`, drains QUEUE again, and repeats until DEFERRED is empty. A nested drain inside the modal loop (timers, mouse) handles events normally but never runs DEFERRED items while `IN_MODAL` is set (the outermost runner does), and a `ShowTrayMenu` emitted while `IN_MODAL` is dropped. The chosen menu command re-enters as `AppEvent::Menu`.
7. Pure modules never see APP, QUEUE, DEFERRED, HWND or any Win32 type.
8. `EndSession { ending: true }` saves memory before the wndproc returns when APP is free (the process may be killed right after). If it arrives while APP is busy (sent during a shell call under the borrow), it runs right after that handler returns; the residual window is one handler long and accepted.

## Timers

All on the hidden app window; ids are `TimerId` discriminants. The shell records which timers are armed and drops a `WM_TIMER` for an id it has killed (`KillTimer` does not remove an already-posted message).

| Timer | Period | Runs when | Handler |
|---|---|---|---|
| `Tick` (1) | `TICK_INTERVAL_MS` = 30 s | `TimerPlan::Tick`: inside the shift (`WorkPhase::Working` or `Lunch`) on a work day, or while a demo runs | tray re-add if `!tray.is_added()`; drain the LAN socket into a `LanInbox`; build `TickInput` (`sysinfo::idle_seconds`, `locked`, `sysinfo::notifications_busy`, `showing = world.wants_frames()`); `World::on_tick(&input, mono_ms, &inbox)` |
| `Wake` (2) | one-shot | `TimerPlan::WakeAt(t)`: outside the shift; armed for `ms_until(t)` clamped to 1 s..6 h (a plan already in the past cannot spin the loop); the wndproc kills it before posting | tray re-add if needed; `World::on_clock_jump(now)` then re-arm from `timer_plan` |
| `Anim` (3) | `ANIM_INTERVAL_MS` = 33 ms | only while `World::wants_frames()`; `win::begin_fine_timer` when armed, `end_fine_timer` when killed (the default 15.6 ms system tick would stretch 33 ms to ~47 ms) | § Frame contract |

- `Effect::Reschedule` re-reads `World::timer_plan(now)`: Tick -> kill Wake, arm Tick only when it is not armed (a re-plan never pushes the 30 s cadence back); WakeAt -> kill Tick, arm Wake; Off -> kill what is armed.
- The shell arms timers with `AppWindow::try_set_timer` and sets its armed flag only on `Ok` (the `Err` is logged); `set_timer` is the infallible form.
- Re-plan triggers: startup, `WM_TIMECHANGE`, resume, session unlock, config reload, every scheduler state change. Suspend does nothing (timers stop with the machine).
- No sleep loops, no polling faster than Tick. LAN never forces Tick outside the shift: the socket is closed there (§ LAN packet).
- `mono_ms` everywhere is `win::mono_ms()` (`Instant`, sub-ms); frame `dt` is its difference, clamped to `FRAME_DT_MAX_S`.

## Frame contract

Per ANIM tick, in this order:

1. `let req = world.frame_request()`. The shell builds `FrameInput`: `now`, `mono_ms`, `dt`, `cursor` (`sysinfo::cursor_pos`), `left_down` (`sysinfo::left_button_down`), buffered mouse events, `monitors` (cached `sysinfo::monitors`, refreshed on `DisplayChanged`), `foreground` (`sysinfo::foreground_window`, every frame), `windows` only if `req.windows` (`sysinfo::enum_windows`), `tracked` only if `req.track` (`sysinfo::window_info`), `app` only if `req.app` (`sysinfo::foreground_exe_name` -> `dialogue::app_category`; the string is dropped there).
2. `World::on_frame(&input, &mut fonts) -> FrameOutput { layers, effects }`. Pure and deterministic given input + world RNG; hit regions come from `Character::hit_regions` (never from rendering); fonts are used only for layout (bubble and postcard sizes, button rects).
3. For each `LayerSpec` with `visible`: ensure its `LayerWindow`; resize that layer's RGBA buffer (a `Vec<u8>` kept while shown, grows only) to `w * h * 4`, clear it, wrap it with `PixmapMut::from_bytes`, `World::render(id, &mut pm, &mut fonts)` in layer-local px (`screen - rect.origin`), then `present(rect, &buf)`. If any `present` reports the layer was hidden before, call `bring_to_top` on every visible layer in ascending `LayerId::z()`. Every layer absent from `layers` or not visible is hidden. `stage::LayerStack::present` is this step (the last spec per layer wins; a layer whose window cannot be created is reported once and not retried until the next full release).
4. Effects executed in order; modal ones deferred (§ Reentrancy rules 6).
5. When `!wants_frames()`: kill Anim (`end_fine_timer`), drop all layers and buffers, `TrimMemory`.

First frame of a show: `on_tick`/`on_tray`/`on_menu`/`on_summon` only queue a `ShowRequest` and make `wants_frames()` true. That first frame draws nothing, and neither does the frame in which a show finishes; the world uses it to resolve the show with the data `frame_request` asked for: stage monitor = `frame::monitor_at(monitors, cursor)`; `Availability { has_foreground_window: foreground not minimized/maximized, has_platform: platform::choose_platform(windows, work, actor).is_some() }`; `entrance::available` + `pick`; the platform handed to the entrance; the app category for `app_react` (reminders only, `request.app` only when `behavior.app_reactions`). Requests: `windows` when a window entrance, `WalkRoof` or hide-and-seek can be chosen at this level; then while choosing, landing or hiding.

Mouse and capture: capture belongs to the overlay (its wndproc sets it on `WM_LBUTTONDOWN`, releases it on `WM_LBUTTONUP`, `hide()` releases it). The core never asks for capture. A drag ends on `LeftUp`, on `CaptureLost` while dragging, or on any frame with `left_down == false` while dragging (implicit `LeftUp`: the release happened where no layer saw it). `CaptureLost` with no drag active is ignored (it also follows every normal `LeftUp`). Positions come from `GetMessagePos` (`win::unpack_point`), so events stay exact while the layer moves under the cursor. The per-frame `Interaction` call order is in § Call protocols.

`World::render` takes `&self` (no state change while drawing); the font cache is the only mutable thing passed in.

Effects (`frame::Effect`): `PlaySound(Bloop)` (only if `behavior.sound`), `UpdateTray`, `Balloon`, `SaveMemory` (never in demo; shell calls `world.memory().save_atomic`), `Reschedule`, `TrimMemory`, `OpenConfigFile` (deferred), `ReloadConfig` (shell runs `Config::load_or_create`, balloons on error, then `world.apply_config(cfg, now)`), `SetAutostart(bool)`, `ShowTrayMenu{x,y}` (deferred), `LanOpen{port}`, `LanClose`, `LanSend(line)` (§ LAN packet; never in demo), `Quit`.

## Coordinates & DPI

- The process is Per-Monitor-V2 aware (manifest `PerMonitorV2, PerMonitor` + `SetProcessDpiAwarenessContext`, failure ignored), so every Win32 coordinate is physical px. The core works in physical screen px as `f32`.
- `scale = monitor.dpi / 96 * config.character.scale` (`MonitorInfo::scale`). Art is authored in logical px (Giọt `GIOT_LOGICAL_HEIGHT` = 140) and multiplied by `scale` when drawn; logical constants in `tuning` are multiplied by `scale` where used.
- Actor anchor = feet (bottom-center of the art box). `ActorDirective::feet`, `Body::feet`, `Character::draw(feet)` all use it.
- Stage monitor = the cursor's monitor when a show starts (`frame::monitor_at`); when the feet cross into another monitor (a drag or a walking motion), the world switches monitor and scale on the next frame using `FrameInput.monitors`. Physics keeps a thrown or falling Giọt inside the stage monitor's work area, so a throw splats on that monitor's edge even where another monitor continues (accepted).
- Work area = `MonitorInfo::work` (`rcWork`); taskbar side = `MonitorInfo::taskbar` (work-area gap, else the auto-hide taskbar's `ABM_GETTASKBARPOS` edge, else Bottom). `rise_taskbar`/`sit_taskbar` and the garden pot use that side, so vertical, top and auto-hide taskbars work; the two taskbar entrances stand with gravity pointing into the taskbar, so Giọt is upside down on a top taskbar and sideways on a side one (only a bottom taskbar gives an upright Giọt).
- Entrances set `clip_in` = the work area so no pixel spills onto a neighbor monitor or over the taskbar, except `sit_taskbar`, which clips to the monitor rect so the legs dangle over the taskbar; hide-and-seek behind a window sets `clip_out` = that window's frame. The actor's draw (`show/actor.rs`) converts both to layer px and calls `render::clip_layer` after drawing.
- Garden pot: sits on the work-area edge next to the taskbar. `near_clock` = clock end (Bottom/Top taskbar -> right end; Left/Right taskbar -> bottom end); `far_from_clock` = opposite end. Its layer rect is `render::garden::bounds(base, scale)` (butterfly margin included); Giọt waters from `render::garden::watering_spot_on(base, scale, left)` on the side facing the work-area interior (`watering_spot` = the left spot). The Thùng Rác prop (chapter 2) stands in the work-area bottom corner opposite the pot.
- Bubble stays inside the work area (`bubble::place` flips above/below/left/right).

## Layer lifecycle & memory release

- `LayerId` declaration order is the z order, bottom first: `Garden` < `Prop` < `Cast` < `Visitor` < `Giot` < `Postcard` < `Bubble`. At most one window each, created lazily on the first visible spec, hidden (`SW_HIDE`, capture released) when absent from a frame. All are TOPMOST, so their relative order is fixed by the re-stack in § Frame contract step 3 whenever one appears.
- Layer rect per frame: actors per § Call protocols, Stage and layers (hit regions, anchors and art box with `logical_margin`, particle and prop bounds, name tag); garden `render::garden::bounds`; bubble `Placement::rect`. The DIB is grow-only with sizes rounded up to `overlay::DIB_QUANTUM_PX` (64) while shown and is freed on hide; `UpdateLayeredWindow` uses `psize` = the rect size. The per-layer RGBA buffer is grow-only the same way. Frames are drawn every tick, never pre-rendered.
- Everything hidden: kill Anim, destroy all `LayerWindow`s, drop buffers, `Fonts::release()` (`LayerStack::release_all`), put the code-drawn Giọt back into the world so PNG skin frames are freed (the shell reloads the configured skin before the next show's first frame), `win::trim_working_set()`. Mouse events are buffered only while Anim runs (at most 256, oldest dropped) and cleared on release, so a torn-down layer's `CaptureLost` never reaches the next show. Also trimmed once at the end of startup. Targets: ~0% CPU idle, working set < 15 MB idle, release exe < 3 MB.
- Tray: one `HICON` alive at a time (destroy the previous after `NIM_MODIFY`).
- A fading cast member (`dissolve`) or garden butterfly allocates one scratch pixmap per frame while it fades, the only way to fade overlapping parts as one shape (accepted; nothing at full opacity).

## Character & expression model

- `Character` (character/mod.rs): `id`, `logical_size`, `logical_margin`, `draw(pm, feet, &DrawParams)`, `hit_regions(feet, &DrawParams)`, `anchors(feet, &DrawParams) -> BodyAnchors` (head top, eyes, hand, cup, neck, head width, rotation; pure geometry consistent with `draw`). Implemented by `GiotCharacter`, `TraSua`, `CucDa`, `MayMe`, `PngSkin`; the visitor is `GiotCharacter` with `tint = visitor_tint(nick)`. Accessories, bubbles (tail at `head_top`), particles, the rope grip and the hide-and-seek peek attach to `BodyAnchors`; entrances reach them through `EntranceCtx::body`.
- `HitRegions`: `head` and `body` always; `cup` only while the cup is in hand (`held` `None`/`Cup`) and hands are `Auto`; `hand` only while a hand is raised (`Pose::HighFive`, `Pose::Wave`, hide-and-seek beckon) and is the high-five touch target. Hit priority cup > hand > head > body.
- Expression pipeline: `emotion::expression(state, mood, mono_ms, level)` -> entrance/activity `directive.expr` overrides -> scene step `expr` overrides for the speaker -> `expression::params(e)` -> drawn by the character (face via `face::draw_face`, particle via `render::particles`). Priority inside `emotion::expression` (§ Hệ cảm xúc): event reaction (within `REACTION_HOLD_MS`) > sulk > withered (dry) > sleepy > joy level. Mood -> default expression: happy -> `Happy` (`Elated` at joy >= `JOY_ELATED`), neutral -> `Neutral`, sad -> `Sad`, sulky -> `Sulky`, sleepy -> `Sleepy`, dry -> `Withered`.
- Expression parameter guide (§ Biểu cảm; exact numbers are in `character/expression.rs`): `Happy` round eyes + smile; `Elated` star eyes + grin + sparkle; `Blissful` ^^ + cat mouth + heart (petted, eyes shut tight); `Laughing` ^^ + grin; `Shy` ^^ + hands `CoverFace` + blush 1; `Curious` round + raised brows + tilt + small "o"; `Pleading` teary + worried brows + hands `Clasped`; `Sulky` glance + pout + puffed cheeks + `turn` 0.5 + anger mark; `Jealous` glance + pout + furrowed (angry) brows, no turn; `Sad` worried brows + frown + `squash` ~0.85 (deflated); `Panicked` wide + wobbly + tremble + sweat; `Startled` wide + "o" + raised; `Dizzy` swirl + wobbly + stars; `Sleepy` half-lidded + Zzz; `Sleeping` closed + Zzz; `Withered` half-lidded + flat + low saturation and gloss + `squash` ~0.9; `Moved` teary + wobbly smile + tear + blush; `Determined` round + angry brows + flat; `Smug` glance + cat mouth + sparkle; `Neutral` round + small smile; `Yawning` half-lidded + `Mouth::Yawn`.
- Particles (`Particle`): heart, sweat, Zzz, anger, sparkle, tear, stars. Scene-scale effects are props (`Prop::Rain`, `Vapor`, `Splash`); Mây Mẹ's rain over the pot is `PotView::rain`. One-shot bursts (hearts on a drink) come from `EntranceEvent::Burst`.
- Always alive (owned by the show/stage, drawn by the character): random blink every `BLINK_MIN_MS..BLINK_MAX_MS` (`DrawParams::blink`), breathing bob from `t`, pupils toward the cursor (`look`), squash & stretch on jumps and landings (physics/directive `squash`), ease-out-back when popping out (`anim::ease_out_back`).
- Plumpness (`emotion::plumpness`, `PLUMPNESS_MIN..=1`) shrinks, pales and droops Giọt; it is computed from today's cups vs expected progress (expected is 0 on a day off, so no pace is owed then), so every morning starts at 1.0. Giọt never disappears.
- Accessories: `seasonal::worn(memory.accessories, flags, crown_today)` -> `DrawParams::accessories`; each character draws them at its `BodyAnchors`. Visitor wears the packet's accessory.
- Held props (`HeldProp`): for Giọt cup by default (`held: None` = cup), watering can, fruit, seed; clicking the cup region = drink. Cast members: `held: None` = empty hands, a cup only with `Some(HeldProp::Cup)`, and clicking a cast member never counts a drink.
- Transform (`DrawParams`, `ActorDirective`): `flip_x` mirrors the body around the vertical axis through the feet, then `rotation` turns it clockwise on screen (tiny-skia, y down) around the feet. `Character::anchors`/`hit_regions` already include both; `EntranceCtx::body` returns unflipped, unrotated anchors and the entrance applies its own flip and rotation.
- `DrawParams::dissolve` 0 whole .. 1 gone: Cục Đá melts (slump, puddle, gone after 0.85); Trà Sữa and Mây Mẹ fade out as one shape (usable as an exit fade, so never set it by accident on them); Giọt shrinks and fades.
- `ExpressionParams::turn`: Giọt seats its turned face with `face::turn_offset`; cast rigs slide and narrow the face themselves (`Rig::face`) and draw it with `turn = 0` (`cast::face_params`), so no face is turned twice.
- Cast defaults: Trà Sữa `Smug`, Cục Đá `Neutral` (deadpan), Mây Mẹ `Blissful`; all accept every `Expression`.
- PNG skin: `character::load(skin, skins_dir)` (reads files: the shell calls it); `PngSkin::draw` picks `peek|idle|talk|happy|pout|leave` frames at the manifest fps through `skin_state(pose, expr, p.talking, p.leaving)`, the expression read back from `DrawParams::expr`. Load failure logs and falls back to code-drawn Giọt.

## Entrance contract

- Lifecycle: `create(id, ctx, rng)` -> `update(ctx, dt)` every frame returns an `ActorDirective` -> phases `Enter` (move into view, <= 1.5 s) -> `Peek` (the entrance's signature tease, <= 2.5 s; doze is the one exception, up to 6.9 s, so its Zzz can be noticed and clicked) -> `Talk` (`bubble_anchor = Some`, actor still enough to read; no timeout inside the entrance) -> `React` after a `Reaction` (`bubble_anchor` may stay `Some` so the reaction line follows the head; when it is `None` the show anchors the line at the head itself; length `entrance::react_len`, one table for every entrance) -> `Exit` (<= 1.2 s) -> `Done` (show drops it).
- Reactions: the show sends exactly one of `TalkDone | Drank | Later | Ignored` to end Talk. `Clicked(region)`, `HandTouched` may arrive any time. `Leave` jumps to Exit. `Grabbed` ends the entrance: the show takes the actor over with `physics::Body` and never calls the entrance again.
- Events (`ActorDirective::events`, this frame only): `Say { ctx, style }` (transient bubble without buttons: doze's Zzz thought bubble, the `wake` line, ride lines), `Emotion(EmotionEvent)`, `Burst(Particle)` (every entrance bursts `Heart` when React starts after `Drank`), `HandOffToPhysics { vel }` (the entrance ends; window_ride's fall uses zero velocity, its fling the window's), `Outcome(HideOutcome)`. `bubble_anchor: None` during Talk hides the pending bubble without losing it (shy retreat); its typewriter and ignore timer pause.
- After a grab or a hand-off: drag/throw/fall run in the show (`physics::Body::step`, landing on windows from level 3 via `Feature::WindowPlay` + `platform::landing`, `drop_high` puddle, wall splat). Once `Rested`, the show holds Giọt where it landed (`ActorDirective::at`) and the pending question bubble returns; when it is answered or ignored, or when there was none, `activity::create_at(ActivityKind::Leave, ctx, rng, rested_feet)` takes Giọt off screen (`create(Leave, ..)` has no position and ends unseen).
- `EntranceCtx`: monitor (taskbar side inside), scale, actor box, cursor, now, mono_ms, level, foreground, windows (empty unless requested), tracked re-read, `platform` (chosen by the show; window_ride and `WalkRoof`), `garden: Option<GardenSpot { pot, stand }>` (watering position from `render::garden::watering_spot`), `body` (anchors for a pose at a feet point; tests pass `BodyAnchors::approx`).
- Directives are pure functions of state + `ctx` (no clock reads; use `dt`, `ctx.mono_ms`, `ctx.now`). `request.windows = true` only while choosing a platform, landing or hiding; `request.track = Some(key)` while riding or hiding behind a window, and the next frame's `ctx.tracked` carries the re-read.
- Standing on a window top is one pure schedule, `platform::top_stand(t, span, base, seed, scale) -> TopStand { x, home, pose, flip_x }`, shared by every path that stays there: window_ride (Peek and Talk, `t` = seconds since landing), `WalkRoof` (its walk and rest steps are one cycle) and a body resting on a window after physics (`Phys::stand_t`, restarted at `Rested`, windows re-read each frame). A cycle (`TOP_CYCLE_S`) walks out, sits swinging, walks back to `base`, then rests sitting or, with `TOP_LIE_CHANCE`, lying on the belly; direction and speed are drawn per cycle from the seed, and the walk turns at the ends of `Ride::span` (the window top inside the work area). Window-follow, sway and the "kéo quá mạnh" fling hold on every path because the walk is an offset from the window's left edge (window_ride, `WalkRoof`); a body resting after physics tracks the window with a `Ride` (`Phys::ride`, reset at `Rested`), moves its feet x with the window, sways, and is handed back to the air when flung. While walking the question bubble stays anchored over `home` (the cycle's base), never over the moving head, so its buttons hold still.
- Availability (`entrance::available`): unlocked by `EntranceId::min_level` (L1 `peek_side`, `shy`; L2 + `rise_taskbar`, `wave_corner`, `sit_taskbar`, `doze`; L3 + `hang_rope`, `parachute`, `window_edge`, `window_ride`), allowed by `config.character.entrances`, and preconditions: `doze` only `DOZE_START <= now < DOZE_END`; `window_edge` needs `has_foreground_window`; `window_ride` needs `has_platform`. Unavailable -> another entrance (§ Cửa sổ là sân chơi). When the config allows none of the entrances available right now (e.g. `["window_ride"]` at level 1), the config is set aside and every unlocked, eligible entrance stays in the pick, so the reminder still appears.
- Pick: weighted random over available, never the last used unless it is the only option. Suggested weights: peek_side 3, rise_taskbar 3, wave_corner 2, sit_taskbar 2, hang_rope 2, parachute 2, shy 2, window_edge 2, window_ride 3, doze 5 (it is only available 90 minutes a day).
- Adding an entrance: new file + `EntranceId` variant + `min_level` arm + registry arm + weight. Existing entrances are untouched.
- Activities (`activity.rs`) and `HideSeek` implement the same trait. Only `Stretch` has a Talk phase (the show runs the `stretch` bubble and ends Talk with a reaction); `HighFiveOffer` emits its lines as `Say` events and times its own 5 s window, because Talk may hold no timeout; most ambient moments are silent or murmur one `ambient` line. Ambient activities end within `AMBIENT_MAX_MS`. Motion scripts use `anim` for easing.

## Show/director/scene contract

Director (pure) decides a `ShowRequest`; a `Show` resolves it on its first frame and runs it frame by frame; scenes are run by `SceneRun`. The rules below are product behavior, and § Call protocols is the call sequence for them.

Reminder (§ Lịch nhắc, § Tương tác):
1. `scheduler` returns `Remind(info)`. Opening content, first match wins: trip day -> postcard (below) > story chapter due (`Story::next_to_tell`; replaces the regular line) > anniversary scene (`relationship::anniversary_due`; `anniversary_<days>` once chapter 3 is told, else Giọt's own `anniversary_<days>_solo`) > level-up scene (`level_up_<n>` when `level > level_celebrated`) > opener from the persisted day flags, once per day (`today.absent_workdays >= ABSENT_WORKDAYS_MIN` -> `absent_days`, played as two beats: the fixed `absent_worry` line, then a random `absent_days` line with `Elated` and a hop; else `today.after_weekend` at L3+ -> `monday`; either sets `today.opener_shown`), or `welcome_back` (`info.welcome_back`) > `recall_ignored` opener (`emotion.ignored_last_time`, L2+) > `morning_ask` scene (first reminder of the day) > Trà Sữa / Cục Đá scene (`CAST_CHANCE`, rate limits, `side_characters`) > LAN visit (`VISITS_PER_DAY`) > quiz (L2+, `QUIZ_CHANCE`, `QUIZ_PER_DAY`) > regular `remind` line (or `remind_nag` when `info.nag > 0`, `app_react` with `APP_REACT_CHANCE` when the first frame found a category, `ride` for window_ride), optionally preceded by a `recall_*` line (`RECALL_CHANCE`) or followed by `team`/`team_nudge` (`TEAM_LINE_CHANCE`). `info.last_of_shift` -> `end_of_day` line + garden pot; `last_of_shift` marks the day's goodbye: the first reminder shown once `scheduler::is_last_of_shift` holds, at most one per day (nags and Later returns after it are unflagged); with the maximum jitter it can come up to about `interval + jitter` (50 min by default) before `end`.
2. Buttons: [Uống rồi!] [Lát nữa], plus from L2 (`Feature::JokeButton`) with `THIRD_BUTTON_CHANCE` a joke button [Trà sữa tính hông?] -> `tea_joke`, jealous, cup NOT counted. Clicking the cup = drink; right-click on Giọt = later. A scene launched by a reminder that ended without a `drink`/`later` effect gets a final `remind` bubble with the two standard buttons.
3. Ignore: no interaction for `ignore_timeout_seconds` after a waiting bubble is fully typed (question bubbles and click-to-advance bubbles alike) -> `ignored` line, sulk (L2+), exit, `on_ignored` (nag after `nag_retry_minutes`, at most `max_nags`, then silence until the next cycle; never spam).
4. Drink (any path: button, cup, menu, scene effect): `Memory::record_drink` (affection `Cup`, `GoalDay` + crown on the goal cup) -> `EmotionEvent::Drank` (make-up scene if it ended a sulk) -> `on_drink` -> `drank`/`goal_reached` line, jump + hearts (`Burst(Heart)`) -> from L2 with `HIGH_FIVE_CHANCE`, `HighFiveOffer` before leaving -> exit -> if garden enabled: `WaterAfterDrink` (Giọt pops up beside the pot, waters it, sparkle, `GARDEN_WATER_SHOW_MS`; the pot draws the growth from before the cup and eases to the new value over `GARDEN_GROWTH_EASE_S` once the sparkle starts, `DrinkResult.watered_from` carries the old value) -> harvest scene when `ready_to_harvest`. `SaveMemory`, `UpdateTray`. A drink (any path) while `scheduler::is_last_of_shift(cfg, now)` holds and `today.end_of_day_done` is false is the shift's last appearance (`on_drink` schedules nothing more today): its show ends with the `end_of_day` line + garden pot and sets `end_of_day_done`, as the flagged goodbye does.
5. Later: `later` line (`{ly}` = `nag_retry_minutes`), from L2 with `HIGH_FIVE_CHANCE` a `HighFiveOffer`, exit, `on_later`.

Schedule rules (decided in scheduler.rs):
- An absence that began before today's shift start is an arrival, not a return: the first reminder waits `RETURN_GREET_DELAY_*` but `welcome_back` stays false, so `morning_ask` can open the day.
- Two prompts are never closer than `nag_retry_minutes`: a sitting alert waits that long after the last reminder and pushes the pending reminder to at least `now + nag_retry_minutes`, never out of its day; when the push would leave the day (usually the goodbye), the stretch waits instead, so a stretch due in the last `nag_retry_minutes` of the shift is dropped for that day.
- Accepted gaps, no goodbye that day: the last ignored nag lands just past the threshold (silence wins); the tick decides just before the threshold and `on_shown` lands just after it; fullscreen, away, pause, Later or a late welcome-back push the goodbye past `end`. A mid-day change of `end`/`interval` can add or drop a goodbye (it is derived from `last_remind` under the current config).
- `recompute` restarts the sitting-alert streak, config reload included; `pause_rest_of_day` lasts until the next local midnight (a clock set back a whole day while paused stretches it).

Trip day (`Story::is_trip_day`, chapter 7's `day_mode = trip`; chapter 7: Giọt is away all day):
- Reminder: `Postcard` layer (card with one `postcard` line handwritten, `PostcardSpec`) + a button-only bubble (`BubbleSpec` with empty text, [Uống rồi!] [Lát nữa], `speaker_box` = the card). Drink: `record_drink` as usual, then Cục Đá hops in beside the shown pot, says an `ice_keeper` line and waters it, and leaves. Later: the card hides, `on_later`. Ignored: the card hides, `on_ignored`, no emotion event (Giọt is not there).
- Summon and GardenView: the pot + Cục Đá with an `ice_keeper` line, plus the card on Summon. With `[garden] enabled = false` `Show::show_pot` is a no-op everywhere (Summon, scenes, trip day, goodbye), the `garden_droop` line is skipped, `MenuState.garden` drops the "Vườn của Giọt" item and `MenuCmd::Garden` is ignored.
- Suppressed for the day: ambient moments, hide-and-seek, quiz, LAN visits, cast scenes, sitting alert, every other chapter; anniversary and level-up scenes wait for the next day. Cups, growth and affection count normally.
- `story_7` itself (the telling that starts the trip) is in trip mode from its first step: its drink effect takes the trip-day drink path above, although `trip_day` is only set by `mark_told` when the scene finishes.

Other shows: Summon (tray left click: `summon` line with progress, pot shown, hides after `SUMMON_IDLE_HIDE_MS` without interaction), GardenView (menu, only while the garden is on), SittingAlert (`Stretch` activity + `stretch` line), Ambient (L3+, `ambient::due` + `pick`; L2 only gets the high five through rule 4/5; as an ambient moment `WaterGarden` waters silently, its `garden_water` line belongs to the post-drink watering), HideSeek (`Memory::record_hide` on its `Outcome`; a game can end with no `Outcome` (grab while hiding, Leave before the result) and then records nothing, and after its outcome a game on a window top can end with `HandOffToPhysics`, handled like window_ride's fall), Demo. `cuc_da_visit` may also start at an ambient slot (ambient is L3+; same eligibility as inside a reminder: June-August, `CUC_DA_MIN_DAYS_APART`, `side_characters`, `CAST_CHANCE`): it counts as one ambient moment and runs to completion like HideSeek, since `AMBIENT_MAX_MS` bounds `AmbientKind::Activity` only. While a show is on screen, interactions produce transient reaction bubbles (no buttons) and the pending question bubble returns afterwards. Pet/poke/drag/throw/shake/high-five map to `EmotionEvent`s and the matching ctx (throw: `throw_scared` below L3, `throw_fun` from L3); any high five sets `cast.met_cursor`.

Replay ("Kể chuyện lại", `ShowRequest::Story { replay: true }`): purely visual. No `Memory` field changes: no `mark_told`, rewards, `set_title`, feeling, cups (drink/later effects only close the scene), garden (`plant_seed`, `water`, `harvest` animate without touching `GardenState`), affection or used-line marks. A pure test checks that replaying every chapter leaves `Memory` equal to its clone.

Show rules (decided in `show/`):
- Goodbye (`last_of_shift`): a drink while `is_last_of_shift` holds and `end_of_day_done` is false, or an ignored flagged reminder; never on Later. With the garden on, the goodbye rides the watering (`WaterGarden` says `end_of_day` instead of `garden_water`); with it off, `Celebrate` plays with the `end_of_day` line. Both set `end_of_day_done`.
- High five after an answer: Giọt offers it where she stands when her directive is upright and unclipped; a rotated or clipped entrance exits first and `HighFiveOffer` pops up on its own.
- `make_up`: after a drink the whole scene plays while Giọt stays in Talk, then React; on a pet one `make_up` line and a jump. At most once per appearance.
- A speaker that leaves the stage (exit, Leave) keeps its bubble at the last anchor until it is read; a shy retreat and Giọt in the air still pause it.
- A Giọt that landed outside a talking script leaves with `activity::create_at(Leave)` once `Rested`.
- Safety caps: a show ends after 5 min whatever happens; the reaction task stops waiting for a line that never found an anchor after 8 s; a transient line whose speaker never became visible is dropped after 3 s; `activity::max_duration_ms` sends `Leave`.

Scene runner: each step's `speaker` is the subject. An actor not on stage enters on its first step (Trà Sữa slides in from a side, Cục Đá hops in, Mây Mẹ floats down above Giọt, the visitor peeks in on the side opposite Giọt, Giọt uses a level-appropriate entrance). `skip_if` is checked on arrival. Text comes from `text` or a line drawn for `(speaker, ctx)`. With choices the bubble waits for a button. Without choices, `advance = "timed"` moves on at `Typewriter::read_deadline_ms` (silent steps: `hold_ms`, else the action's default) and `advance = "click"` waits for a click on the bubble after typing (a click while typing completes the text). `next` absent = following step (a `next` may point backward, e.g. story_0's [Quay lại]); `end`, or running past the last step, finishes the scene; `SceneRun::advance(None)` on a step with buttons follows that step's own `next`. Completion side effects (`Story::mark_told`, `celebrate_anniversary`, `celebrate_level`) happen only when the scene finishes; a show that ends mid-scene (ignore timeout, Leave, quit) leaves the chapter queued and the milestone pending, and it is told from the start next time.

Scene actions (closed; subject = step speaker; default hold for silent steps in brackets): `none`; `enter`; `exit` (cast leave their own way: Cục Đá melts into vapor, Mây Mẹ drifts up) [1.2 s]; `jump` [0.8 s]; `cry` (tears, `Moved`) [1.5 s]; `hug` (hug the other actor or the cursor) [1.2 s]; `high_five` (with the other actor, or the cursor when there is none; "Bép!"; sets `cast.met_cursor` with the cursor) [1 s]; `chase` (one lap around the work-area edge, feet on the edge: up the wall, upside down along the top, down the other wall and back; the other actor runs the same lap ahead of Giọt, both end where they started) [6 s]; `pant` [1 s]; `melt` (Cục Đá `dissolve` 0 -> `MELT_DISSOLVE` 0.8 and stays there until the exit continues from it) [3 s]; `rain` (sparkly rain over the pot; pot shown) [2.5 s]; `show_garden` / `hide_garden` [0.5 s]; `water` (water the pot, sparkle, growth unchanged in scenes) [2 s]; `plant_seed` (new seed in the pot; after a `harvest` the pot keeps drawing the ripe plant until this step) [1.5 s]; `harvest` (pick fruit, show it off, into the basket; applies `GardenState::harvest`) [2.5 s]; `gift` (sparkle reveal of the scene's own reward: its chapter's `rewards` or its anniversary's `gift`; unlocks + wears it) [2 s]; `show_postcard` / `hide_postcard` [0.5 s]; `explore` (walk along the work-area bottom toward the far corner, where the Thùng Rác `Prop::TrashBin` appears on `LayerId::Prop` and stays until the scene ends) [3 s]; `tremble` [1.5 s]; `look_around` [1.5 s]; `wave` [1 s]; `sit` [1 s]; `sleep` [1.5 s]; `stretch` [2 s]; `clap` [1 s].

Choice effects: `drink`, `later`, `tea_chosen` (jealous, not counted), `{ set_title = "<pronoun>" }` (stores `{ten}`), `{ feeling = "great|okay|tired" }` (stores today's feeling; replies use `morning_reply` filtered by it).

Required scenes (`Scenes::missing_required`): every id in `scene::REQUIRED_SCENES` (`tra_sua_visit`, `cuc_da_visit`, `make_up`, `morning_ask`, `harvest`, `visit`, `level_up_2`, `level_up_3`, `level_up_4`), `story_0`..`story_8` (from story.toml), `anniversary_7`, `anniversary_30`, `anniversary_100`, `anniversary_365` and their `_solo` twins (from `tuning::ANNIVERSARIES`).

Scene content rules: `tra_sua_visit` (L2+, <= 1 per `TRA_SUA_MIN_DAYS_APART`, inside a reminder, Trà Sữa appears before Giọt; example in assets). `cuc_da_visit` (June-August, L2+, ~weekly, inside a reminder or ambient moment: sits beside Giọt, nudges with a `remind` line, melts, says an `ice_leave` line, stays melted through Giọt's reply, then says the literal "Đi đây." and vanishes in vapor). `anniversary_<n>`: special scene that only plays once chapter `MAY_ME_FIRST_CHAPTER` (3) is told: Mây Mẹ floats above, rains on the pot, thanks `{ten}`, one `gift` step, drifts away; Giọt calls her "Mẹ" and she calls Giọt "con". `anniversary_<n>_solo`: the same milestone before chapter 3 is told, Giọt alone (cast `giot`, literal text, no `rain`, 2-4 bubbles, one `gift` step, the same closing [Uống rồi!] [Lát nữa] step), so Mây Mẹ never appears before her own chapter; `Anniversary::scene_for` picks between the two from `Core::may_me_introduced`. `level_up_<n>`: celebration per level (`level_up_3` says "Từ giờ mình là bạn thân rồi ha!"). `make_up`: reconciliation (example in assets). Level-up and anniversary scenes end with their own [Uống rồi!] [Lát nữa] step, so no fallback remind bubble follows them; `cuc_da_visit`, `morning_ask`, `visit` and `harvest` end without buttons; the `gift` step's subject is Giọt in every anniversary scene. `morning_ask`: `morning_ask` line + [Tuyệt!] [Bình thường] [Mệt quá] with `feeling` effects, then a `morning_reply` step. `harvest`: `harvest` + `plant_seed` actions, `garden_harvest` then `plant_intro` lines. `visit`: `visit_greet` (Giọt), `visit` (visitor), `high_five`, `visit_bye`, visitor exits. Story scenes have `advance = "click"`, 3-6 bubbles each, and follow § Câu chuyện chapter by chapter: `story_0` asks the title over two bubbles because a bubble holds at most 3 buttons: [Bạn] [Cậu] [Gọi kiểu khác], then [Sếp] [Đại ca] [Quay lại] (back to the first step, a backward `next` the runner follows) (`set_title` "bạn"/"cậu"/"sếp"/"đại ca", `skip_if = "title_set"`) then `plant_seed` with the line about planting a tree together; `story_2` uses `explore` (the Thùng Rác appears), `tremble`, and the first `high_five` with Con Trỏ (subject giot, no other actor = cursor); `story_3` stars Mây Mẹ and tells the water cycle as a fairy tale (cloud, rain, river, water plant, glass); `story_4` one `gift` (its reward is `water_star`); `story_5` choices [Không quên Giọt đâu!] [Hứa luôn!] then `cry`; `story_6` asks "Nếu tui đi vài bữa, {ten} có tự nhớ uống nước hông?" with answer buttons; `story_7` is Cục Đá alone (cast `cuc_da`, no Giọt) announcing the trip and `show_postcard`; `story_8` Giọt returns, one `gift` (reward `seashell`), says the "Biển đẹp lắm, nhưng ở đây có {ten}." line.

Scene placeholders (`scene::literal_vars`, literal `text` only; ctx-drawn lines follow § Data schemas): `{ten}` always; `{ly}`/`{muc_tieu}` = own cups today / goal; `{so_ngay}` = days since first meeting; the `visit` scene allows `{nick}` and forbids `{ly}`/`{muc_tieu}` (the visitor's numbers come from its `visit` lines).

Demo modes (`demo.rs`; no mutex, no memory/config writes, no socket): `--demo` every entrance in `EntranceId::ALL` order, `DEMO_GAP_S` (5 s) after the previous one ends; `--demo <id>`; `--demo-story` every chapter in order (as replays); `--demo-level <1-4>` forces level for a summon-like show; `--demo-mood <name>` takes a `Mood` name (resolved like a live mood) or any `Expression` name (shown as-is); `--demo-garden` grows one plant from seed to fruit (2 s per stage), then plays the `harvest` scene, after which the pot shows a fresh seed; `--demo-cast <tra_sua|cuc_da|may_me|con_tro>` plays that cast scene (`con_tro` = `HighFiveOffer`, `may_me` = `anniversary_7`, the one normal-play-forbidden show demo modes may still run before chapter 3); `--demo-hide`; `--demo-lan` uses `lan::demo_neighbors` without a socket: the `visit` scene, then a reminder question followed by a `team` line, and the room submenu. One flag per run; names match case-insensitively with `-` accepted for `_`; a missing, unknown or extra argument is an error (`parse_args` -> log + balloon, then `fallback`). Every demo show has replay semantics: no `Memory` field is written, lines are picked from a scratch copy of the used lines, and `SaveMemory`, `SetAutostart`, `LanOpen` and `LanSend` are dropped by the shell as well. The config and memory files are read without being created, recovered or moved; the log is written only when the data folder already exists. After the last demo show the app stays in the tray until Thoát.

## Call protocols

For each module: what `World`, the director, `Show`, `Stage` and `app` call, in which order, and what they never do. What Giọt does is § Show/director/scene contract; this section is the call sequence that produces it. Notation: `now` = one `win::SystemClock` read per event; `today` = `now.date`; `level` = `relationship::level_for(memory.profile.affection)` (demo: the forced level); `sched` = `memory.scheduler`; replay = `ShowRequest::Story { replay: true }`, which calls none of the writers below (§ Show/director/scene contract, Replay).

### Day step (every handler that receives `now`)

Once per handler, before anything else (`on_tick`, `on_clock_jump`, `on_tray`, `on_menu`, `on_summon`, `apply_config`, the first frame of a show):
1. `memory.roll_day(today, &cfg.schedule)` (idempotent per day).
2. On the first call of a new day: `memory.garden.new_day(today, memory.previous_workday(today, &cfg.schedule))` only when `scheduler::is_work_day(&cfg.schedule, today)` (weekends and `skip_dates` never droop the plant); re-plan ambient moments (below).
3. `story.refresh(&mut memory.story, StoryInput { total_cups: memory.cups.total, level, today, is_workday })`; call it again after every drink or affection gain.

`memory.touch(today)` runs when an appearance actually shows (its first visible frame), always after `roll_day`; `record_drink` likewise only after `roll_day(now.date)`.

### Scheduler (`sched`)

- `recompute(&cfg.schedule, now, rng)` in `on_clock_jump` (startup, `WM_TIMECHANGE`, Resume, SessionUnlock, Wake) and in `apply_config`, then `Effect::Reschedule`. Nowhere else: it also restarts the sitting-alert streak. Skipping it on unlock loses the welcome-back.
- `tick(&cfg.schedule, &cfg.behavior, &input, rng)` once per Tick, `TickInput.showing = world.wants_frames()`. `Remind(info)` -> the director builds `ShowRequest::Reminder(info)` (nothing written yet); `SittingAlert` -> `ShowRequest::SittingAlert` (the scheduler already moved the pending reminder; no callback).
- `on_shown(now)` on the first frame of a reminder show, when it resolves and appears; `next_remind` stays `None` until the answer. Without it the next tick fires `Remind` again.
- Exactly one answer per shown reminder: `on_drink(&cfg.schedule, now, rng)`, `on_later(&cfg.behavior, now)` or `on_ignored(&cfg.schedule, &cfg.behavior, now, rng)`. A reminder that ends unanswered (Leave, pause, quit, a scene abandoned mid-way) gets none; the next `tick` starts a fresh cycle from that moment, so a reminder never repeats back to back.
- `on_drink` also for every drink outside a reminder (menu, cup click in any show): a cup always restarts the cycle.
- Menu pauses: `pause_for(now, 60)` / `pause_rest_of_day(&cfg.schedule, now)`; a reminder on screen gets `Reaction::Leave` and no answer callback.
- Readers: `can_interrupt(&cfg.schedule, &cfg.behavior, &input)` (ambient gate), `timer_plan(&cfg.schedule, now, demo_running)` (= `World::timer_plan`), `next_remind_time()` and `is_paused(now)` (tooltip), `scheduler::is_last_of_shift(&cfg.schedule, now)` (drink goodbye, § Show/director/scene contract rule 4), `work_phase` (tray "z", LAN).
- After any state change: `Reschedule` when the timer plan can change, `UpdateTray`, `SaveMemory`.

### Emotion (`memory.emotion`)

- `drift(minutes)` with the minutes since the previous drift, every Tick and every `on_clock_jump`; World keeps that instant (transient, `now` at startup; a negative gap after a clock jump drifts 0). `emotion.rs` keeps no timestamp.
- `begin_show()` once per appearance, on its first frame.
- Read `ignored_last_time` and `is_sulking(now)` when choosing the opener, before any `apply` of that appearance: `Drank`, `Later` and a make-up clear `ignored_last_time`.
- `apply(event, now, mono_ms, level)` per the table below. `ApplyOutcome.made_up` -> the `make_up` scene plays in this appearance (after the `drank` line on a reminder drink, right away on a pet, before the celebration when `ShowRequest::Celebrate { made_up }` carries it, in place of the `drank` line on a cup click or a menu drink while another show runs), at most once per appearance.
- Per frame: `plumpness(memory.cups.today, memory.cups.goal, expected_progress(&cfg.schedule, now.time))`, `energy(now, emotion.boost_until)`, `mood(&emotion, plumpness, energy, now)`, `expression(&emotion, mood, mono_ms, level)`; then `directive.expr` and the scene step's `expr` override it. `recent` is stored only for events that have a reaction face (`emotion::reaction_expression` is the table), so `Later` never wipes a running reaction; a `sulk_until`/`boost_until` further ahead than its own duration is treated as expired; `joy_delta` is the delta after clamping.

| Source | `EmotionEvent` | Line / effect |
|---|---|---|
| any counted drink | `Drank` | `drank` / `goal_reached` |
| [Lát nữa], right click on Giọt while a question waits | `Later` | `later` |
| ignore timeout | `Ignored` | `ignored` |
| `Gesture::Petted` | `Pet`, plus `memory.record_pet()` | `pet` |
| `Gesture::PetTooLong` | `PetTooLong` | `pet_too_long` |
| `Gesture::Poke` | `Poked`, plus `body.impulse_squash` jiggle | `poke` |
| `Gesture::PokeSulk` | `PokeSulk` from L2; `Poked` below (interaction emits it at L1 too) | `poke_sulk` from L2, `poke` below |
| `Gesture::PokeSplit` | `PokeSplit` | `poke_split`, `Pose::Split` (forced for `POKE_SPLIT_PLAY_MS`; `phase` runs 0..1 over that window, derived each frame from the window start) |
| `Gesture::DragStart` | `Dragged` | `drag` |
| `Gesture::Release { thrown: true }` | `Thrown` | `throw_scared` below L3, `throw_fun` from L3 |
| `PhysicsEvent::Landed { high: true }` | `DroppedHigh` | `drop_high`, `Prop::Splash` |
| `Landed { high: false }` after a plain drop | `Dropped` | - |
| `Gesture::Shake` | `Shaken` | `shake` |
| `EntranceEvent::Emotion(e)` | `e` as emitted (`FellOffWindow`, `Flung`, `HighFive`, `HighFiveHug`) | the entrance's own `Say` |
| joke button, `tea_chosen` effect | `TeaChosen` | `tea_joke` / scene lines |
| `HideOutcome::Found` / `Timeout` | `HideFound` / `HideTimeout` | `hide_found` / `hide_timeout` |
| scene `gift` step / level-up scene start / `cry` | `Gift` / `LevelUp` / `Moved` | - |

### Memory and relationship

- `Memory::load` at startup: `Fresh`/`Loaded` -> normal; `Corrupt` -> balloon, saves as usual (the bad bytes are in `.bad`); `Unavailable` -> balloon, and the shell skips every `SaveMemory` for the rest of the session (the real file is untouched).
- `record_drink(now, cfg.schedule.daily_goal_cups)` once per counted drink; `goal_reached_now` -> `goal_reached` line; `crown_now` -> the crown through `seasonal::worn`; a level crossed (`level_for` before vs after) makes the level-up scene due at the next appearance.
- `record_pet()` on `Gesture::Petted` (daily cap inside); `record_hide(user_won)` on `EntranceEvent::Outcome` (`Found` = the user won); a game with no outcome records nothing.
- Titles: `set_title` on `ChoiceEffect::SetTitle`; at startup and in `apply_config` a non-empty `cfg.character.user_title` goes through `set_title` (it wins over chapter 0, whose `skip_if = "title_set"` then skips the question). `SceneEnv.title_set` = `!memory.profile.title.is_empty()`.
- `today.feeling = Some(f)` on `ChoiceEffect::Feeling(f)`; `today.morning_asked` when `morning_ask` starts; `today.opener_shown`, `visits`, `quiz_done`, `ambient_done`, `hide_done`, `end_of_day_done` and `cast.tra_sua_last`/`cuc_da_last` (= `Some(today)` when that visit starts) are set by the show that played them; `meet(id)` when a cast member first appears in a scene; `cast.met_cursor = true` on any high five with the cursor.
- Scene completion: `celebrate_level(n)` when `level_up_<n>` finishes; `celebrate_anniversary(days)` + `add_affection(bonus)` when `anniversary_<days>` finishes; `unlock_accessory(gift)` at the `gift` step (idempotent, so an abandoned telling loses nothing).
- Level-up due: `level >= 2 && level > memory.profile.level_celebrated` -> `level_up_<level>` (skipped levels play only the highest). Anniversary due: `relationship::anniversary_due(first_met, today, &memory.anniversaries)`, one per appearance; the scene is `anniversary_<days>` once chapter 3 is told, else `anniversary_<days>_solo` (both complete the same milestone). Features: `relationship::unlocked(Feature::X, level)` for every gated behavior.
- Spoken numbers: `current_streak(&cfg.schedule)`, `days_known(today)`, `previous_workday(today, &cfg.schedule)`, `garden.fruits_total()`.
- `SaveMemory` after every batch of writes (drink, answer, show end, day roll, pause); never in demo.

### Story

- `refresh` per § Day step; `next_to_tell(&memory.story, input)` when choosing the opener; `mark_told(&mut memory.story, id, today)` only when the chapter's scene finishes (never on replay); its returned rewards go through `unlock_accessory` (normally already unlocked at the `gift` step).
- `is_trip_day(&memory.story, today)` switches trip mode; a scene of a `day_mode = trip` chapter is in trip mode from its first step (§ Show/director/scene contract, Trip day).
- `told_titles` -> `MenuState::chapters`.
- Chapter 0 needs no special start: the first startup's `recompute` puts the first reminder 1-2 min after launch (inside the shift), and the queued chapter replaces its line.

### Dialogue and quiz

- Data: `Dialogue::embedded()` + `add_custom(&cfg.lines.custom)` in `World::new`, rebuilt the same way in `apply_config`.
- `Query { speaker, ctx, level: max(level, ctx.min_level()) (a ctx shown below its own level, as in a demo or the trip-day lines at a test level, speaks in that level's register, so a line always exists), mood, time: dialogue::time_slot(&cfg.schedule, now.time), weekday: today.weekday(), season: seasonal::flags(today), feeling: memory.today.feeling, app (first-frame category, `app_react` only), plant (current plant; the new one for `plant_intro`), chapter_told: memory.story.told.last() }`.
- `pick(&query, &mut memory.dialogue, today, rng)`; replay picks from a scratch clone of `memory.dialogue`. `None` -> no line, never a panic (the coverage tests keep it from happening).
- `Vars { ten: memory.profile.title, ly, muc_tieu, so_ngay, nick }` per the ctx table (blank `ten` -> `DEFAULT_TITLE` inside `expand`); `expand(&line.text, &vars)`, then `split_bubbles(&text, BUBBLE_MAX_CHARS)`: one bubble each, buttons on the last. Recalls obey § Data schemas, Recall gating.
- Quiz (L2+, `today.quiz_done < QUIZ_PER_DAY`, `QUIZ_CHANCE`, never on replay or the trip day): `quiz.pick(&memory.quiz, level, rng)`; `quiz_intro` line, the question with its 2 buttons, then `memory.quiz.record_answer(&q.id, q.is_right(choice))` and `today.quiz_done += 1`; `quiz_right` + `clap`, or `quiz_wrong` + the `explain` bubble; the reminder then closes with the standard remind bubble.

### Garden

- `memory.garden.water()` once per counted drink when `cfg.garden.enabled` (non-work days included); `WaterOutcome.ready_to_harvest` -> the `harvest` scene after `WaterAfterDrink`, whose `harvest` action calls `garden.harvest(level, rng)` and feeds the new kind to `plant_intro`.
- `PotView { plant, growth: garden::growth_position(growth), freshness: garden.freshness_level(), t, sparkle, rain, apricot_branch: seasonal::flags(today).tet, butterfly }`; `butterfly` is decided when the pot show starts and stays fixed (the crossing starts at the pot's `t = 0`).
- Pot base, Garden layer rect and watering spot: § Coordinates & DPI; the show passes `GardenSpot { pot, stand }` in `EntranceCtx::garden`.

### Ambient moments and hide-and-seek

- Plan: `ambient::plan_day(&cfg.schedule, today, rng)` at startup and in the day step, then drop slots earlier than `now` (a mid-day restart must not fire a backlog). Not persisted; `today.ambient_done` is.
- Each Tick (not demo, not the trip day): `ambient::due(&mut plan, &AmbientGate { now, last_remind: sched.last_remind, next_remind: sched.next_remind, can_interrupt: sched.can_interrupt(&cfg.schedule, &cfg.behavior, &input), level, enabled: cfg.behavior.ambient_moments, done_today: memory.today.ambient_done })`. `can_interrupt` is false outside `WorkPhase::Working` and while `input.showing`, which keeps a slot slid by the 15-minute rule out of lunch and after-work.
- When due: a `cuc_da_visit` if eligible (§ Show/director/scene contract, Other shows), else `ambient::pick(PickInput { level, hide_done_today: memory.today.hide_done, has_platform: true, garden_enabled: cfg.garden.enabled }, rng)`; `WalkRoof` without a platform on the first frame (and `WaterGarden` without a pot) falls back to `Yawn` inside `activity`. `today.ambient_done += 1` when it shows; HideSeek also sets `today.hide_done`.
- Activities: `activity::create(kind, &ctx, rng)`, or `activity::create_at(kind, &ctx, rng, feet)` when the actor is already on stage (HighFiveOffer or Celebrate after a reminder, `WaterAfterDrink`, Leave after physics). Safety timeout `activity::max_duration_ms(kind)` -> `Reaction::Leave`. As an ambient moment, drop `WaterGarden`'s `Say { ctx: GardenWater }`.
- HideSeek: on its first frame (the request asked for windows) `HideSeek::new(hide_seek::choose_spot(windows, work, actor, rng), random Peek, &ctx)`; it then requests `track` only. Endings: `Outcome` -> `record_hide`; no outcome (grab, Leave) -> nothing; after the outcome, `HandOffToPhysics` from a window top -> physics.

### Entrances

- First frame of a reminder or summon: stage monitor `frame::monitor_at(&input.monitors, input.cursor)`, `scale = monitor.scale(cfg.character.scale)`, `Availability { level, now, has_foreground_window, has_platform }`, `entrance::available(&av, &cfg.character.entrances)`, `entrance::pick(&list, last_used, rng)` (`last_used` is transient World state), `entrance::create(id, &ctx, rng)`.
- `EntranceCtx`: `body = |pose, feet| character.anchors(feet, &DrawParams { pose, rotation: 0.0, flip_x: false, squash: 1.0, .. })` (unflipped, unrotated); `platform = platform::choose_platform(windows, monitor.work, actor)` for window_ride and `WalkRoof` (window_ride without one rides the work-area floor); `garden` while the pot is up; `windows` only when requested last frame; `tracked` = the re-read of the last `request.track`.
- Every frame `update(&ctx, dt)`. Reactions: exactly one of `TalkDone | Drank | Later | Ignored` per Talk; `Clicked(region)` for `Gesture::Click(Head | Body)`, and for `Click(Hand)` only while the hide-and-seek mover runs (`Click(Cup)` is a drink); `HandTouched { elapsed_ms }` for `Gesture::HandTouch`; `Grabbed` on `Gesture::DragStart` (the entrance is dropped, physics takes over); `Leave` for summon timeout, pause, demo next, quit. A body click yields `Click(Body)` then `Poke`: the first goes to the entrance, the second to emotion only.
- The question bubble shows only in Talk and only while `bubble_anchor` is `Some`: Talk may open with `None` for about 3 s during a shy retreat (typewriter and ignore timer pause). `Say` bubbles and the reaction line attach to `bubble_anchor` when `Some` (React, doze's Peek), else to `character.anchors(feet, &params).head_top` of this frame (flip and rotation applied).
- Hearts: every entrance bursts `Heart` when React starts after `Drank`; the show adds a burst only for a drink with no entrance running. An answer given while parachute or window_ride is still in the air plays after landing; never resend it.
- React length is the entrance's (`entrance::react_len`); the reaction bubble lives until its `read_deadline_ms`, past Exit if needed, and the show finishes when every actor is `Done` and no bubble is left.
- `HandOffToPhysics { vel }` -> physics exactly as after `Grabbed`. `DrawParams::blink` comes from the show's random blink (`BLINK_MIN_MS..BLINK_MAX_MS`, `BLINK_DURATION_MS`); entrances cannot force one.

### Interaction, physics, platform (per frame, per actor layer)

1. `hits = character.hit_regions(feet, &params)` in screen px.
2. Each `input.mouse` event whose `layer` is this actor's layer, in arrival order: `interaction.feed(&ev, &hits, feet, scale)`. Bubble-layer events go to `bubble::hit` instead.
3. `interaction.observe_button(input.left_down, input.cursor, input.mono_ms)`: a press still pending with the button up ends as `Click`, an active drag as `Release`; the late `LeftUp` is then ignored.
4. `interaction.observe_cursor(input.cursor, &hits, input.mono_ms)`.

`interaction.reset()` at each new appearance. Grab: `body = Body::new(feet)` (Body has a private field: never a struct literal), `body.hold(feet)` every held frame (`Gesture::Drag`), `body.release(vel)` on `Release`. Free frames: `body.step(&physics::World { work: monitor.work, windows, scale, actor, land_on_windows: unlocked(Feature::WindowPlay, level) }, dt)`. Landing lasts until `PhysicsEvent::Rested`: keep `request.windows = true` while `body.support` is `Air` or `Window(_)` (a window can close under a resting Giọt; an empty list keeps it at the landing height). `Landed { high: true }` -> `Pose::Puddle { regroup: body.puddle_regroup().unwrap_or(1.0) }` until `puddle_regroup()` is `None`; `HitWall` -> `Pose::Squashed`; `Rested` -> hold the feet (`ActorDirective::at`), the pending question bubble returns, then `activity::create_at(ActivityKind::Leave, &ctx, rng, body.feet)`.

### Bubble and postcard

- Per bubble: `bubble::layout(&spec, fonts, scale)` once in `on_frame` (again when `scale` changes), `Typewriter::new(mono_ms, layout.chars)`; per frame `bubble::place(layout.size, anchor, speaker_box, monitor.work, scale)`.
- A click on the body while typing -> `typewriter.finish()`; after typing it advances an `advance = "click"` step. `BubbleHit::Button(i)` counts only once `typewriter.done(mono_ms)` (buttons are not drawn before).
- Timed steps move on at `read_deadline_ms()` (from `start_ms`; finishing the text early does not shorten it). The ignore timer starts at the first frame the show sees `done` and restarts on any interaction with Giọt or the bubble.
- Visitor name tag: `bubble::name_tag_size` for the layer rect, `bubble::draw_name_tag` in render.
- `Fonts::default()` is `Fonts::new()`, the lazy system-font loader; tests build fonts with `Fonts::from_faces`.
- Postcard: `postcard::layout(&spec, fonts, scale)` once per card (again on a scale change), kept next to the `PostcardSpec`; `World::render` draws `postcard::draw_with_layout(pm, &spec, &layout, giot, fonts, t)`. `postcard::draw` re-wraps on every call and stays for tests and sheets.

### Stage and layers

- Actor layer rect (Giọt, cast, visitor) = the union of `hit_regions(feet, p).bounds()`, every `anchors(feet, p)` point and the upright art box, inflated by `logical_margin() * scale`; plus `render::particles::bounds(particle, scale * plumpness)` around `anchors.head_top` for the expression particle and bursts; plus `render::props::bounds` for the directive's props; plus the name tag. The art box alone clips `Pose::Hang` (head ~140 logical px below the feet) and rotated poses. Giọt: `logical_size` (124, 140), `logical_margin` 60.
- One non-Giọt cast member at a time on `LayerId::Cast` (every scene's cast is Giọt plus at most one of Trà Sữa, Cục Đá, Mây Mẹ, or the visitor on `Visitor`); Thùng Rác on `Prop`; pot on `Garden`; card on `Postcard`; one bubble on `Bubble`. Cast members never get `Squashed`/`Puddle` (physics is Giọt-only; those poses can exceed their margin).
- `World::render` -> `Show::render`: each layer draws in layer px (`screen - rect.origin`); an actor draws the props behind it (rope, bottle, parachute), its art (which draws its own expression particle and accessories), the props in front, live bursts and the name tag, then `render::clip_layer(pm, clip_in, clip_out)` converted to layer px.
- Visitor name tag: worn on the lower body, its bottom `2 * scale` px above the feet (above the head it would collide with the bubble; below the feet the taskbar would cover it).
- Mây Mẹ floats `110 * scale` px above Giọt's head (beside the work-area interior when Giọt is absent), which leaves room for Giọt's two-line bubble with buttons between them.
- `DrawParams`: `accessories` = `seasonal::worn(&memory.accessories, seasonal::flags(today), memory.today.crown)` for Giọt, the packet's accessory for the visitor, none for the cast; `plumpness` for Giọt only (cast 1.0); `held` per § Character & expression model; `talking` = that actor's bubble is typing; `leaving` = its entrance or activity is in Exit, or it runs `Leave`; `dissolve` only for Cục Đá's `melt`/exit and cast fades; `tint = character::visitor_tint(nick)` for the visitor; `look` toward the cursor.
- Actors: Giọt = `character::load(&cfg.character.skin, Some(&paths.skins))`, called by the shell because it reads files: before the first frame of every show and again after a config reload, handed over with `World::set_character` (`World::new` starts with the code-drawn Giọt, which the shell puts back on every full release); cast = `cast::create(id)` with `cast::default_expression(id)`; visitor = `GiotCharacter` + tint.

### LAN

- World keeps `Neighbors`, whether it asked for the socket, and the last send instant; `cfg.lan_active()` gates everything.
- `LanOpen { port }` from `on_clock_jump`/`apply_config` when active and `work_phase` is `Working` or `Lunch`, and from the first Tick of a shift if not yet asked. `LanClose` + `neighbors.clear()`: a Tick outside the shift, an `apply_config` that disables LAN (a port change closes and reopens), `on_end_session`.
- Each Tick with the socket asked for: `neighbors.accept(src, &bytes, &cfg.lan.room, &SelfId { nick: cfg.lan.nickname.clone(), ips: inbox.own_ips.clone() }, mono_ms)` per datagram (a rejection is dropped silently, never logged per packet), then `neighbors.expire(mono_ms)`; every `LAN_SEND_INTERVAL_S`: `LanSend(lan::encode(&Packet { room, nick, level, cups: memory.cups.today, goal, mood, accessory: the worn head accessory, plant, stage }))` (`encode` clamps the numbers and cleans the nick).
- Uses: visit = `neighbors.pick_visitor(rng)` while `today.visits < VISITS_PER_DAY`; `team` `{ly}` = `neighbors.room_total(memory.cups.today)`; `team_nudge` = `neighbors.recent_drinker(mono_ms, TEAM_NUDGE_WINDOW_S * 1000)`; `MenuState::room` = `sorted_by_nick()` as (nick, cups), `Some` only while active.
- `--demo-lan`: `lan::demo_neighbors(mono_ms)`, no LAN effects.

### Tray and menu

- `World::tray_view(now)`: `fill` = cups / goal clamped to 0..=1, `sleeping` = `work_phase` is neither `Working` nor `Lunch`, `tooltip = tray::tooltip(mood, cups, goal, sched.next_remind_time(), sched.is_paused(now))`.
- `UpdateTray` after every change of cups, mood, pause, next reminder or shift phase, and on `DisplayChanged` (the icon size follows the primary monitor's DPI).
- `on_tray`: `LeftClick` -> Summon; `RightClick { x, y }` -> `ShowTrayMenu { x, y }`; `BalloonClick` -> nothing.
- `on_menu`: `Drink` -> the drink path (a reminder on screen = its [Uống rồi!]; another show on screen = the cup counts and Giọt, if on stage, cheers in place with hearts and the `drank` line, one show at a time; otherwise Giọt pops in with `Celebrate` (`ShowRequest::Celebrate { goal_reached, made_up }`) and the `drank` line, then `WaterAfterDrink`); demo runs ignore it; `Garden` -> GardenView; `Retell(n)` -> replay; `Pause1h`/`PauseToday` -> the scheduler pauses; `ToggleAutostart` -> `SetAutostart(!autostart)` with the `autostart` of the latest `menu_state` call; `OpenConfig` -> `OpenConfigFile`; `ReloadConfig` -> `ReloadConfig`; `Quit` -> the `on_end_session` effects + `Quit`.

### Shell (`app`)

- After `AppWindow::create`, log `session_notification_error()` when `Some`. Arm timers with `try_set_timer`; set the armed flag only on `Ok` and log the `Err`.
- Tray re-add on Tick, Wake and `TaskbarCreated` when `!tray.is_added()`: `add` can return true while a queued balloon failed, and `is_added` is the truth.
- `sysinfo::window_info` and `foreground_window` report `z = 0`: never splice them into or compare them with an `enum_windows` list; call `enum_windows` only when `request.windows`. Monitors are cached and refreshed on `DisplayChanged`.
- `SaveMemory` is skipped in demo and after `LoadOutcome::Unavailable`; `PlaySound(Bloop)` is emitted only with `behavior.sound`, when Giọt pops in for a reminder or summon.

## Data schemas

All embedded with `include_str!`. Lengths count `char`s (not bytes) of the NFC text, each placeholder token counted as written; the runtime re-splits expanded text longer than `BUBBLE_MAX_CHARS` with `dialogue::split_bubbles`. Unknown keys are errors (`deny_unknown_fields`). Validators: `dialogue::validate_lines` (uses `check_text`), `Scenes::validate`, `Story::validate`, `Quiz::validate`.

### dialogue.toml (`[[line]]`)

| Field | Type / values | Default | Meaning |
|---|---|---|---|
| `speaker` | `giot` `tra_sua` `cuc_da` `may_me` `visitor` | required | must be listed in `Ctx::speakers(ctx)` |
| `ctx` | closed `Ctx` (table below) | required | situation |
| `level` | 1..=4 | 1 | minimum relationship level |
| `max_level` | level..=4 | none | highest level the line still fits (a shy L1 voice drops out between close friends) |
| `teasing` | bool | false | teasing tone; never picked while today's feeling is `tired` |
| `mood` | `any` `happy` `neutral` `sad` `sulky` `sleepy` `dry` | any | Giọt's resolved mood |
| `time` | `any` `morning` `after_lunch` `afternoon` `end_of_day` | any | slot of the shift |
| `weekday` | `any` `Mon`..`Sun` | any | same spelling as config |
| `season` | `any` `noel` `tet` `summer` | any | active season flag |
| `feeling` | `any` `great` `okay` `tired` | any | today's morning answer (a concrete value never matches an unknown answer) |
| `app` | `any` `ide` `terminal` `spreadsheet` `document` `slides` `browser` `chat` `design` `meeting` | any | foreground app category |
| `plant` | `any` `watermelon` `orange` `strawberry` `sunflower` `cactus` | any | current/new plant |
| `after_chapter` | a chapter id | none | eligible only after that chapter was told (season 2 lines: 8); a line that names a story fact carries the chapter that reveals it, or its ctx does (`Ctx::min_chapter`: the `cloud_*` ctxs, chapter 3) |
| `text` | string, <= 60 chars | required | placeholders `{ten}` + `Ctx::vars(ctx)` only; no dashes, no emoji |

Identity: `line_id(speaker, ctx, text)` = FNV-1a 32 of `speaker|ctx|NFC text`; every (speaker, ctx, NFC text) is unique (validator).

Time slots (`dialogue::time_slot`): the last `END_OF_DAY_SPAN_MIN` minutes of the shift are always `end_of_day` (this wins over `after_lunch` in a short shift); otherwise before `lunch_start` -> `morning`; `lunch_start` .. `lunch_end + AFTER_LUNCH_SPAN_MIN` -> `after_lunch`; later -> `afternoon`. With no lunch (`lunch_start >= lunch_end`) the shift midpoint `(start + end) / 2` splits `morning` from `afternoon` and there is no `after_lunch`.

App categories (lowercase exe name): ide `code.exe devenv.exe idea64.exe pycharm64.exe rider64.exe clion64.exe webstorm64.exe goland64.exe sublime_text.exe notepad++.exe cursor.exe zed.exe`; terminal `windowsterminal.exe cmd.exe powershell.exe pwsh.exe mintty.exe`; spreadsheet `excel.exe scalc.exe et.exe`; document `winword.exe swriter.exe wps.exe acrobat.exe acrord32.exe sumatrapdf.exe`; slides `powerpnt.exe simpress.exe wpp.exe`; browser `chrome.exe msedge.exe firefox.exe brave.exe opera.exe browser.exe` (Cốc Cốc); chat `zalo.exe slack.exe discord.exe telegram.exe messenger.exe`; design `figma.exe photoshop.exe illustrator.exe blender.exe`; meeting `zoom.exe ms-teams.exe teams.exe`. The name is read once per reminder (only with `app_reactions`), mapped in the shell, never stored, never logged.

Selection (`Dialogue::pick`): candidates = lines matching speaker and ctx with `level <= current <= max_level`, every filter, the `after_chapter` gate, and not `teasing` when feeling is `tired`; weight = `1 + 3 * specificity`, where specificity = number of concrete targeting filters among mood/time/weekday/season/feeling/app/plant, plus 1 when `line.level == current` (the current tier's voice wins over lower tiers); skip lines already in `UsedLines` today unless none remain, and then never repeat the previous pick while another candidate exists (`UsedLines.ids` is kept in last-use order). Expansion (`dialogue::expand`): a blank `Vars::ten` reads as `dialogue::DEFAULT_TITLE` ("bạn"), so `{ten}` works before chapter 0 with an empty `user_title`; substitute, NFC-normalize, uppercase the first letter of `{ten}` when it starts the text or follows `.` `!` `?` `~` + space, but not after `..` or `...` ("Ê... {ten} uống nước chưa đó?" -> "Ê... bạn uống..."). Titles are stored lowercase for pronouns ("bạn", "cậu", "sếp", "đại ca") and as typed for `user_title`.

Closed `Ctx` list. `{ten}` is allowed everywhere; "-" = not allowed. "Lv" = `Ctx::min_level()`, the lowest level at which the ctx can occur: its lines speak in that level's register even when tagged lower (below it the tag has no effect).

| ctx | Lv | When | Speakers | `{ly}` | `{muc_tieu}` | `{so_ngay}` | `{nick}` |
|---|---|---|---|---|---|---|---|
| `remind` | 1 | regular reminder; Cục Đá nudges in `cuc_da_visit` | giot, cuc_da | cups today | goal | - | - |
| `remind_nag` | 1 | re-reminder after being ignored | giot | cups today | goal | - | - |
| `recall_ignored` | 2 | opener of the appearance after an ignored one | giot | - | - | - | - |
| `drank` | 1 | after a cup | giot | cups today (incl. this one) | goal | - | - |
| `goal_reached` | 1 | the cup that reaches the goal | giot | cups today | goal | - | - |
| `later` | 1 | snooze | giot | minutes until Giọt returns (`nag_retry_minutes`) | - | - | - |
| `ignored` | 1 | ignore timeout, leaving | giot | - | - | - | - |
| `make_up` | 2 | drink/pet while sulking | giot | - | - | - | - |
| `welcome_back` | 1 | back after an absence >= interval | giot | - | - | - | - |
| `absent_worry` | 1 | first beat of the absence opener, always before `absent_days` | giot | - | - | - | - |
| `absent_days` | 1 | second beat of the absence opener: the joyful reunion | giot | - | - | missed work days | - |
| `monday` | 3 | first work day after a weekend | giot | - | - | - | - |
| `morning_ask` | 1 | morning question | giot | - | - | - | - |
| `morning_reply` | 1 | reply to the answer (`feeling` required) | giot | - | - | - | - |
| `end_of_day` | 1 | last appearance of the shift | giot | cups today | goal | - | - |
| `summon` | 1 | tray left click | giot | cups today | goal | - | - |
| `pet` | 1 | petted | giot | - | - | - | - |
| `pet_too_long` | 1 | petted too long | giot | - | - | - | - |
| `poke` | 1 | poked (jelly wobble) | giot | - | - | - | - |
| `poke_sulk` | 2 | 5 pokes in a row | giot | - | - | - | - |
| `poke_split` | 1 | 10 fast pokes (split easter egg) | giot | - | - | - | - |
| `drag` | 1 | lifted | giot | - | - | - | - |
| `drop_high` | 1 | puddle after a high drop | giot | - | - | - | - |
| `throw_scared` | 1 | thrown, L1-2 | giot | - | - | - | - |
| `throw_fun` | 3 | thrown, L3+ | giot | - | - | - | - |
| `shake` | 1 | shaken, dizzy | giot | - | - | - | - |
| `ride` | 3 | reminder from a window top | giot | cups today | goal | - | - |
| `ride_fall` | 3 | platform vanished | giot | - | - | - | - |
| `ride_fling` | 3 | window dragged too hard | giot | - | - | - | - |
| `doze` | 2 | Zzz bubble | giot | - | - | - | - |
| `wake` | 2 | clicked while dozing | giot | - | - | - | - |
| `stretch` | 1 | sitting alert | giot | - | - | - | - |
| `ambient` | 3 | murmur during an ambient moment | giot | - | - | - | - |
| `hide_found` | 3 | user found Giọt | giot | user's wins | - | Giọt's wins | - |
| `hide_timeout` | 3 | Giọt won | giot | user's wins | - | Giọt's wins | - |
| `high_five_offer` | 2 | asks Con Trỏ for a high five | giot | - | - | - | - |
| `high_five` | 2 | "Bép!" | giot | - | - | - | - |
| `high_five_hug` | 2 | touched within 1 s, hugs the cursor | giot | - | - | - | - |
| `high_five_miss` | 2 | 5 s passed | giot | - | - | - | - |
| `garden_water` | 1 | watering after a cup (an ambient watering is silent) | giot | cups today | goal | - | - |
| `garden_view` | 1 | pot shown from menu/summon | giot | - | - | - | - |
| `garden_droop` | 1 | plant drooping today | giot | - | - | - | - |
| `garden_harvest` | 1 | harvest | giot | fruits harvested in total | - | - | - |
| `plant_intro` | 1 | new plant sown (`plant` required) | giot | - | - | - | - |
| `quiz_intro` | 2 | before a question | giot | - | - | - | - |
| `quiz_right` | 2 | right answer | giot | - | - | - | - |
| `quiz_wrong` | 2 | wrong answer (explanation follows) | giot | - | - | - | - |
| `app_react` | 1 | app comment (`app` required) | giot | - | - | - | - |
| `tea_joke` | 2 | third button pressed | giot | - | - | - | - |
| `tea_invite` | 2 | Trà Sữa's opening | tra_sua | - | - | - | - |
| `tea_win` | 2 | user picked Trà Sữa | tra_sua | - | - | - | - |
| `tea_jealous` | 2 | Giọt after that | giot | - | - | - | - |
| `tea_flee` | 2 | Trà Sữa runs off | tra_sua | - | - | - | - |
| `tea_chased` | 2 | Giọt panting, then reminds | giot | cups today | goal | - | - |
| `ice_arrive` | 2 | Cục Đá arrives | cuc_da, giot | - | - | - | - |
| `ice_idle` | 2 | sitting together | cuc_da, giot | - | - | - | - |
| `ice_leave` | 2 | Cục Đá melting, before the fixed "Đi đây." | cuc_da | - | - | - | - |
| `ice_keeper` | 4 | trip day, Cục Đá keeps the garden | cuc_da | - | - | - | - |
| `cloud_arrive` | 1 | Mây Mẹ arrives | may_me, giot | - | - | - | - |
| `cloud_thanks` | 1 | thanks `{ten}` | may_me | - | - | days known | - |
| `cloud_leave` | 1 | drifts away | may_me, giot | - | - | - | - |
| `visit_greet` | 1 | visitor arrives | giot | - | - | - | neighbor |
| `visit` | 1 | visitor talks about its owner | visitor | neighbor's cups | neighbor's goal | - | neighbor |
| `visit_bye` | 1 | visitor leaves | visitor, giot | - | - | - | neighbor |
| `team` | 1 | room total | giot | room cups today | - | - | - |
| `team_nudge` | 1 | a neighbor just drank | giot | - | - | - | neighbor |
| `postcard` | 4 | trip-day postcard text | giot | cups today | goal | - | - |
| `recall_total` | 1 | memory | giot | lifetime cups | - | - | - |
| `recall_streak` | 1 | memory | giot | - | - | `Memory::current_streak` | - |
| `recall_best` | 1 | memory | giot | best day's cups | - | days since that day | - |
| `recall_yesterday` | 1 | memory | giot | last work day's cups | its goal | - | - |
| `recall_met` | 1 | memory | giot | - | - | days known | - |
| `recall_fruits` | 1 | memory | giot | fruits harvested | - | - | - |
| `recall_hide` | 3 | memory | giot | user's wins | - | Giọt's wins | - |
| `recall_cast` | 1 | memory (cast met, Con Trỏ via `met_cursor`) | giot | - | - | - | - |
| `recall_absence` | 1 | memory of the latest absence | giot | - | - | its work days | - |

Recall gating: a `recall_*` line is drawn (with `RECALL_CHANCE`) only among the recalls whose count means something now: `recall_streak` streak >= 2; `recall_hide` at least one game played; `recall_fruits` >= 1 fruit; `recall_best` a best day before today; `recall_absence` a recorded absence; `recall_cast` someone met (`cast.met` or `met_cursor`); `recall_yesterday` a previous work-day record; `recall_total` >= 1 cup; `recall_met` >= 1 day known. Streak and absence lines state their count, so this gate is what keeps "0 ngày liền" off screen.

Speakers: `giot` (Bé Giọt), `tra_sua`, `cuc_da`, `may_me`, `visitor` (a neighbor's Giọt). Con Trỏ never speaks. `CharacterId::min_level()`: Trà Sữa and Cục Đá 2, the others 1. Moods: `happy` `neutral` `sad` `sulky` `sleepy` `dry` (+ `any` as filter).

### scenes.toml (`[[scene]]` + `[[scene.step]]`)

| Field | Type | Default | Meaning |
|---|---|---|---|
| `scene.id` | string | required | unique |
| `scene.cast` | [speaker] | required | every actor used; speakers must be in it |
| `scene.advance` | `timed` `click` | timed | how button-less text steps move on; `click` for every chapter |
| `step.id` | string | required | unique in scene, never `end` |
| `step.speaker` | speaker | required | subject of text and action; a ctx step's speaker must voice that ctx |
| `step.text` | string <= 60 | none | literal text (`scene::literal_vars`); exclusive with `ctx` |
| `step.ctx` | Ctx | none | draw a line for the speaker |
| `step.action` | action (§ Show/director/scene contract) | `none` | `gift` takes no argument (the reward comes from the data) |
| `step.expr` | Expression | none | speaker's expression for this step |
| `step.choices` | [{ `label` 1..=20, `next`?, `effect`? }] | [] | 0..=3 buttons; need `text` or `ctx`; on the last step each needs `next` |
| `step.next` | step id or `end` | following step | successor without buttons / when skipped |
| `step.skip_if` | `title_set` | none | skip condition |
| `step.hold_ms` | u32 | per action | silent step duration |

Expressions: `neutral happy elated blissful laughing shy curious pleading sulky jealous sad panicked startled dizzy sleepy sleeping withered moved determined smug yawning`. Accessories: `water_star seashell crown santa_hat red_scarf sunglasses bow flower leaf_hat rainbow`.

### story.toml (`[[chapter]]`)

| Field | Type | Meaning |
|---|---|---|
| `id` | u8 | 0..=8, contiguous |
| `title` | string | shown in "Kể chuyện lại ▸" |
| `season` | u8 | 1 for this story |
| `min_cups` | u64 | lifetime cups |
| `min_level` | u8 | relationship level |
| `trigger` | `first_run` `threshold` `next_workday` | see story.rs `Trigger`; only chapter 0 is `first_run` |
| `scene` | string | `story_<id>` in scenes.toml |
| `rewards` | [accessory] | unlocked when the chapter's `gift` step plays on the first full telling |
| `day_mode` | `trip` | chapter 7: Giọt away all day, postcards, Cục Đá keeps the garden; tracking and growth continue normally |
| `opens_season` | u8 | chapter 8 opens season 2 (`after_chapter = 8` lines) |

Order is strict: chapter n needs n-1 told. A chapter that becomes eligible is queued and told at the next appearance instead of the regular line; `next_workday` chapters wait for the first work day after the day they became eligible (7 after unlocking at 300 cups/L4, 8 on the work day after the trip). A telling counts only when the scene finishes. `StoryProgress::default()` (and a `[story]` table without `season`) starts in season 1. The chapter after a trip chapter gets `eligible_on` = the trip day even when `refresh` first runs later, so chapter 8 is never pushed a further day; `next_to_tell` returns `None` on the trip day.

### quiz.toml (`[[question]]`)

`id` (stable, stored in memory), `text` <= 60, `choices` exactly 2 labels of 1..=20 chars, `answer` 0|1, `explain` <= 60 (one bubble; gentle, in Giọt's voice), `source` (verification note, not shown), `level` (default 2). Only `{ten}` may appear. Answers go through `Question::is_right(choice)` and `QuizProgress::record_answer(id, right)`.

### memory.toml

Every struct is `#[serde(default)]`; dates `YYYY-MM-DD`, instants `YYYY-MM-DDTHH:MM:SS` (naive local). Atomic write: `memory.toml.tmp` -> `sync_all` -> rename. Unparseable or unreadable -> moved (or copied) to `memory.toml.bad`, fresh memory, log + balloon (`LoadOutcome::Corrupt`). When that backup also fails (file locked, access denied) -> `LoadOutcome::Unavailable`: fresh memory for the session, log + balloon, and no save at all, so the user's file survives. Owners of sub-structs keep every new field `#[serde(default)]`. Fields change only through the named methods; the world never assigns fields directly.

| Key | Fields | Writers |
|---|---|---|
| (root) | `version` (= `MEMORY_VERSION`), `accessories` [accessory], `absences` [{`from`, `workdays`}], `anniversaries` [u32] | `unlock_accessory`, `roll_day`, `celebrate_anniversary` |
| `[profile]` | `first_met`, `title` (`{ten}`), `affection`, `level_celebrated`, `last_seen` | `touch`, `set_title`, `record_drink`/`record_pet`/`record_hide`/`add_affection`, `celebrate_level` |
| `[cups]` | `total`, `today`, `date`, `goal`, `streak` (closed work days only; spoken: `Memory::current_streak`), `best` {`date`,`cups`,`goal`}, `history` [<= 30 records], `last_drink` | `record_drink`, `roll_day` |
| `[today]` | `date`, `feeling`, `morning_asked`, `pet_points`, `ambient_done`, `hide_done`, `visits`, `quiz_done`, `end_of_day_done`, `goal_awarded`, `crown`, `absent_workdays`, `after_weekend`, `opener_shown` | `roll_day` (reset + absence/weekend), `record_drink` (goal, crown), `record_pet`, the show (the rest, never on replay) |
| `[emotion]` | `joy`, `sulk_until`, `boost_until`, `ignored_last_time` | emotion.rs |
| `[scheduler]` | `next_remind`, `nags`, `last_remind`, `paused_until`, `away_since`, `return_due`, `active_since`, `sitting_alerted` | scheduler.rs |
| `[story]` | `told` [u8], `queue` [{`id`, `eligible_on`}], `trip_day`, `season` | story.rs |
| `[garden]` | `plant`, `growth`, `freshness`, `basket` [{`plant`,`count`}], `cycles`, `last_day` | garden.rs |
| `[dialogue]` | `date`, `ids` [u32 line ids used that day] | dialogue.rs |
| `[quiz]` | `asked` [id], `right`, `wrong` | `QuizProgress::record_answer` |
| `[cast]` | `met` [speaker], `met_cursor`, `tra_sua_last`, `cuc_da_last` | `meet`, the show |
| `[hide]` | `user_wins`, `giot_wins` | `record_hide` |

Drinks on non-work days count toward total, today, garden and affection; the streak only looks at work days (a non-work day neither extends nor breaks it). Nothing about LAN neighbors is ever written. Clock excursions (accepted, the streak itself is protected): a day replayed after the clock went back restarts `cups.today` and the day flags, so its goal bonus and crown can be granted twice; cups drunk while the clock shows a past date land on that date's history record (and may raise the best day); a record left at a future date by a corrected clock leaves the day before it unsettled.

### config.toml

Template = `assets/config_default.toml` (Vietnamese comments), written on first run; must parse to `Config::default()` (gate test). Parse error -> balloon "File cấu hình bị lỗi, tui tạm dùng mặc định nha" + defaults; never crash, never overwrite the user's file. Unknown keys are ignored rather than errors (`Config` has no `deny_unknown_fields`): a misspelled key silently keeps its default, but one typo never throws away every other setting.

| Section | Field | Default | Sanitize |
|---|---|---|---|
| schedule | `work_days` | Mon..Fri | duplicates removed |
| schedule | `start`, `end` | 08:00, 17:30 | end > start, else defaults |
| schedule | `lunch_start`, `lunch_end` | 12:00, 13:00 | inside [start, end] and ordered, else no lunch (`lunch_start == lunch_end`) |
| schedule | `interval_minutes` | 45 | 5..=240 |
| schedule | `jitter_minutes` | 5 | 0..interval/2 |
| schedule | `daily_goal_cups` | 8 | 1..=30 |
| schedule | `skip_dates` | [] | `YYYY-MM-DD` |
| behavior | `ignore_timeout_seconds` | 20 | 5..=300 |
| behavior | `nag_retry_minutes` | 10 | 1..=120 |
| behavior | `max_nags` | 2 | 0..=5 |
| behavior | `idle_reset_minutes` | 5 | 1..=120 |
| behavior | `sitting_alert_minutes` | 90 | 0 = off, else 15..=480 |
| behavior | `respect_fullscreen`, `ambient_moments`, `app_reactions`, `sound` | true, true, false, false | |
| character | `skin` | "giot" | folder name only (no path separators) |
| character | `scale` | 1.0 | 0.5..=3.0 |
| character | `entrances` | "all" | "all" or [EntranceId] |
| character | `user_title` | "" | trimmed, <= 20 chars |
| character | `side_characters` | true | |
| garden | `enabled`, `corner` | true, near_clock | `near_clock` / `far_from_clock` |
| lan | `enabled`, `nickname`, `room`, `port` | false, "", "default", 47231 | nickname/room through `lan::sanitize_text` (20/32 chars); active only when enabled and nickname non-empty; port 1024..=65535 |
| lines | `custom` | [] | Giọt `remind` lines; any length (split at runtime) |

## LAN packet

One UTF-8 line, exactly 11 `|`-separated fields: `GIOT|1|room|nick|level|cups|goal|mood|accessory|plant|stage`.

| Field | Rule |
|---|---|
| magic, version | `GIOT`, `1` exactly |
| room | equal to own room after NFC (else `WrongRoom`) |
| nick | NFC, trimmed, cut to 20 chars (cut, not rejected); empty or any control char (C0/C1 and Unicode `Bidi_Control`) -> `BadNick`; equal to own nick in its wire form -> `OwnPacket` (so two machines in one room with the same nickname hide each other; users must pick distinct nicknames). `encode` sends the nick in that wire form (`Bidi_Control` dropped, then `sanitize_text`), so any nick `sanitize_text` keeps reaches neighbors; a nick made only of `Bidi_Control` chars goes out empty and peers drop it (accepted) |
| level | 1..=4 |
| cups | 0..=99 |
| goal | 1..=30 |
| mood | `Mood::as_str` names |
| accessory | `AccessoryKind::as_str` names or `none` |
| plant, stage | `PlantKind::as_str`, `GardenStage::as_str` names |

- Ownership: the shell (`app`) owns `Option<LanLink>`; the world owns `Neighbors` and never touches the socket. The world emits `Effect::LanOpen { port }` at shift start (startup inside the shift, Wake, config reload) when `lan_active`, `Effect::LanSend(lan::encode(..))` from `on_tick` at most once per `LAN_SEND_INTERVAL_S`, and `Effect::LanClose` when a tick finds the shift over, on disable, and on quit. Each Tick the shell drains the open socket (`LanLink::drain`, up to 64 datagrams) into `LanInbox { datagrams, own_ips: LanLink::local_ips() }` and passes it to `on_tick`, which feeds `Neighbors::accept(src, bytes, room, me, mono_ms)` and `expire`.
- Transport: `UdpSocket` bound `0.0.0.0:port`, `set_broadcast(true)`, `set_nonblocking(true)`; send to `255.255.255.255:port`. The socket exists only inside the shift on work days while LAN is active, so outside the shift nothing is sent, received or processed. No thread, no extra crate, never Internet, no server.
- Reject: > 512 bytes (`TooLong`), invalid UTF-8, wrong magic/version/field count/room, source not IPv4 private (10/8, 172.16/12, 192.168/16), own packet (nickname, or source in `own_ips` from the UDP `connect` trick, which sends nothing), out-of-range numbers or unknown names, faster than `LAN_MIN_GAP_PER_SOURCE_S` per source, new source when 50 neighbors are known. Expire after `LAN_NEIGHBOR_TTL_S` silence.
- Sent data is exactly the packet: no machine name, account name or anything else.
- Uses: visit (<= `VISITS_PER_DAY`, inside a reminder; tinted visitor with the owner's accessory and a name tag), `team` line (room total = own + neighbors), `team_nudge` (neighbor's cups rose within `TEAM_NUDGE_WINDOW_S`), tray "Cả phòng hôm nay ▸" sorted by nickname (never ranked).
- Disabling (config reload): `LanClose` and `Neighbors::clear()` in the same handler. Demo: `lan::demo_neighbors`, no socket, no LAN effects.
- `LanLink::local_ips` also probes `255.255.255.255` with the `connect` trick; Windows may give that probe no local address, which is harmless because the three private-range probes and the own-nick check still drop our own packets (the cost: same-nickname peers drop each other).
- Threat sizing: reach = coworkers on the same broadcast domain with the same room code; capability = crafting UDP packets; motive = a prank; blast radius = cosmetic text and numbers in RAM, gone `LAN_NEIGHBOR_TTL_S` after the sender stops. The guards sit once at the decode/accept boundary. Reopen if neighbor data ever reaches persisted state, affection or rewards, or LAN reaches beyond the broadcast domain.

## Tuning constants

All in `src/tuning.rs`. The ones derived from the product design:

| Constant | Value | Why |
|---|---|---|
| `LEVEL_THRESHOLDS` | 0, 55, 190, 650 | Regular drinker = 8 cups + goal bonus 5 + 2 pet points = ~15/work day (13 without petting). L2 at 55 -> day 4 (3.7-4.2 days; design 3-5). L3 at 190 -> ~12-14 work days incl. the 7-day anniversary bonus (design 2-3 weeks). L4 at 650 -> ~41-48 work days incl. 7- and 30-day bonuses (design ~2 months). |
| `AFFECTION_CUP` / `_GOAL_DAY` / `_PET` (cap `_PET_DAILY_CAP`) / `_HIDE_WIN` | 1 / 5 / 1 (2 per day) / 2 | § Mối quan hệ |
| `ANNIVERSARIES` | 7: +10 bow, 30: +20 flower, 100: +30 leaf hat, 365: +50 rainbow | design: bonus + accessory + Mây Mẹ (the `_solo` scene without her until chapter 3 is told, `MAY_ME_FIRST_CHAPTER`); overdue ones play one per appearance |
| Feature levels (`relationship::Feature::min_level`) | L2 sulk, high five, side cast, quiz, joke button; L3 teasing, fun throws, ambient, hide-and-seek, window play, Monday line; L4 confiding | § Mối quan hệ |
| `STAGE_THRESHOLDS` | 0, 8, 30, 70, 110, 150, 190 | design; 190 cups / 40 per week = ~5 weeks per cycle |
| `DROOP_FRESHNESS` / `FRESHNESS_PER_CUP` | 0.4 / 0.2 | droops when the last work day < half goal; fresh again after 3 cups |
| `PLUMPNESS_MIN` | 0.8 | design minimum size |
| `JOY_BASE` | 60 | design default and drift target |
| `JOY_ELATED`, `ENERGY_SLEEPY` / `ENERGY_LOW` / `ENERGY_BOOST`, `ENERGY_CURVE` | 85, 0.4 / 0.25 / 0.5, peak 1.0 at 08:00 | feel: star eyes only near full joy; the post-lunch slump and late night read as sleepy; a drink wakes Giọt for `ENERGY_BOOST_MINUTES` |
| `SULK_MINUTES` | 45 | sulk "có thời hạn", short ("dỗi nhanh hết") |
| `CROWN_DEADLINE` | 15:00 | design |
| `DOZE_START` / `DOZE_END`, `LOW_ENERGY_*` | 13:30 / 15:00 | design |
| `SUMMON_IDLE_HIDE_MS` | 15 000 | design |
| `TOP_WALK_S` / `TOP_SIT_S` / `TOP_REST_S` (cycle 6 s), `TOP_WALK_SPEED_LOGICAL` / `_MIN_SHARE`, `TOP_LIE_CHANCE` | 1.2 / 1.4 / 2.2, 70 px/s at 0.6 to 1 times, 0.5 | § Cửa sổ là sân chơi: walk back and forth, sit swinging, lie looking down now and then; the cycle fits `WalkRoof` inside `AMBIENT_MAX_MS` (3 pops + 6 s) |
| `HIGH_FIVE_WINDOW_MS` / `HIGH_FIVE_HUG_MS` / `HIGH_FIVE_CHANCE` | 5 000 / 1 000 / 0.1 | design; the chance applies to answered reminders from L2 |
| `HIDE_SEEK_TIMEOUT_MS` | 30 000 | design |
| `AMBIENT_MAX_MS`, `AMBIENT_PER_DAY_*`, `AMBIENT_REMIND_GAP_MIN` | 8 000, 1-2, 15 | design |
| `POKE_SULK_STREAK` / `POKE_SPLIT_STREAK` | 5 / 10 | design |
| `PET_DIRECTION_CHANGES` | 3 | design |
| `SHY_MAX_RETREATS` | 3 | design |
| `BUBBLE_MAX_CHARS` / `BUBBLE_MAX_CHOICES` / `BUTTON_LABEL_MAX_CHARS` | 60 / 3 / 20 | design (the label cap fits "Không quên Giọt đâu!") |
| `ABSENT_WORKDAYS_MIN` | 3 | design |
| `TRA_SUA_MIN_DAYS_APART`, `CUC_DA_MIN_DAYS_APART`, `CUC_DA_MONTHS` | 7, 7, Jun-Aug | design: at most weekly / about weekly in summer |
| `RETURN_GREET_DELAY_*_S` | 60-120 | design: 1-2 minutes after returning |
| LAN: `LAN_*`, `NICK_MAX_CHARS`, `VISITS_PER_DAY`, `TEAM_NUDGE_WINDOW_S` | 60 s, 180 s, 50, 512 B, 20 s, 20, 2, 600 s | § LAN |
| `ANIM_INTERVAL_MS` / `TICK_INTERVAL_MS` | 33 (with a 1 ms system timer while ANIM runs) / 30 000 | design ~30 fps / 30 s heartbeat |
| `TET_WEEK_DAYS_BEFORE/AFTER`, `NOEL_*`, `SUMMER_MONTHS` | 3/3, 20-26 Dec, Jun-Aug | § Phụ kiện |
| `LOG_MAX_BYTES` | 256 KiB | design |

The rest (chances, interaction thresholds, typewriter speed, bubble font, ride fling acceleration) are feel values; they are tuned by feel. A number joins `tuning.rs` when the product design derives it, two modules read it, or its family already lives there; a feel constant only one module reads (physics gravity and springs, interaction pet/shake thresholds, `ambient::SLOT_GAP_MIN`, entrance phase timings, `entrance::react_len`) stays a private const in that module, where it already has a single source.

## Content style guide

Applies to dialogue, scene text, quiz text and postcard lines. Every string <= 60 chars, ASCII kaomoji only (`(^_^)`, `(^o^)/`, `(>_<)`, `(T_T)`, `(*^_^*)`, `(o_o)`, `(-_-)zzz`), no emoji, no em or en dashes (use "...", commas or "~"); `check_text` enforces the mechanical part.

Bé Giọt: xưng "tui", gọi người dùng `{ten}`; giọng miền Nam nhẹ nhàng, câu ngắn, particles "nha", "nè", "hông", "á", "ghê", "hen", "đó". Kind, worries about the user, curious about everything on screen; sulks easily and gets over it fast; loves praise and head pats; shy with strangers, playful once close. Loves rain, plants, gardening, the "ực ực" sound, head pats, days the user drinks enough. Fears heat (evaporating), the Trash Bin in the corner, being forgotten. Dream: to see the sea once.
- By level: L1 shy, polite, short, never sulks or teases; L2 relaxed, light sulks, starts chatting; L3 teasing, playful nicknames, "Lần nữa!"; L4 confides, grateful, misses the user after weekends. Set `level` to the tier whose voice the line has; give L1-only shyness `max_level = 2` so it fades as the friendship grows; mark teasing lines `teasing = true`. A ctx's `Lv` column sets the register of its lines whatever their tag.
- Sulky-mood lines are level >= 2 (sulk does not exist at L1). Sulking is cute (pouting, "hứ", turning away), never blaming. Never guilt, mockery or health scares ("sẽ bị bệnh", "thận hỏng"), never a doctor role, never invented numbers or statistics (no liters, no percentages). Water facts only if common and verified (quiz `source` required). The sample lines from the original design are allowed as written; the `later` sample states its minutes through `{ly}` ("Ok, {ly} phút nữa tui quay lại nha!") because `nag_retry_minutes` is configurable, and no other `later` line states a number.
- `feeling = tired` lines: gentler, suggest resting the eyes or stretching, never `teasing`.
- Never assume the user's gender; `{ten}` can be "bạn", "cậu", "sếp", "đại ca" or a name.

Trà Sữa: sweet, confident, a bit showy; flirty invitation tone ("Ê cưng~", "ngọt lắm nè", "~"); proud when chosen, flustered when chased; never mocks or judges the user, never says water is bad. >= 20 lines.
Cục Đá: 1-2 words per line, period at the end ("Mát.", "Uống đi.", "Lạnh.", "Đi đây."); cool and deadpan but fond of Giọt. The same words may appear in several ctxs (identity includes the ctx). >= 20 lines.
Mây Mẹ: slow, soft, motherly; calls Giọt "con", addresses the user as `{ten}` warmly; pauses with "..."; thanks the user for caring for Giọt. Level-1 lines (the 7-day anniversary can come before level 2). Her `cloud_*` ctxs (and Giọt's) are voiced only after chapter 3 (`Ctx::min_chapter`), so every line may say "Mẹ" and "con"; the query treats the ctx's chapter as told, so a demo before chapter 3 still finds lines. >= 20 lines.
Visitor Giọt: same voice as Giọt but talks about its owner ("Chủ tui..."), uses real data via `{ly}`/`{muc_tieu}`/`{nick}`; team spirit, never compares or ranks.

Buttons: standard [Uống rồi!] [Lát nữa]; labels <= 20 chars.

Coverage (tests/content_dialogue.rs; counts are distinct (speaker, ctx, text) lines):
- Fallback ("every Giọt context has a level-1 line", made exhaustive): for every (speaker, ctx) in `Ctx::speakers` and every level from max(`Ctx::min_level`, `CharacterId::min_level`) to 4, at least one line is eligible with no targeting, no chapter gate beyond the ctx's own `Ctx::min_chapter` (the `cloud_*` ctxs are checked with chapter 3 told) and not teasing; for `app_react`, `plant_intro`, `morning_reply`, one per category / plant / feeling. For a ctx reachable at level 1 that is a level-1 line.
- Giọt >= 150 lines; Trà Sữa, Cục Đá, Mây Mẹ >= 20 each; visitor >= 8. Only reachable lines count: a (speaker, ctx) pair is reachable when a scene step or code (`src/` outside `dialogue.rs`) voices it, and `every_dialogue_ctx_is_reachable` fails on any pair with lines that nothing voices.
- Story continuity: `common::STORY_FACTS` maps the words a chapter introduces (Con Trỏ as a friend, Mây Mẹ as the mother, the keyboard origin, the sea dream, the trip, the seashell ...) to the revealing chapter; every dialogue line naming one needs `after_chapter` (or its ctx's `min_chapter`) at or after it, and non-chapter scene text and quiz text must not name one (they cannot be gated), except scenes that cast Mây Mẹ, which only play after chapter 3. `"mùa 2"` is a chapter 8 fact.
- Giọt `remind` >= 3 lines per time slot (`time` set to it), per exact tier (`level` = 1, 2, 3, 4), per mood (`mood` set to each of the six); `drank` >= 8; `later`, `ignored`, `pet`, `poke`, `summon`, `end_of_day`, `remind_nag`, `garden_water` >= 3; `morning_reply` >= 2 per feeling; `season` noel/tet/summer >= 3 each (Tết lines carry wishes); `after_chapter = 8` (season 2, mention the sea trip) >= 6.
Scenes (tests/content_scenes.rs): structural validity; every started scene exists; every ctx step has lines for its speaker; chapters 3-6 bubbles with `advance = "click"`; exactly one `gift` in each chapter that has rewards and in each anniversary scene (with Mây Mẹ and `_solo`), none elsewhere; every `_solo` scene is Giọt-only literal text of 2-4 bubbles without `rain`; Mây Mẹ is cast only in `story_3` and the four `anniversary_<days>` scenes; quiz >= 15 questions.

Content lives only in `assets/*.toml`, each file split into sections under header comments. New content goes straight into the asset file (scene ids, question ids and (speaker, ctx, text) stay unique); `cargo test --test content_dialogue --test content_scenes` checks structure and every coverage minimum over the embedded assets.

## Verification

Before sending a change:
- `cargo check --all-targets` and `cargo test` pass. `win::app_window` and `overlay` tests create real (offscreen, transparent) windows and briefly take mouse capture, so `cargo test` needs an interactive desktop session; `LanLink::open` binds `0.0.0.0` and is never run by tests (a Firewall prompt), only loopback sockets are.
- `cargo clippy --all-targets -- -D warnings` is clean.
- No `todo!()`, `unimplemented!()`, `TODO` or `let _ = (` stub bodies remain in `src/`, `tests/` or `assets/`.
- Pure modules import nothing from `windows` (shell modules: `win/`, `overlay`, `tray`, `sound`, `autostart`, `paths`, `app`).
- Content change: `cargo test --test content_dialogue --test content_scenes` is green (structure and every coverage minimum over the embedded assets).
- Art change: the module ships an in-module `#[test] #[ignore]` that renders its pieces through `render::save_png_sheet`; `GIOT_SHEET_DIR=<dir> cargo test --test render_sheet -- --ignored` writes every expression, cast member, accessory, garden stage per plant, bubble with buttons, tray icon at 16/20/24/32 px and the postcard for review.

Before a release:
- `cargo clippy --release -- -D warnings` is clean and `tests/schema.rs` plus the content tests pass.
- The tests cover: scheduler (off hours, lunch, weekend, skip_dates, jitter bounds, idle reset), emotion (drink ends sulk, ignore sulks, joy drifts back), level thresholds, chapter order and queue, no repeat within a day, dialogue file (parses, fallback line per Giọt ctx from level 1, >= 20 lines per cast member, <= 60 chars, valid placeholders), scenes (branches resolve, speakers exist), garden (grows, droops, recovers, harvest switches plant, never dies), platform choice (valid pick; rejects maximized, minimized, cloaked, too close to the top), LAN (valid parse; rejects > 512 bytes, wrong version, other room, public IP, broken UTF-8, control chars in nickname; 3-minute expiry; 50 max), replay leaves memory unchanged.
- Adding a variant to Expression, Pose, Mood, Ctx, EntranceId, Effect, AppEvent, LayerId and similar enums breaks exhaustive matches and wire names; update every match and the wire format together.
- Release exe < 3 MB; manifest embedded (`PerMonitorV2` present in the exe bytes).
- README sections present and current: Build, Cài đặt, Cấu hình, Gỡ cài đặt (Run value off first, then `%APPDATA%\giot`), Số đo thực tế (measured RAM, CPU and exe size of the release), Giọt sang nhà hàng xóm (data sent, Firewall prompt, when not to enable), Quyền riêng tư, Chế độ xem trước. README records the measured RAM and exe size.
- Runtime checks that only a person can judge: idle working set < 15 MB and ~0% CPU (Task Manager), focus never stolen while typing, click-through on transparent pixels, fast drag-and-release outside the character, multi-monitor (incl. a monitor left of the primary) and vertical/auto-hide taskbar placement, explorer restart re-adds the tray icon, autostart at logon shows the icon, sleep/resume and time change re-plan, fullscreen presentation suppresses reminders, Windows Firewall prompt on first LAN enable.
- Checks that need a real machine or a human eye:
  - Tray icon add/update/balloon/menu and the room submenu on a real taskbar (needs explorer; the GDI path and balloon queue are unit-tested).
  - LAN between two real machines in one room: within 60 s each lists the other in "Cả phòng hôm nay" and never itself; a visit and a `team` line appear (tests use loopback only).
  - Motion feel in `--demo` and a real drag (values were set by tests, not seen on screen): gravity, bounce height, wall slide (about 2-3 s from mid-screen), puddle regroup (about 1.3 s), ride sway and fling threshold.
  - Entrance timing: phase lengths, swing damping, React lengths (`entrance::react_len`) with the reaction line still readable; doze's 6 s dozing window is long enough to notice the Zzz and click.
  - `--demo-hide` and the ambient moments: hide-and-seek peeks, the cut when the hiding window disappears (Giọt vanishes and sneaks in from the screen edge), roof walk, chase, high five and hug.
  - Render sheet review (`GIOT_SHEET_DIR=<dir> cargo test --test render_sheet -- --ignored`): Giọt watering from `watering_spot` (can reach over the soil), Trà Sữa's blush and mouth below its sunglasses, a sulky (turned) cast face, plumpness `Withered` timing (dry appears at about 60% deficit, `PLUMPNESS_DRY`).
