//! Giọt: a chibi water drop that lives on the Windows desktop and reminds you to drink water.
//! Contract: docs/arch/architecture.md. Pure core modules never call Win32; `win/`, `overlay`, `tray`,
//! `sound`, `autostart`, `paths` and `app` are the thin shell.

// Shared types and helpers.
pub mod anim;
pub mod event;
pub mod frame;
pub mod geom;
pub mod tuning;

// Pure core.
pub mod achievement;
pub mod activity;
pub mod alive;
pub mod ambient;
pub mod easter;
pub mod emotion;
pub mod events;
pub mod garden;
pub mod garden_play;
pub mod hide_seek;
pub mod interaction;
pub mod lan;
pub mod coworker;
pub mod minigame;
pub mod physics;
pub mod platform;
pub mod quiz;
pub mod relationship;
pub mod scene;
pub mod scheduler;
pub mod seasonal;
pub mod story;
pub mod time;

// 0.2.0 pure core: progress, economy, home, performances, facts, machine, LAN diagnostics, panel, update.
pub mod unlock;
pub mod stickers;
pub mod quests;
pub mod wardrobe;
pub mod house;
pub mod diary;
pub mod performance;
pub mod pomodoro;
pub mod machine;
pub mod facts;
pub mod petmode;
pub mod lan_diag;
pub mod smooth;
pub mod economy;
pub mod shop;
pub mod skins;
pub mod pots;
pub mod settings;
pub mod config_edit;
pub mod update;
pub mod panel;

// Data, persistence, text.
pub mod config;
pub mod dialogue;
pub mod log;
pub mod memory;
pub mod paths;

// Drawing (pure, tiny-skia only).
pub mod bubble;
pub mod cast;
pub mod character;
pub mod entrance;
pub mod render;

// Win32 shell.
pub mod autostart;
pub mod overlay;
pub mod sound;
pub mod tray;
pub mod win;

// Orchestration: world, director, show, stage, app.
pub mod app;
pub mod demo;
pub mod director;
pub mod show;
pub mod stage;
pub mod world;

/// Process entry point called by `main.rs`.
pub fn run() {
    app::run()
}
