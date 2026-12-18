//! The world's side of coworker play (docs/arch/architecture.md § Hàng xóm): acting on a panel or tray request, answering social
//! datagrams, the shared tree's watering and gossip, the visit timer and Giọt's own tease once a day. The wire and the tree's
//! rules live in `coworker`; this file only decides and queues `SocialShow`s and `Effect::LanSend`s.

use super::{Core, World};
use crate::coworker::{self, CoworkerAct, NewsKind, SharedTree, SocialBody, SocialGate, SocialMsg, SocialShow, TeaseKind, EVERYONE, TEASE_COOLDOWN_MS, TREE_PLANTS, VISIT_AWAY_MS};
use crate::economy::EarnSource;
use crate::quests::QuestMetric;
use crate::director::ShowRequest;
use crate::frame::{Effect, LanInbox};
use crate::lan::SelfId;
use crate::scheduler::TickInput;
use crate::time::LocalDateTime;

/// Shows waiting for a free stage, at most this many (older ones go first when full).
const SOCIAL_QUEUE_MAX: usize = 4;

/// RAM-only coworker state.
#[derive(Clone, Debug, Default)]
pub(crate) struct CoworkRun {
    pub gate: SocialGate,
    /// (nick, mono ms) of our last tease to each neighbor.
    last_tease: Vec<(String, u64)>,
    /// Our Giọt is at `.0`'s until mono ms `.1`.
    pub away: Option<(String, u64)>,
    /// Shows from what a coworker did, played when the moment allows (`World::social_ready`).
    pub queue: std::collections::VecDeque<SocialShow>,
    /// Shows answering what the user just did (a tease sent, Giọt leaving for a visit, an act refused): played as soon as
    /// the stage is free, never held back.
    pub mine: std::collections::VecDeque<SocialShow>,
    /// Lines for the tab's "Gần đây", newest last, at most `RECENT_MAX`.
    recent: std::collections::VecDeque<String>,
    /// "Rời cây chung" was clicked once: the next click leaves (any other act, or closing the notebook, disarms it).
    pub leave_armed: bool,
}

/// Lines kept for "Gần đây".
const RECENT_MAX: usize = 8;

impl Core {
    /// The day of the last day step.
    fn today(&self) -> crate::time::Date {
        self.day.unwrap_or(self.last_drift.date)
    }

    /// What the "Hàng xóm" tab shows besides memory.
    pub fn coworker_view(&self) -> crate::panel::CoworkerView {
        crate::panel::CoworkerView {
            lan_on: self.cfg.lan_active(),
            ready: self.lan_ready(),
            neighbors: self.neighbors.sorted_by_nick().into_iter().map(|n| (n.packet.nick.clone(), n.packet.cups, n.packet.goal)).collect(),
            away: self.cowork.away.as_ref().map(|(host, _)| host.clone()),
            recent: self.cowork.recent.iter().rev().cloned().collect(),
            waiting: self.cowork.queue.len() + self.cowork.mine.len(),
            leave_armed: self.cowork.leave_armed,
        }
    }

    /// One line in "Gần đây", stamped with the time of the last Tick.
    fn note(&mut self, line: String) {
        let r = &mut self.cowork.recent;
        r.push_back(format!("{} {line}", self.last_drift.time));
        while r.len() > RECENT_MAX {
            r.pop_front();
        }
    }

    /// Our nickname as the room sees it; empty when unset.
    pub fn my_nick(&self) -> String {
        coworker::my_nick(&self.cfg.lan.nickname)
    }

    /// True while the socket is open and we have a name to sign with.
    pub fn lan_ready(&self) -> bool {
        self.demo.is_none() && self.lan_open.is_some() && !self.my_nick().is_empty()
    }

    fn send_social(&mut self, to: &str, body: SocialBody) -> bool {
        if !self.lan_ready() {
            return false;
        }
        let msg = SocialMsg { from: self.my_nick(), to: to.to_string(), body };
        self.effects.push(Effect::LanSend(coworker::encode_social(&self.cfg.lan.room, &msg)));
        true
    }

