//! "Bạn có biết?": about 3000 verified fun facts over 23 topics (docs/arch/architecture.md § Fun facts).
//! Storage: `assets/facts.tsv` (`topic_id<TAB>fact` per line, UTF-8, LF, about 400 KB) is embedded as a plain `&'static str`; it lives in the exe image and is paged in only when read, so idle RAM does not carry it.
//! `FactDeck` indexes the line starts (12 KB) only while a fact is being picked. The file is append-only: new facts go at the end, nothing is reordered or removed.
//! The seen set is a bit per line stored as a hex string in `memory.facts` (about 780 characters for 3094 facts) with a fingerprint of the lines it covers, so an edited file never marks the wrong facts as seen.

use crate::tuning::{FACT_LIKE_CAP, FACT_LIKE_WEIGHT, FACT_TOPIC_COUNT};
use serde::{Deserialize, Serialize};

pub const FACTS_TSV: &str = include_str!("../assets/facts.tsv");

/// The 23 topics, in the order of `ALL`; the wire id is the first TSV column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactTopic {
    Nuoc,
    VietNam,
    LichSu,
    DiaLy,
    VuTru,
    ThucVat,
    DongVat,
    AmThuc,
    KhoaHoc,
    Bien,
    CoThe,
    PhatMinh,
    NgheThuat,
    TraiDat,
    NgonNgu,
    ConTrung,
    MayTinh,
    KyLa,
    ToanHoc,
    TheThao,
    NaoBo,
    Chim,
    ThoiTiet,
}

impl FactTopic {
    pub const ALL: [FactTopic; FACT_TOPIC_COUNT] = [
        FactTopic::Nuoc,
        FactTopic::VietNam,
        FactTopic::LichSu,
        FactTopic::DiaLy,
        FactTopic::VuTru,
        FactTopic::ThucVat,
        FactTopic::DongVat,
        FactTopic::AmThuc,
        FactTopic::KhoaHoc,
        FactTopic::Bien,
        FactTopic::CoThe,
        FactTopic::PhatMinh,
        FactTopic::NgheThuat,
        FactTopic::TraiDat,
        FactTopic::NgonNgu,
        FactTopic::ConTrung,
        FactTopic::MayTinh,
        FactTopic::KyLa,
        FactTopic::ToanHoc,
        FactTopic::TheThao,
        FactTopic::NaoBo,
        FactTopic::Chim,
        FactTopic::ThoiTiet,
    ];

    pub fn index(self) -> usize {
        FactTopic::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }

    /// The TSV topic id.
    pub fn as_str(self) -> &'static str {
        match self {
            FactTopic::Nuoc => "nuoc",
            FactTopic::VietNam => "viet_nam",
            FactTopic::LichSu => "lich_su",
            FactTopic::DiaLy => "dia_ly",
            FactTopic::VuTru => "vu_tru",
            FactTopic::ThucVat => "thuc_vat",
            FactTopic::DongVat => "dong_vat",
            FactTopic::AmThuc => "am_thuc",
            FactTopic::KhoaHoc => "khoa_hoc",
            FactTopic::Bien => "bien",
            FactTopic::CoThe => "co_the",
            FactTopic::PhatMinh => "phat_minh",
            FactTopic::NgheThuat => "nghe_thuat",
            FactTopic::TraiDat => "trai_dat",
            FactTopic::NgonNgu => "ngon_ngu",
            FactTopic::ConTrung => "con_trung",
            FactTopic::MayTinh => "may_tinh",
            FactTopic::KyLa => "ky_la",
            FactTopic::ToanHoc => "toan_hoc",
            FactTopic::TheThao => "the_thao",
            FactTopic::NaoBo => "nao_bo",
            FactTopic::Chim => "chim",
            FactTopic::ThoiTiet => "thoi_tiet",
        }
    }

    pub fn parse(id: &str) -> Option<FactTopic> {
        FactTopic::ALL.into_iter().find(|t| t.as_str() == id)
    }

    /// The topic's name on the card.
    pub fn name_vi(self) -> &'static str {
        match self {
            FactTopic::Nuoc => "Nước",
            FactTopic::VietNam => "Việt Nam",
            FactTopic::LichSu => "Lịch sử",
            FactTopic::DiaLy => "Địa lý",
            FactTopic::VuTru => "Vũ trụ",
            FactTopic::ThucVat => "Thực vật",
            FactTopic::DongVat => "Động vật",
            FactTopic::AmThuc => "Ẩm thực",
            FactTopic::KhoaHoc => "Khoa học",
            FactTopic::Bien => "Biển",
            FactTopic::CoThe => "Cơ thể",
            FactTopic::PhatMinh => "Phát minh",
            FactTopic::NgheThuat => "Nghệ thuật",
            FactTopic::TraiDat => "Trái Đất",
            FactTopic::NgonNgu => "Ngôn ngữ",
            FactTopic::ConTrung => "Côn trùng",
            FactTopic::MayTinh => "Máy tính",
            FactTopic::KyLa => "Kỳ lạ",
            FactTopic::ToanHoc => "Toán học",
            FactTopic::TheThao => "Thể thao",
            FactTopic::NaoBo => "Não bộ",
            FactTopic::Chim => "Chim",
            FactTopic::ThoiTiet => "Thời tiết",
        }
    }
}

