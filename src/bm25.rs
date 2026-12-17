//! BM25: the standard word-match score used by search engines.
//! A query word scores higher when it is rare across all skills (IDF) and
//! frequent in this skill, with a penalty for very long descriptions.

use std::collections::HashMap;

const K1: f64 = 1.2;
const B: f64 = 0.75;

pub struct Bm25 {
    docs: Vec<HashMap<String, u32>>,
    lens: Vec<f64>,
    df: HashMap<String, u32>,
    avg_len: f64,
}

impl Bm25 {
    pub fn new(docs: &[Vec<String>]) -> Self {
        let mut df: HashMap<String, u32> = HashMap::new();
        let mut tfs = Vec::with_capacity(docs.len());
        let mut lens = Vec::with_capacity(docs.len());
        for doc in docs {
            let mut tf: HashMap<String, u32> = HashMap::new();
            for term in doc {
                *tf.entry(term.clone()).or_insert(0) += 1;
            }
            for term in tf.keys() {
                *df.entry(term.clone()).or_insert(0) += 1;
            }
            lens.push(doc.len() as f64);
            tfs.push(tf);
        }
        let avg_len = if lens.is_empty() { 0.0 } else { lens.iter().sum::<f64>() / lens.len() as f64 };
        Bm25 { docs: tfs, lens, df, avg_len }
    }

    /// One score per document, in document order. Repeated query words count once.
    pub fn scores(&self, query: &[String]) -> Vec<f64> {
        let n = self.docs.len() as f64;
        let mut seen = std::collections::HashSet::new();
        let terms: Vec<(&String, f64)> = query
            .iter()
            .filter(|t| seen.insert(t.as_str()))
            .filter_map(|t| {
                let df = *self.df.get(t)? as f64;
                // Always above zero, so even a word found in every skill adds a little.
                let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
                Some((t, idf))
            })
            .collect();

        self.docs
            .iter()
            .zip(&self.lens)
            .map(|(tf, &len)| {
                let norm = if self.avg_len > 0.0 { len / self.avg_len } else { 1.0 };
                terms
                    .iter()
                    .map(|(t, idf)| match tf.get(*t) {
                        Some(&f) => {
                            let f = f as f64;
                            idf * f * (K1 + 1.0) / (f + K1 * (1.0 - B + B * norm))
                        }
                        None => 0.0,
                    })
                    .sum()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tokenize;

    fn index() -> Bm25 {
        Bm25::new(&[
            tokenize("docker container image size"),
            tokenize("postgres query index speed"),
            tokenize("write tests first"),
        ])
    }

    #[test]
    fn best_matching_doc_scores_highest() {
        let s = index().scores(&tokenize("shrink my docker image"));
        assert!(s[0] > s[1] && s[0] > s[2], "{s:?}");
    }

    #[test]
    fn no_shared_words_scores_zero() {
        assert_eq!(index().scores(&tokenize("capital of canada")), vec![0.0; 3]);
    }

    #[test]
    fn rare_word_beats_common_word() {
        let idx = Bm25::new(&[
            tokenize("guide common"),
            tokenize("guide common"),
            tokenize("guide rare"),
        ]);
        let s = idx.scores(&tokenize("rare"));
        let c = idx.scores(&tokenize("common"));
        assert!(s[2] > c[0]);
    }

    #[test]
    fn repeated_query_words_count_once() {
        let idx = index();
        assert_eq!(
            idx.scores(&tokenize("docker")),
            idx.scores(&tokenize("docker docker docker"))
        );
    }

    #[test]
    fn empty_index_is_safe() {
        assert!(Bm25::new(&[]).scores(&tokenize("anything")).is_empty());
    }
}