    /// Queues the answer to the user's own act (`CoworkRun::mine`).
    pub fn queue_own(&mut self, show: SocialShow) {
        let q = &mut self.cowork.mine;
        if self.demo.is_some() || q.contains(&show) {
            return;
        }
        if q.len() >= SOCIAL_QUEUE_MAX {
            q.pop_front();
        }
        q.push_back(show);
    }

    pub fn queue_social(&mut self, show: SocialShow) {
        if self.demo.is_some() {
            return;
        }
        let q = &mut self.cowork.queue;
        // The same invitation (or line) clicked twice waits once.
        if q.contains(&show) {
            return;
        }
        // Teases that pile up while Giọt is busy become one appearance: the first teaser, and the others named along.
        if let SocialShow::Teased { from: newcomer, .. } = &show {
            if let Some(SocialShow::Teased { from, also, .. }) = q.iter_mut().find(|s| matches!(s, SocialShow::Teased { .. })) {
                if newcomer != from && !also.contains(newcomer) {
                    also.push(newcomer.clone());
                }
                return;
            }
        }
        if q.len() >= SOCIAL_QUEUE_MAX {
            q.pop_front();
        }
        q.push_back(show);
    }

    /// Sends a tease to `to` (an online neighbor, not within `TEASE_COOLDOWN_MS` of the last one); true when it went out.
    pub fn tease(&mut self, to: &str, kind: TeaseKind, mono_ms: u64) -> bool {
        let fresh = self.cowork.last_tease.iter().all(|(n, at)| n != to || mono_ms.saturating_sub(*at) >= TEASE_COOLDOWN_MS);
        if !fresh || self.neighbors.find(to).is_none() || !self.send_social(to, SocialBody::Tease(kind)) {
            return false;
        }
        self.note(format!("Bạn → {to}: {}", kind.label_vi()));
        self.cowork.last_tease.retain(|(n, _)| n != to);
        self.cowork.last_tease.push((to.to_string(), mono_ms));
        self.memory.coworker.teases_sent = self.memory.coworker.teases_sent.saturating_add(1);
        let today = self.today();
        self.quest_event(QuestMetric::Teases, 1, today);
        self.save();
        true
    }

    /// Seconds until we may tease `to` again (0 = now).
    pub fn tease_wait_s(&self, to: &str, mono_ms: u64) -> u64 {
        self.cowork.last_tease.iter().find(|(n, _)| n == to).map_or(0, |(_, at)| TEASE_COOLDOWN_MS.saturating_sub(mono_ms.saturating_sub(*at)) / 1000)
    }

    /// The shared tree gossip: our copy to everyone, while it has someone to share with.
    fn send_tree(&mut self) {
        let Some(tree) = self.memory.coworker.tree.clone() else { return };
        if tree.members.len() > 1 || !self.memory.coworker.invited.is_empty() {
            self.send_social(EVERYONE, SocialBody::Tree(tree));
        }
    }

    /// A cup counts as one watering of the shared tree too.
    pub fn water_shared_tree(&mut self) {
        let me = self.my_nick();
        if me.is_empty() {
            return;
        }
        let Some(tree) = self.memory.coworker.tree.as_mut() else { return };
        let before = (tree.stage(), tree.seasons());
        if tree.water(&me) && (tree.stage(), tree.seasons()) != before && tree.seasons() == before.1 && self.cfg.lan_active() {
            let line = format!("Cây {} chung lớn thêm một chút rồi nè!", tree.plant_now().name_vi());
            self.queue_social(SocialShow::Tree { text: line, fruit: None });
        }
        self.settle_tree_harvests();
    }