/// One fact picked for the card; `index` is its zero-based line in `facts.tsv`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub index: u32,
    pub topic: FactTopic,
    pub text: String,
}

const FNV_OFFSET: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;

fn fnv1a(hash: u32, bytes: &[u8]) -> u32 {
    bytes.iter().fold(hash, |h, b| (h ^ u32::from(*b)).wrapping_mul(FNV_PRIME))
}

/// The file's text plus line starts. Short-lived: `next_fact` builds and drops it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FactDeck {
    text: &'static str,
    starts: Vec<u32>,
}

impl FactDeck {
    /// Indexes `FACTS_TSV`.
    pub fn load() -> Result<FactDeck, String> {
        FactDeck::parse(FACTS_TSV)
    }

    /// Indexes TSV text; errors on a line without a TAB or with an unknown topic id.
    pub fn parse(text: &'static str) -> Result<FactDeck, String> {
        let mut starts = Vec::new();
        let mut at = 0usize;
        for (n, raw) in text.split_inclusive('\n').enumerate() {
            let (topic, fact) = raw.trim_end_matches(['\n', '\r']).split_once('\t').ok_or_else(|| format!("facts line {} has no TAB", n + 1))?;
            FactTopic::parse(topic).ok_or_else(|| format!("facts line {}: unknown topic {topic:?}", n + 1))?;
            if fact.trim().is_empty() {
                return Err(format!("facts line {} is empty", n + 1));
            }
            starts.push(u32::try_from(at).map_err(|_| "facts file too large".to_string())?);
            at += raw.len();
        }
        Ok(FactDeck { text, starts })
    }

    pub fn len(&self) -> usize {
        self.starts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.starts.is_empty()
    }

    fn line(&self, index: usize) -> Option<&str> {
        let start = *self.starts.get(index)? as usize;
        let end = self.starts.get(index + 1).map_or(self.text.len(), |e| *e as usize);
        self.text.get(start..end).map(|l| l.trim_end_matches(['\n', '\r']))
    }

    /// Line `index` as (topic, text).
    pub fn get(&self, index: usize) -> Option<(FactTopic, &str)> {
        let (topic, fact) = self.line(index)?.split_once('\t')?;
        Some((FactTopic::parse(topic)?, fact))
    }

    /// FNV-1a 32-bit over the first `n` lines (each followed by `\n`): the fingerprint `FactsLog::reconcile` compares.
    pub fn anchor(&self, n: usize) -> u32 {
        (0..n.min(self.len())).filter_map(|i| self.line(i)).fold(FNV_OFFSET, |h, line| fnv1a(fnv1a(h, line.as_bytes()), b"\n"))
    }
}

/// `memory.toml [facts]`. Writers: the methods below.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FactsLog {
    /// Bit i (nibble i / 4, bit i % 4 of the hex digit) = line i was told. Lowercase hex, `seen_len` bits.
    pub seen: String,
    /// Number of lines the `seen` bits cover.
    pub seen_len: u32,
    /// `FactDeck::anchor(seen_len)` when `seen` was last written.
    pub anchor: u32,
    /// [Hay quá!] count per topic, `FactTopic::ALL` order (shorter lists read as zero).
    pub likes: Vec<u16>,
    /// Times every fact had been told and the cycle restarted.
    pub cycles: u32,
}

fn nibbles_for(bits: usize) -> usize {
    bits.div_ceil(4)
}

impl FactsLog {
    /// Aligns the log with `deck`: when the fingerprint of the first `seen_len` lines no longer matches (or the deck is shorter), the seen set is cleared; when the deck grew, the new lines are unseen.
    pub fn reconcile(&mut self, deck: &FactDeck) {
        let covered = self.seen_len as usize;
        let well_formed = self.seen.len() == nibbles_for(covered) && self.seen.bytes().all(|b| b.is_ascii_hexdigit());
        if covered > deck.len() || !well_formed || self.anchor != deck.anchor(covered) {
            self.clear_seen();
        }
    }

    fn clear_seen(&mut self) {
        self.seen.clear();
        self.seen_len = 0;
        self.anchor = 0;
    }

