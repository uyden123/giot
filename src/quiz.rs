//! Water quiz (`assets/quiz.toml`): two-option questions, common verified knowledge only. From level 2, <= 1 per day.
//! `parse`, `embedded` and `validate` are what the content tests depend on.

use crate::dialogue::check_text;
use crate::tuning::{BUBBLE_MAX_CHARS, BUTTON_LABEL_MAX_CHARS};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const EMBEDDED_QUIZ: &str = include_str!("../assets/quiz.toml");

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub id: String,
    /// <= 60 chars.
    pub text: String,
    /// Exactly 2 button labels, <= 20 chars each.
    pub choices: Vec<String>,
    /// Index of the correct choice (0 or 1).
    pub answer: u8,
    /// Gentle explanation shown after the answer (right or wrong), one bubble: <= 60 chars.
    pub explain: String,
    /// Where the fact comes from (not shown; for reviewers).
    pub source: String,
    #[serde(default = "level_two")]
    pub level: u8,
}

fn level_two() -> u8 {
    2
}

impl Question {
    pub fn is_right(&self, choice: usize) -> bool {
        choice == usize::from(self.answer)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuizFile {
    #[serde(default, rename = "question")]
    pub questions: Vec<Question>,
}

/// Persisted in memory.toml (`[quiz]`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuizProgress {
    pub asked: Vec<String>,
    pub right: u32,
    pub wrong: u32,
}

impl QuizProgress {
    /// The one writer of `[quiz]`: keeps `asked` ordered by last ask (most recent last) and counts the answer.
    pub fn record_answer(&mut self, id: &str, right: bool) {
        self.asked.retain(|a| a != id);
        self.asked.push(id.to_string());
        if right {
            self.right = self.right.saturating_add(1);
        } else {
            self.wrong = self.wrong.saturating_add(1);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quiz {
    pub questions: Vec<Question>,
}

impl Quiz {
    pub fn parse(text: &str) -> Result<Quiz, String> {
        toml::from_str::<QuizFile>(text).map(|f| Quiz { questions: f.questions }).map_err(|e| e.to_string())
    }

    pub fn embedded() -> Result<Quiz, String> {
        Quiz::parse(EMBEDDED_QUIZ)
    }

    /// Random unasked question for this level; recycles once all were asked (never the last one asked while another fits).
    pub fn pick(&self, progress: &QuizProgress, level: u8, rng: &mut fastrand::Rng) -> Option<&Question> {
        let fitting: Vec<&Question> = self.questions.iter().filter(|q| q.level <= level).collect();
        let asked = |q: &Question| progress.asked.contains(&q.id);
        let unasked: Vec<&Question> = fitting.iter().copied().filter(|q| !asked(q)).collect();
        if !unasked.is_empty() {
            return rng.choice(unasked);
        }
        let last = progress.asked.last();
        let pool: Vec<&Question> = fitting.iter().copied().filter(|q| fitting.len() < 2 || Some(&q.id) != last).collect();
        rng.choice(pool)
    }

    /// Ids unique and non-empty, exactly 2 choices of 1..=20 chars, answer 0|1, `text`/`explain` pass `check_text`
    /// (only `{ten}`), `source` non-empty, level 1..=4.
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        let mut ids = HashSet::new();
        for q in &self.questions {
            let mut bad = |e: String| errs.push(format!("question {}: {e}", q.id));
            if q.id.is_empty() || !ids.insert(q.id.as_str()) {
                bad("id empty or duplicate".into());
            }
            if q.choices.len() != 2 || q.choices.iter().any(|c| c.is_empty() || c.chars().count() > BUTTON_LABEL_MAX_CHARS) {
                bad(format!("needs exactly 2 choices of 1..={BUTTON_LABEL_MAX_CHARS} chars"));
            }
            if q.answer > 1 {
                bad("answer must be 0 or 1".into());
            }
            check_text(&q.text, &[], BUBBLE_MAX_CHARS).into_iter().chain(check_text(&q.explain, &[], BUBBLE_MAX_CHARS)).for_each(&mut bad);
            if q.source.trim().is_empty() {
                bad("source required".into());
            }
            if !(1..=4).contains(&q.level) {
                bad("level outside 1..=4".into());
            }
        }
        errs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_quiz_is_valid() {
        let q = Quiz::embedded().expect("quiz.toml parses");
        assert_eq!(q.validate(), Vec::<String>::new());
    }

    fn quiz() -> Quiz {
        let mut toml = String::new();
        for (id, level) in [("a", 2), ("b", 2), ("c", 2), ("deep", 3)] {
            toml.push_str(&format!("[[question]]\nid = \"{id}\"\ntext = \"Câu {id}?\"\nchoices = [\"Đúng\", \"Sai\"]\nanswer = 1\nexplain = \"Vì vậy đó\"\nsource = \"test\"\nlevel = {level}\n\n"));
        }
        let q = Quiz::parse(&toml).expect("test quiz parses");
        assert_eq!(q.validate(), Vec::<String>::new());
        q
    }

    fn progress(asked: &[&str]) -> QuizProgress {
        QuizProgress { asked: asked.iter().map(|s| s.to_string()).collect(), ..QuizProgress::default() }
    }

    #[test]
    fn pick_prefers_unasked_questions_of_this_level() {
        let q = quiz();
        let mut rng = fastrand::Rng::with_seed(5);
        for _ in 0..30 {
            assert_eq!(q.pick(&progress(&["a", "c"]), 2, &mut rng).map(|x| x.id.as_str()), Some("b"));
        }
        let mut seen = HashSet::new();
        for _ in 0..200 {
            seen.extend(q.pick(&progress(&["a", "b", "c"]), 3, &mut rng).map(|x| x.id.clone()));
        }
        assert_eq!(seen, HashSet::from(["deep".to_string()]), "level 3 unlocks the remaining question");
        assert!(q.pick(&progress(&[]), 1, &mut rng).is_none(), "nothing fits below level 2");
    }

    #[test]
    fn pick_recycles_without_repeating_the_last_question() {
        let q = quiz();
        let mut rng = fastrand::Rng::with_seed(9);
        let p = progress(&["b", "c", "a"]);
        let mut seen = HashSet::new();
        for _ in 0..200 {
            let pick = q.pick(&p, 2, &mut rng).expect("recycled question");
            assert_ne!(pick.id, "a", "the question just asked is not asked again");
            seen.insert(pick.id.clone());
        }
        assert_eq!(seen.len(), 2);
        let single = Quiz { questions: vec![q.questions[0].clone()] };
        assert_eq!(single.pick(&progress(&["a"]), 2, &mut rng).map(|x| x.id.as_str()), Some("a"), "a lone question still recycles");
    }

    #[test]
    fn record_answer_counts_and_orders_by_last_ask() {
        let q = quiz();
        let mut p = QuizProgress::default();
        let a = &q.questions[0];
        p.record_answer(&a.id, a.is_right(1));
        p.record_answer("b", false);
        p.record_answer(&a.id, a.is_right(0));
        assert_eq!(p.asked, vec!["b".to_string(), "a".to_string()]);
        assert_eq!((p.right, p.wrong), (1, 2));
        assert!(!a.is_right(5));
    }
}