    /// Pays every season of the shared tree that ripened since this copy last looked: dew, a fruit in the basket and a line;
    /// every member's copy does the same at the same watering, so the room harvests together without telling each other.
    fn settle_tree_harvests(&mut self) {
        let Some(tree) = self.memory.coworker.tree.clone() else { return };
        let c = &mut self.memory.coworker;
        if tree.seasons() <= c.tree_harvested {
            return;
        }
        let mut picked = Vec::new();
        while c.tree_harvested < tree.seasons() {
            picked.push(tree.plant_of(c.tree_harvested));
            c.tree_harvested += 1;
            c.tree_harvests = c.tree_harvests.saturating_add(1);
        }
        let today = self.today();
        for plant in &picked {
            self.memory.garden.add_to_basket(*plant, 1);
            self.earn(EarnSource::Harvest, today);
        }
        let last = picked.last().map_or("cây", |p| p.name_vi());
        let line = format!("Cây {last} chung chín rồi! Cả nhóm cùng hái, Giọt bỏ một quả vào giỏ. Giờ cả nhóm gieo cây {} mới nha.", tree.plant_now().name_vi());
        self.queue_social(SocialShow::Tree { text: line, fruit: picked.last().copied() });
        self.save();
    }

    /// One social datagram that passed `Neighbors::accept_social`.
    fn on_social(&mut self, msg: SocialMsg) {
        let me = self.my_nick();
        let from = msg.from.clone();
        match msg.body {
            SocialBody::Tease(kind) => {
                self.note(format!("{from} → bạn: {}", kind.label_vi()));
                self.memory.coworker.teases_got = self.memory.coworker.teases_got.saturating_add(1);
                self.save();
                self.queue_social(SocialShow::Teased { from, kind, also: Vec::new() });
            }
            SocialBody::Visit => {
                self.note(format!("{from} → bạn: Sang chơi"));
                self.queue_social(SocialShow::VisitIn { from });
            }
            SocialBody::TreeInvite { owner, seed, plant } => match &self.memory.coworker.tree {
                Some(t) if t.same(&owner, seed) => {}
                Some(_) => {
                    self.send_social(&from, SocialBody::TreeBusy);
                }
                None => {
                    self.note(format!("{from} → bạn: Rủ trồng cây chung"));
                    let tree = SharedTree::new(&owner, seed, plant);
                    self.queue_social(SocialShow::TreeInvite { from, tree });
                }
            },
            SocialBody::TreeBusy => self.queue_social(SocialShow::news(format!("{from} đang nuôi cây chung với nhóm khác rồi, rủ người khác nha."), NewsKind::Busy)),
            SocialBody::Tree(theirs) => {
                let c = &mut self.memory.coworker;
                let Some(mine) = c.tree.as_mut() else {
                    // We are listed in a tree but lost our copy (another PC, a reset): take it back, without paying its past seasons
                    // again. Not the tree we chose to leave: its members still list us.
                    let left = c.left_tree.as_ref().is_some_and(|(owner, seed)| theirs.same(owner, *seed));
                    if !me.is_empty() && theirs.has(&me) && !left {
                        c.tree_harvested = theirs.seasons();
                        c.tree_unsynced = false;
                        c.tree = Some(theirs);
                        self.save();
                    }
                    return;
                };
                if !mine.same(&theirs.owner, theirs.seed) {
                    return;
                }
                let before: Vec<String> = mine.members.iter().map(|m| m.nick.clone()).collect();
                let invited = c.invited.clone();
                let owner = mine.owner.clone();
                // Newcomers: people we invited, anyone the tree's owner already let in, or the sender itself (a member who changed nickname keeps
                // watering under the new one; the old entry stays with its count, so nothing is counted twice).
                let may = |nick: &str| invited.iter().any(|n| n == nick) || (from == owner && theirs.has(nick)) || nick == from;
                let changed = mine.merge(&theirs, may);
                let joined: Vec<String> = mine.members.iter().map(|m| m.nick.clone()).filter(|n| !before.contains(n)).collect();
                let plant = mine.plant_now().name_vi();
                let seasons = mine.seasons();
                // Just joined: the room's first copy tells how many seasons were picked before we came; those are not ours to pay.
                let synced_now = std::mem::take(&mut c.tree_unsynced);
                if synced_now {
                    c.tree_harvested = c.tree_harvested.max(seasons);
                }
                if changed {
                    c.invited.retain(|n| !joined.contains(n));
                    for nick in joined.into_iter().filter(|n| *n != me) {
                        self.queue_social(SocialShow::news(format!("{nick} đã vào trồng cây {plant} chung với Giọt rồi!"), NewsKind::Joined));
                    }
                    self.settle_tree_harvests();
                }
                if changed || synced_now {
                    self.save();
                }
            }
        }
    }