    pub fn is_seen(&self, index: usize) -> bool {
        index < self.seen_len as usize
            && self.seen.as_bytes().get(index / 4).and_then(|b| char::from(*b).to_digit(16)).is_some_and(|nibble| nibble >> (index % 4) & 1 == 1)
    }

    pub fn seen_count(&self) -> usize {
        self.seen.bytes().filter_map(|b| char::from(b).to_digit(16)).map(|n| n.count_ones() as usize).sum()
    }

    /// Marks line `index` told and refreshes `seen_len` / `anchor` from `deck`.
    pub fn mark_seen(&mut self, index: usize, deck: &FactDeck) {
        if index >= deck.len() {
            return;
        }
        if self.seen_len as usize > deck.len() {
            self.clear_seen();
        }
        if self.seen_len as usize != deck.len() {
            self.seen.extend(std::iter::repeat_n('0', nibbles_for(deck.len()).saturating_sub(self.seen.len())));
            self.seen_len = u32::try_from(deck.len()).unwrap_or(u32::MAX);
            self.anchor = deck.anchor(deck.len());
        }
        let mut digits = std::mem::take(&mut self.seen).into_bytes();
        if let Some(digit) = digits.get_mut(index / 4) {
            let nibble = char::from(*digit).to_digit(16).unwrap_or(0) | (1 << (index % 4));
            *digit = char::from_digit(nibble, 16).map_or(b'0', |c| c as u8);
        }
        self.seen = String::from_utf8(digits).unwrap_or_default();
    }

    /// [Hay quá!] on a fact of `topic`: raises its draw weight (capped at `FACT_LIKE_CAP`).
    pub fn like(&mut self, topic: FactTopic) {
        if self.likes.len() < FACT_TOPIC_COUNT {
            self.likes.resize(FACT_TOPIC_COUNT, 0);
        }
        let likes = &mut self.likes[topic.index()];
        *likes = likes.saturating_add(1).min(u16::try_from(FACT_LIKE_CAP).unwrap_or(u16::MAX));
    }

    fn topic_weight(&self, topic: FactTopic) -> u32 {
        1 + FACT_LIKE_WEIGHT * u32::from(self.likes.get(topic.index()).copied().unwrap_or(0)).min(FACT_LIKE_CAP)
    }

    /// The line to tell next among unseen lines of non-muted topics, or `None` when there is none.
    fn draw_index(&self, deck: &FactDeck, muted: &[FactTopic], rng: &mut fastrand::Rng) -> Option<usize> {
        let mut unseen = [0u32; FACT_TOPIC_COUNT];
        for index in (0..deck.len()).filter(|i| !self.is_seen(*i)) {
            if let Some((topic, _)) = deck.get(index) {
                unseen[topic.index()] += 1;
            }
        }
        let weights = FactTopic::ALL.map(|t| if unseen[t.index()] == 0 || muted.contains(&t) { 0 } else { self.topic_weight(t) });
        let total: u32 = weights.iter().sum();
        if total == 0 {
            return None;
        }
        let mut roll = rng.u32(..total);
        let mut topic_slot = 0;
        for (slot, weight) in weights.iter().enumerate() {
            if roll < *weight {
                topic_slot = slot;
                break;
            }
            roll -= weight;
        }
        let topic = FactTopic::ALL[topic_slot];
        let nth = rng.usize(..unseen[topic_slot] as usize);
        (0..deck.len()).filter(|i| !self.is_seen(*i) && deck.get(*i).is_some_and(|(t, _)| t == topic)).nth(nth)
    }

    /// Draws an unseen fact and marks it seen: topic weight `1 + FACT_LIKE_WEIGHT * likes` among the topics that still have unseen lines and are not in `muted`; when every fact has been told the seen set resets (`cycles += 1`) and the draw continues. `None` only for an empty deck.
    pub fn pick(&mut self, deck: &FactDeck, muted: &[FactTopic], rng: &mut fastrand::Rng) -> Option<Fact> {
        let mut muted = if FactTopic::ALL.iter().all(|t| muted.contains(t)) { &[] } else { muted };
        for _ in 0..3 {
            if let Some(index) = self.draw_index(deck, muted, rng) {
                self.mark_seen(index, deck);
                let (topic, text) = deck.get(index)?;
                return Some(Fact { index: u32::try_from(index).unwrap_or(u32::MAX), topic, text: text.to_string() });
            }
            if self.seen_count() > 0 {
                self.clear_seen();
                self.cycles = self.cycles.saturating_add(1);
            } else if muted.is_empty() {
                return None;
            } else {
                muted = &[];
            }
        }
        None
    }
}

