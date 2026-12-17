//! Scores the matcher on the test set (testset/prompts.jsonl).

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Case {
    pub id: u32,
    pub kind: String,
    #[serde(default)]
    pub source: String,
    pub prompt: String,
    pub expect: Vec<String>,
}

/// A case passes when one expected skill is suggested, or, for a case that
/// expects nothing, when nothing is suggested.
pub fn passes(case: &Case, suggested: &[String]) -> bool {
    if case.expect.is_empty() {
        suggested.is_empty()
    } else {
        suggested.iter().any(|s| case.expect.contains(s))
    }
}

pub fn load_cases(jsonl: &str) -> Result<Vec<Case>, String> {
    let mut cases = Vec::new();
    for (i, line) in jsonl.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let case = serde_json::from_str::<Case>(line).map_err(|e| format!("line {}: {e}", i + 1))?;
        cases.push(case);
    }
    Ok(cases)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(expect: &[&str]) -> Case {
        Case {
            id: 1,
            kind: "direct".into(),
            source: "ai".into(),
            prompt: "p".into(),
            expect: expect.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn hit_when_any_expected_skill_is_suggested() {
        let got = vec!["a".to_string(), "b".to_string()];
        assert!(passes(&case(&["x", "b"]), &got));
        assert!(!passes(&case(&["x"]), &got));
    }

    #[test]
    fn none_case_passes_only_when_quiet() {
        assert!(passes(&case(&[]), &[]));
        assert!(!passes(&case(&[]), &["a".to_string()]));
    }

    #[test]
    fn loads_jsonl_and_skips_blank_lines() {
        let cases = load_cases(
            "{\"id\":1,\"kind\":\"none\",\"source\":\"me\",\"prompt\":\"hi\",\"expect\":[],\"extra\":true}\n\n",
        )
        .unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].source, "me");
    }

    #[test]
    fn bad_line_reports_line_number() {
        let err = load_cases("{\"id\":1}\nnot json").unwrap_err();
        assert!(err.contains("line 1"), "{err}");
    }
}