    /// The social datagrams of `inbox` (after its status packets, so a neighbor who just came online is known).
    pub(super) fn coworker_receive(&mut self, mono_ms: u64, inbox: &LanInbox) {
        let me = SelfId { nick: self.cfg.lan.nickname.clone(), ips: inbox.own_ips.clone(), nets: inbox.nets.clone() };
        for (src, bytes) in inbox.datagrams.iter().filter(|(_, b)| b.starts_with(coworker::SOCIAL_PREFIX)) {
            let mut gate = std::mem::take(&mut self.cowork.gate);
            let verdict = self.neighbors.accept_social(*src, bytes, &self.cfg.lan.room, &me, &mut gate, mono_ms);
            self.cowork.gate = gate;
            if let Ok(Some(msg)) = verdict {
                self.on_social(msg);
            }
        }
    }

    /// The coworker half of a Tick, after the datagrams: tree gossip and Giọt's own tease.
    pub(super) fn coworker_tick(&mut self, now: LocalDateTime, mono_ms: u64, sent_status: bool) {
        if sent_status {
            self.send_tree();
        }
        let auto_ok = self.cfg.behavior.ambient_moments && self.memory.coworker.auto_tease_day != Some(now.date) && self.cowork.away.is_none();
        if auto_ok && !self.neighbors.is_empty() && self.rng.f64() < coworker::AUTO_TEASE_CHANCE {
            let nicks: Vec<String> = self.neighbors.sorted_by_nick().into_iter().map(|n| n.packet.nick.clone()).collect();
            let to = nicks[self.rng.usize(..nicks.len())].clone();
            let kind = TeaseKind::ALL[self.rng.usize(..TeaseKind::ALL.len())];
            if self.tease(&to, kind, mono_ms) {
                self.memory.coworker.auto_tease_day = Some(now.date);
                self.save();
                self.queue_social(SocialShow::TeaseSent { to, kind, auto: true });
            }
        }
    }

    /// Brings Giọt home once the visit is over (also when the LAN went off meanwhile).
    pub(super) fn visit_tick(&mut self, mono_ms: u64) {
        if let Some((host, back_at)) = self.cowork.away.clone() {
            if mono_ms >= back_at {
                self.cowork.away = None;
                self.queue_social(SocialShow::VisitHome { from: host });
            }
        }
    }