/// Indexes the deck, reconciles the log, picks and marks one fact, and drops the index before returning.
pub fn next_fact(log: &mut FactsLog, muted: &[FactTopic], rng: &mut fastrand::Rng) -> Result<Option<Fact>, String> {
    let deck = FactDeck::load()?;
    log.reconcile(&deck);
    Ok(log.pick(&deck, muted, rng))
}

/// `FACT_LIKE_WEIGHT` and `FACT_LIKE_CAP` are the tuning values `pick` weights with.
pub const LIKE_TUNING: (u32, u32) = (FACT_LIKE_WEIGHT, FACT_LIKE_CAP);

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn deck(text: &str) -> FactDeck {
        FactDeck::parse(Box::leak(text.to_string().into_boxed_str())).expect("valid deck")
    }

    const THREE: &str = "nuoc\tMột\nbien\tHai\nchim\tBa\n";

    #[test]
    fn topics_round_trip_and_match_the_tsv_ids() {
        for t in FactTopic::ALL {
            assert_eq!(FactTopic::parse(t.as_str()), Some(t));
            assert_eq!(FactTopic::ALL[t.index()], t);
        }
    }

    #[test]
    fn the_real_file_parses_and_every_topic_has_facts() {
        let deck = FactDeck::load().expect("embedded facts parse");
        assert!(deck.len() >= 3094);
        let topics: HashSet<FactTopic> = (0..deck.len()).filter_map(|i| deck.get(i)).map(|(t, _)| t).collect();
        assert_eq!(topics.len(), FACT_TOPIC_COUNT);
    }

    #[test]
    fn malformed_lines_are_errors() {
        assert!(FactDeck::parse("nuoc no tab\n").is_err());
        assert!(FactDeck::parse("khong_co\tfact\n").is_err());
        assert_eq!(deck(THREE).get(1), Some((FactTopic::Bien, "Hai")));
    }

    #[test]
    fn editing_or_reordering_before_seen_len_clears_but_appending_keeps() {
        let mut log = FactsLog::default();
        let base = deck(THREE);
        log.mark_seen(1, &base);
        assert!(log.is_seen(1) && !log.is_seen(0) && log.seen_count() == 1);

        let appended = deck("nuoc\tMột\nbien\tHai\nchim\tBa\nvu_tru\tBốn\n");
        log.reconcile(&appended);
        assert!(log.is_seen(1) && !log.is_seen(3), "appended lines are unseen, old marks stay");
        log.mark_seen(3, &appended);
        assert_eq!(log.seen_count(), 2);

        let reordered = deck("bien\tHai\nnuoc\tMột\nchim\tBa\nvu_tru\tBốn\n");
        log.reconcile(&reordered);
        assert_eq!(log.seen_count(), 0);
        log.mark_seen(2, &reordered);
        let edited = deck("bien\tHai\nnuoc\tMột sửa\nchim\tBa\nvu_tru\tBốn\n");
        log.reconcile(&edited);
        assert_eq!(log.seen_count(), 0);
    }

    #[test]
    fn no_repeat_until_every_fact_is_told_and_every_topic_comes_up() {
        let deck = FactDeck::load().expect("embedded facts parse");
        let mut log = FactsLog::default();
        let mut rng = fastrand::Rng::with_seed(11);
        let mut told = HashSet::new();
        let mut topics = HashSet::new();
        for _ in 0..deck.len() {
            let fact = log.pick(&deck, &[], &mut rng).expect("deck is not empty");
            assert!(told.insert(fact.index), "line {} told twice", fact.index);
            topics.insert(fact.topic);
        }
        assert_eq!((topics.len(), log.seen_count(), log.cycles), (FACT_TOPIC_COUNT, deck.len(), 0));
        assert!(log.pick(&deck, &[], &mut rng).is_some());
        assert_eq!((log.cycles, log.seen_count()), (1, 1), "the reset starts a new cycle");
    }

    #[test]
    fn muted_topics_are_skipped_and_likes_are_capped() {
        let deck = deck(THREE);
        let mut log = FactsLog::default();
        let mut rng = fastrand::Rng::with_seed(3);
        for _ in 0..2 {
            let fact = log.pick(&deck, &[FactTopic::Nuoc], &mut rng).expect("two unmuted lines");
            assert_ne!(fact.topic, FactTopic::Nuoc);
        }
        let all_muted = log.pick(&deck, &FactTopic::ALL, &mut rng).expect("muting everything is ignored");
        assert_eq!(all_muted.topic, FactTopic::Nuoc);
        for _ in 0..40 {
            log.like(FactTopic::Chim);
        }
        assert_eq!(u32::from(log.likes[FactTopic::Chim.index()]), FACT_LIKE_CAP);
        assert_eq!(FactDeck::default().len(), 0);
        assert!(FactsLog::default().pick(&FactDeck::default(), &[], &mut rng).is_none());
    }
}
