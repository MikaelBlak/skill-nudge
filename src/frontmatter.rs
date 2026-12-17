//! Reads the YAML header ("frontmatter") at the top of a SKILL.md file.
//! Only the few keys skill-nudge needs are read, so no full YAML library is pulled in.

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Frontmatter {
    pub name: Option<String>,
    pub description: Option<String>,
    pub when_to_use: Option<String>,
    pub disable_model_invocation: bool,
}

pub fn parse(text: &str) -> Frontmatter {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return Frontmatter::default();
    }

    let mut header = Vec::new();
    let mut closed = false;
    for line in lines {
        if line.trim_end() == "---" {
            closed = true;
            break;
        }
        header.push(line);
    }
    if !closed {
        return Frontmatter::default();
    }

    let mut fm = Frontmatter::default();
    let mut i = 0;
    while i < header.len() {
        let line = header[i];
        i += 1;
        // Only top-level keys count. Indented lines belong to the key above them.
        if is_indented(line) || line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let rest = rest.trim();

        // Lines that continue this value: indented or blank.
        let mut more = Vec::new();
        while i < header.len() && (is_indented(header[i]) || header[i].trim().is_empty()) {
            more.push(header[i].trim());
            i += 1;
        }

        let value = if rest.starts_with('>') || rest.starts_with('|') {
            // Block scalar (`>`, `|`, `>-`, `|-` ...): the value is the indented lines.
            join_words(more)
        } else {
            unquote(&join_words(std::iter::once(rest).chain(more)))
        };

        match key.trim() {
            "name" => fm.name = non_empty(value),
            "description" => fm.description = non_empty(value),
            "when_to_use" | "when-to-use" => fm.when_to_use = non_empty(value),
            "disable-model-invocation" => fm.disable_model_invocation = value.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    fm
}

fn is_indented(line: &str) -> bool {
    line.starts_with(' ') || line.starts_with('\t')
}

/// Joins lines with single spaces. Good enough for matching words;
/// exact YAML line-break rules do not matter here.
fn join_words<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    parts
        .into_iter()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn unquote(s: &str) -> String {
    let quoted = |q: char| s.len() >= 2 && s.starts_with(q) && s.ends_with(q);
    if quoted('"') {
        s[1..s.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\n", " ")
            .replace("\\\\", "\\")
    } else if quoted('\'') {
        s[1..s.len() - 1].replace("''", "'")
    } else {
        s.to_string()
    }
}

fn non_empty(s: String) -> Option<String> {
    if s.is_empty() { None } else { Some(s) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_values() {
        let fm = parse("---\nname: pdf\ndescription: Work with PDF files.\n---\nbody");
        assert_eq!(fm.name.as_deref(), Some("pdf"));
        assert_eq!(fm.description.as_deref(), Some("Work with PDF files."));
        assert!(!fm.disable_model_invocation);
    }

    #[test]
    fn quoted_values() {
        let fm = parse("---\nname: 'it''s'\ndescription: \"Say \\\"hi\\\" now\"\n---\n");
        assert_eq!(fm.name.as_deref(), Some("it's"));
        assert_eq!(fm.description.as_deref(), Some("Say \"hi\" now"));
    }

    #[test]
    fn folded_block() {
        let fm = parse(
            "---\nname: x\ndescription: >\n  Docker patterns for\n  local development.\nmetadata:\n  author: a\n---\n",
        );
        assert_eq!(
            fm.description.as_deref(),
            Some("Docker patterns for local development.")
        );
    }

    #[test]
    fn literal_block_with_strip_marker() {
        let fm = parse("---\ndescription: |-\n  line one\n\n  line two\n---\n");
        assert_eq!(fm.description.as_deref(), Some("line one line two"));
    }

    #[test]
    fn plain_multiline_continuation() {
        let fm = parse("---\ndescription: starts here\n  and continues\nname: y\n---\n");
        assert_eq!(fm.description.as_deref(), Some("starts here and continues"));
        assert_eq!(fm.name.as_deref(), Some("y"));
    }

    #[test]
    fn bom_and_crlf() {
        let fm = parse("\u{feff}---\r\nname: z\r\ndescription: d\r\n---\r\n");
        assert_eq!(fm.name.as_deref(), Some("z"));
        assert_eq!(fm.description.as_deref(), Some("d"));
    }

    #[test]
    fn disable_flag_and_when_to_use() {
        let fm = parse(
            "---\nname: a\ndisable-model-invocation: true\nwhen_to_use: when deploying\n---\n",
        );
        assert!(fm.disable_model_invocation);
        assert_eq!(fm.when_to_use.as_deref(), Some("when deploying"));
    }

    #[test]
    fn no_frontmatter_gives_defaults() {
        assert_eq!(parse("# Just a heading\n"), Frontmatter::default());
    }

    #[test]
    fn nested_keys_are_not_top_level() {
        let fm = parse("---\nmetadata:\n  name: wrong\nname: right\n---\n");
        assert_eq!(fm.name.as_deref(), Some("right"));
    }

    #[test]
    fn unclosed_header_gives_defaults() {
        assert_eq!(parse("---\nname: a\n"), Frontmatter::default());
    }
}