    /// A panel or tray request. Returns the line to show when it could not be done.
    pub fn coworker_act(&mut self, act: CoworkerAct, mono_ms: u64) -> Option<String> {
        let armed = std::mem::take(&mut self.cowork.leave_armed);
        if !self.lan_ready() && act != CoworkerAct::LeaveTree {
            return Some("Bật \"Sang nhà hàng xóm (LAN)\" và đặt Nickname trong Cài đặt trước nha.".to_string());
        }
        match act {
            CoworkerAct::Tease { to, kind } => {
                if self.tease(&to, kind, mono_ms) {
                    self.queue_own(SocialShow::TeaseSent { to, kind, auto: false });
                    None
                } else if self.neighbors.find(&to).is_none() {
                    Some(format!("{to} vừa offline mất rồi."))
                } else {
                    Some(format!("Vừa trêu {to} xong, đợi {} giây nữa nha.", self.tease_wait_s(&to, mono_ms).max(1)))
                }
            }
            CoworkerAct::Visit { to } => {
                if let Some((host, _)) = &self.cowork.away {
                    return Some(format!("Giọt còn đang ở chỗ {host} mà."));
                }
                if self.neighbors.find(&to).is_none() || !self.send_social(&to, SocialBody::Visit) {
                    return Some(format!("{to} vừa offline mất rồi."));
                }
                self.note(format!("Bạn → {to}: Sang chơi"));
                self.cowork.away = Some((to.clone(), mono_ms + VISIT_AWAY_MS));
                self.memory.coworker.visits_out = self.memory.coworker.visits_out.saturating_add(1);
                let today = self.today();
                self.quest_event(QuestMetric::VisitsOut, 1, today);
                self.save();
                self.queue_own(SocialShow::VisitOut { to });
                None
            }
            CoworkerAct::InviteTree { to } => {
                if self.neighbors.find(&to).is_none() {
                    return Some(format!("{to} vừa offline mất rồi."));
                }
                if self.memory.coworker.tree.as_ref().is_some_and(|t| t.has(&to)) {
                    return Some(format!("{to} đã trồng chung cây này rồi."));
                }
                if self.memory.coworker.tree.as_ref().is_some_and(|t| t.members.len() >= coworker::TREE_MEMBERS_MAX) {
                    return Some("Cây chung đủ người rồi.".to_string());
                }
                let me = self.my_nick();
                if self.memory.coworker.tree.is_none() {
                    let plant = TREE_PLANTS[self.rng.usize(..TREE_PLANTS.len())];
                    let seed = self.rng.u32(1..);
                    self.memory.coworker.tree = Some(SharedTree::new(&me, seed, plant));
                    self.memory.coworker.tree_harvested = 0;
                }
                let tree = self.memory.coworker.tree.clone()?;
                self.memory.coworker.invite(&to);
                self.note(format!("Bạn → {to}: Rủ trồng cây chung"));
                self.save();
                self.send_social(&to, SocialBody::TreeInvite { owner: tree.owner.clone(), seed: tree.seed, plant: tree.plant });
                self.queue_own(SocialShow::news(format!("Giọt đã rủ {to} trồng cây {} chung, chờ {to} gật đầu nha!", tree.plant_now().name_vi()), NewsKind::InviteSent));
                None
            }
            // Two clicks: the first only turns the button into "Bấm lần nữa để rời".
            CoworkerAct::LeaveTree if !armed => {
                self.cowork.leave_armed = self.memory.coworker.tree.is_some();
                None
            }
            CoworkerAct::LeaveTree => {
                let c = &mut self.memory.coworker;
                let plant = c.tree.as_ref().map(|t| t.plant_now().name_vi());
                c.left_tree = c.tree.take().map(|t| (t.owner, t.seed));
                c.tree_harvested = 0;
                c.tree_unsynced = false;
                c.invited.clear();
                self.save();
                if let Some(plant) = plant {
                    self.queue_own(SocialShow::news(format!("Giọt rời cây {plant} chung rồi. Tạm biệt cây nha, tạm biệt cả nhóm!"), NewsKind::Left));
                }
                None
            }
        }
    }

    /// [Trồng chung!]: we join `tree` (the invitation's copy, the owner alone) and tell the room. False when we could not:
    /// no nickname, or we raise a tree already (this one, from an invitation answered twice, or another one since).
    pub fn join_tree(&mut self, tree: SharedTree) -> bool {
        let me = self.my_nick();
        let mut tree = tree;
        if me.is_empty() || self.memory.coworker.tree.is_some() || tree.has(&me) || !tree.water(&me) {
            return false;
        }
        if let Some(m) = tree.members.iter_mut().find(|m| m.nick == me) {
            m.waterings = 0;
        }
        let c = &mut self.memory.coworker;
        c.tree_harvested = tree.seasons();
        // The invitation knows nothing of the seasons already picked; the first copy from the room settles them (`on_social`).
        c.tree_unsynced = true;
        c.left_tree = None;
        c.tree = Some(tree);
        c.invited.clear();
        self.save();
        self.send_tree_now();
        true
    }

