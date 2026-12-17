//! Ranks skills against a prompt and decides what is worth showing.

use crate::bm25::Bm25;
use crate::scan::Skill;
use crate::text::{clean_prompt, tokenize};

/// Settings for what counts as a suggestion.
#[derive(Debug, Clone, Copy)]
pub struct Cutoff {
    /// Most suggestions to show.
    pub top_n: usize,
    /// The best score must reach this, or nothing is shown.
    pub min_score: f64,
    /// Runner-ups must score at least this share of the best score.
    pub min_ratio: f64,
}

impl Default for Cutoff {
    fn default() -> Self {
        Cutoff { top_n: 3, min_score: 6.0, min_ratio: 0.5 }
    }
}

pub struct Matcher {
    pub skills: Vec<Skill>,
    index: Bm25,
}

/// Name words are repeated this many times, so a skill's name weighs more
/// than one passing word in its description.
const NAME_WEIGHT: usize = 3;

impl Matcher {
    pub fn new(skills: Vec<Skill>) -> Self {
        let docs: Vec<Vec<String>> = skills.iter().map(doc_tokens).collect();
        Matcher { index: Bm25::new(&docs), skills }
    }

    /// Every skill with a score above zero, best first: (skill position, score).
    pub fn rank(&self, prompt: &str, clean: bool) -> Vec<(usize, f64)> {
        let query = if clean { tokenize(&clean_prompt(prompt)) } else { tokenize(prompt) };
        let mut ranked: Vec<(usize, f64)> = self
            .index
            .scores(&query)
            .into_iter()
            .enumerate()
            .filter(|&(_, s)| s > 0.0)
            .collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        ranked
    }

    /// The skills worth suggesting, best first. Empty when nothing fits well.
    pub fn suggest(&self, prompt: &str, clean: bool, cut: Cutoff) -> Vec<&Skill> {
        pick(&self.rank(prompt, clean), cut)
            .into_iter()
            .map(|i| &self.skills[i])
            .collect()
    }
}

/// Applies the cutoff to a ranking: skill positions to show, best first.
pub fn pick(ranked: &[(usize, f64)], cut: Cutoff) -> Vec<usize> {
    let Some(&(_, best)) = ranked.first() else { return Vec::new() };
    if best < cut.min_score {
        return Vec::new();
    }
    ranked
        .iter()
        .take(cut.top_n)
        .take_while(|&&(_, s)| s >= best * cut.min_ratio)
        .map(|&(i, _)| i)
        .collect()
}

fn doc_tokens(skill: &Skill) -> Vec<String> {
    let name = tokenize(&skill.name);
    let mut tokens = Vec::new();
    for _ in 0..NAME_WEIGHT {
        tokens.extend(name.iter().cloned());
    }
    tokens.extend(tokenize(&skill.description));
    tokens.extend(tokenize(&skill.when_to_use));
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    pub fn skill(id: &str, description: &str) -> Skill {
        let name = id.rsplit(':').next().unwrap().to_string();
        Skill {
            id: id.to_string(),
            name,
            description: description.to_string(),
            when_to_use: String::new(),
            path: PathBuf::new(),
        }
    }

    /// Tiny test indexes score lower than the real ~500-skill one.
    fn cut() -> Cutoff {
        Cutoff { top_n: 3, min_score: 1.0, min_ratio: 0.5 }
    }

    fn matcher() -> Matcher {
        Matcher::new(vec![
            skill("ecc:docker-patterns", "Docker and Docker Compose patterns, container image size, security, networking."),
            skill("ecc:postgres-patterns", "PostgreSQL query optimization, schema design, indexing."),
            skill("superpowers:test-driven-development", "Use when implementing any feature or bugfix, before writing implementation code."),
            skill("anthropic-skills:pdf", "Read, extract text and tables from PDF files, merge or split PDFs."),
        ])
    }

    #[test]
    fn suggests_the_right_skill_first() {
        let m = matcher();
        let s = m.suggest("my docker container image is huge, shrink it", true, cut());
        assert_eq!(s.first().map(|k| k.id.as_str()), Some("ecc:docker-patterns"));
    }

    #[test]
    fn skill_name_words_count() {
        let m = matcher();
        let s = m.suggest("test driven development for my parser", true, cut());
        assert_eq!(s.first().map(|k| k.id.as_str()), Some("superpowers:test-driven-development"));
    }

    #[test]
    fn stays_quiet_when_nothing_fits() {
        let m = matcher();
        assert!(m.suggest("what's the capital of Canada?", true, cut()).is_empty());
    }

    #[test]
    fn never_more_than_top_n() {
        let m = matcher();
        let cut = Cutoff { top_n: 1, min_score: 0.0, min_ratio: 0.0 };
        assert!(m.suggest("docker postgres pdf tests", true, cut).len() <= 1);
    }

    #[test]
    fn rank_is_sorted_best_first() {
        let m = matcher();
        let r = m.rank("extract tables from a pdf", true);
        assert!(r.windows(2).all(|w| w[0].1 >= w[1].1));
        assert_eq!(m.skills[r[0].0].id, "anthropic-skills:pdf");
    }
}
