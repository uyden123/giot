//! The world's side of coworker play (docs/arch/architecture.md § Hàng xóm): acting on a panel or tray request, answering social
//! datagrams, the shared tree's watering and gossip, the visit timer and Giọt's own tease once a day. The wire and the tree's
//! rules live in `coworker`; this file only decides and queues `SocialShow`s and `Effect::LanSend`s.

use super::{Core, World};
use crate::coworker::{self, CoworkerAct, SharedTree, SocialBody, SocialGate, SocialMsg, SocialShow, TeaseKind, EVERYONE, TEASE_COOLDOWN_MS, TREE_PLANTS, VISIT_AWAY_MS};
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
    pub queue: std::collections::VecDeque<SocialShow>,
    /// Lines for the tab's "Gần đây", newest last, at most `RECENT_MAX`.
    recent: std::collections::VecDeque<String>,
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
            waiting: self.cowork.queue.len(),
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

    pub fn queue_social(&mut self, show: SocialShow) {
        if self.demo.is_some() {
            return;
        }
        let q = &mut self.cowork.queue;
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
            self.queue_social(SocialShow::News(line));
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
        self.queue_social(SocialShow::News(line));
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
            SocialBody::TreeBusy => self.queue_social(SocialShow::News(format!("{from} đang nuôi cây chung với nhóm khác rồi, rủ người khác nha."))),
            SocialBody::Tree(theirs) => {
                let c = &mut self.memory.coworker;
                match c.tree.as_mut() {
                    Some(mine) => {
                        let before: Vec<String> = mine.members.iter().map(|m| m.nick.clone()).collect();
                        let invited = c.invited.clone();
                        let owner = mine.owner.clone();
                        // Newcomers: people we invited, anyone the tree's owner already let in, or the sender itself (a member who changed nickname keeps
                        // watering under the new one; the old entry stays with its count, so nothing is counted twice).
                        let may = |nick: &str| invited.iter().any(|n| n == nick) || (from == owner && theirs.has(nick)) || nick == from;
                        if mine.merge(&theirs, may) {
                            let joined: Vec<String> = mine.members.iter().map(|m| m.nick.clone()).filter(|n| !before.contains(n)).collect();
                            c.invited.retain(|n| !joined.contains(n));
                            let plant = mine.plant.name_vi();
                            for nick in joined.into_iter().filter(|n| *n != me) {
                                self.queue_social(SocialShow::News(format!("{nick} đã vào trồng cây {plant} chung với Giọt rồi!")));
                            }
                            self.save();
                            self.settle_tree_harvests();
                        }
                    }
                    // We are listed in a tree but lost our copy (another PC, a reset): take it back, without paying its past seasons again.
                    None if !me.is_empty() && theirs.has(&me) => {
                        c.tree_harvested = theirs.seasons();
                        c.tree = Some(theirs);
                        self.save();
                    }
                    None => {}
                }
            }
        }
    }

    /// The LAN half of a Tick, after the status packets: social datagrams, the visit timer, tree gossip and Giọt's own tease.
    pub(super) fn coworker_tick(&mut self, now: LocalDateTime, mono_ms: u64, inbox: &LanInbox, sent_status: bool) {
        let me = SelfId { nick: self.cfg.lan.nickname.clone(), ips: inbox.own_ips.clone(), nets: inbox.nets.clone() };
        for (src, bytes) in inbox.datagrams.iter().filter(|(_, b)| b.starts_with(coworker::SOCIAL_PREFIX)) {
            let mut gate = std::mem::take(&mut self.cowork.gate);
            let verdict = self.neighbors.accept_social(*src, bytes, &self.cfg.lan.room, &me, &mut gate, mono_ms);
            self.cowork.gate = gate;
            if let Ok(Some(msg)) = verdict {
                self.on_social(msg);
            }
        }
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
        if !self.lan_ready() && act != CoworkerAct::LeaveTree {
            return Some("Bật \"Sang nhà hàng xóm (LAN)\" và đặt Nickname trong Cài đặt trước nha.".to_string());
        }
        match act {
            CoworkerAct::Tease { to, kind } => {
                if self.tease(&to, kind, mono_ms) {
                    self.queue_social(SocialShow::TeaseSent { to, kind, auto: false });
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
                self.queue_social(SocialShow::VisitOut { to });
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
                self.queue_social(SocialShow::News(format!("Giọt đã rủ {to} trồng cây {} chung, chờ {to} gật đầu nha!", tree.plant_now().name_vi())));
                None
            }
            CoworkerAct::LeaveTree => {
                self.memory.coworker.tree = None;
                self.memory.coworker.tree_harvested = 0;
                self.memory.coworker.invited.clear();
                self.save();
                None
            }
        }
    }

    /// [Trồng chung!]: we join `tree` and tell the room.
    pub fn join_tree(&mut self, tree: SharedTree) {
        let me = self.my_nick();
        let mut tree = tree;
        if me.is_empty() || !tree.water(&me) {
            return;
        }
        if let Some(m) = tree.members.iter_mut().find(|m| m.nick == me) {
            m.waterings = 0;
        }
        self.memory.coworker.tree_harvested = tree.seasons();
        self.memory.coworker.tree = Some(tree);
        self.memory.coworker.invited.clear();
        self.save();
        self.send_tree_now();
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
            self.core.queue_social(SocialShow::News(why));
        }
        self.social_ready(None);
        self.sync(now);
        self.core.take_effects()
    }

    /// Starts the next waiting social show when the stage is free and the moment allows it (`tick`: the scheduler's interrupt rules; `None` = the user just acted).
    pub(super) fn social_ready(&mut self, tick: Option<&TickInput>) {
        if self.show.is_some() || self.pending.is_some() || self.core.focusing() || self.core.is_trip_day(self.last_now.date) {
            return;
        }
        // On a Tick: not while the screen is locked or nobody is at it, paused, under a fullscreen app, off shift, or within
        // `SOCIAL_REMIND_GAP_MIN` of a reminder. Unlike reminders, an open notebook, pet mode or the Pomodoro companion on screen
        // does not hold it back (a coworker is waiting for the answer, often with the "Hàng xóm" tab open).
        if let Some(input) = tick {
            let c = &self.core;
            let (sched, beh) = (&c.memory.scheduler, &c.cfg.behavior);
            // A reminder just shown, or one due in the next minutes; an overdue one held back (by the open notebook, say) does not count.
            let gap = coworker::SOCIAL_REMIND_GAP_MIN * 60;
            let just_shown = sched.last_remind.is_some_and(|at| (0..gap).contains(&at.seconds_until(input.now)));
            let coming = sched.next_remind.is_some_and(|at| (0..gap).contains(&input.now.seconds_until(at)));
            let near = just_shown || coming;
            let on_shift = matches!(crate::scheduler::work_phase(&c.cfg.schedule, input.now), crate::scheduler::WorkPhase::Working | crate::scheduler::WorkPhase::Lunch);
            let held = crate::scheduler::is_away(beh, input) || sched.is_paused(input.now) || (beh.respect_fullscreen && input.busy) || !on_shift || near;
            if held {
                return;
            }
        }
        if let Some(show) = self.core.cowork.queue.pop_front() {
            self.pending = Some(ShowRequest::Social(show));
        }
    }
}