    fn send_tree_now(&mut self) {
        if let Some(tree) = self.memory.coworker.tree.clone() {
            self.send_social(EVERYONE, SocialBody::Tree(tree));
        }
    }
}

impl World {
    /// A coworker action from the panel or the tray; a refusal becomes a short remark from Giọt.
    pub fn coworker(&mut self, act: CoworkerAct, now: LocalDateTime, mono_ms: u64) -> Vec<Effect> {
        self.core.day_step(now);
        if let Some(why) = self.core.coworker_act(act, mono_ms) {
            self.core.queue_own(SocialShow::news(why, NewsKind::Refused));
        }
        self.social_ready(None);
        self.sync(now);
        self.core.take_effects()
    }

    /// The LAN poll between Ticks (the shell drains the socket every `LAN_POLL_MS`): reads the datagrams at once, so a
    /// coworker's tease shows within seconds instead of at the next Tick.
    pub fn on_lan(&mut self, inbox: &LanInbox, now: LocalDateTime, mono_ms: u64) -> Vec<Effect> {
        if inbox.datagrams.is_empty() || self.core.demo.is_some() || !self.core.cfg.lan_active() {
            return Vec::new();
        }
        self.last_mono_ms = mono_ms;
        self.core.lan_receive(mono_ms, inbox);
        // The clock moves on between Ticks; the rest of the snapshot (idle, lock, fullscreen) is at most a Tick old.
        let tick = self.last_tick.map(|t| TickInput { now, ..t });
        self.social_ready(tick.as_ref());
        self.sync(now);
        self.core.take_effects()
    }

    /// Starts the next waiting social show when the stage is free. The answer to the user's own act goes first and is never
    /// held back; a coworker's act needs `tick` (the last Tick's snapshot) and a moment that allows it.
    pub(super) fn social_ready(&mut self, tick: Option<&TickInput>) {
        if self.show.is_some() || self.pending.is_some() || self.core.is_trip_day(self.last_now.date) {
            return;
        }
        if let Some(show) = self.core.cowork.mine.pop_front() {
            self.pending = Some(ShowRequest::Social(show));
            return;
        }
        // Not while the Pomodoro focuses, the screen is locked or nobody is at it, paused, under a fullscreen app, off shift,
        // or in the minute before a reminder. Unlike reminders, an open notebook, pet mode or the Pomodoro companion on screen
        // does not hold it back (a coworker is waiting for the answer, often with the "Hàng xóm" tab open).
        let Some(input) = tick else { return };
        if self.core.cowork.queue.is_empty() || self.core.focusing() {
            return;
        }
        let c = &self.core;
        let (sched, beh) = (&c.memory.scheduler, &c.cfg.behavior);
        // An overdue reminder held back (by the open notebook, say) does not count.
        let coming = sched.next_remind.is_some_and(|at| (0..coworker::SOCIAL_REMIND_LEAD_S).contains(&input.now.seconds_until(at)));
        let on_shift = matches!(crate::scheduler::work_phase(&c.cfg.schedule, input.now), crate::scheduler::WorkPhase::Working | crate::scheduler::WorkPhase::Lunch);
        let held = crate::scheduler::is_away(beh, input) || sched.is_paused(input.now) || (beh.respect_fullscreen && input.busy) || !on_shift || coming;
        if held {
            return;
        }
        if let Some(show) = self.core.cowork.queue.pop_front() {
            self.pending = Some(ShowRequest::Social(show));
        }
    }
}
