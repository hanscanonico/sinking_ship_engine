//! Her data's text written anew a list at a time, the rest of the file left as it stands.

pub(crate) struct List<'t> {
    before: &'t str,
    after: &'t str,
    indent: String,
    /// Each from its indent to before its closing brace.
    pub entries: Vec<String>,
}

impl<'t> List<'t> {
    /// `indent`: the spaces before its name.
    pub fn of(text: &'t str, indent: usize, name: &str) -> List<'t> {
        let indent = " ".repeat(indent);
        let named = format!("\n{indent}\"{name}\": [");
        let start = text.find(&named).unwrap_or_else(|| panic!("no {name}")) + named.len();
        let (before, rest) = text.split_at(start);
        if let Some(after) = rest.strip_prefix(']') {
            return List {
                before,
                after,
                indent,
                entries: Vec::new(),
            };
        }
        let end = format!("\n{indent}  }}\n{indent}]");
        let (inside, after) = rest
            .split_once(&end)
            .unwrap_or_else(|| panic!("{name} has no end"));
        let inside = inside.strip_prefix('\n').expect("an entry a line below");
        let between = format!("\n{indent}  }},\n");
        List {
            before,
            after,
            indent,
            entries: inside.split(&between).map(str::to_owned).collect(),
        }
    }

    pub fn written(&self) -> String {
        let (before, after, indent) = (self.before, self.after, &self.indent);
        if self.entries.is_empty() {
            return format!("{before}]{after}");
        }
        let inside = self.entries.join(&format!("\n{indent}  }},\n"));
        format!("{before}\n{inside}\n{indent}  }}\n{indent}]{after}")
    }
}

/// As her data writes a number: four places at most, a whole one with its ".0".
pub(crate) fn number(value: f64) -> String {
    let rounded = (value * 10_000.0).round() / 10_000.0 + 0.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.1}")
    } else {
        format!("{rounded}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERS: &str =
        "{\n  \"bare\": [],\n  \"props\": [\n    {\n      \"kind\": \"a\"\n    },\n    \
                        {\n      \"kind\": \"b\"\n    }\n  ],\n  \"mass\": 1.0\n}\n";

    #[test]
    fn a_list_left_alone_is_written_as_it_stood() {
        for name in ["bare", "props"] {
            assert_eq!(List::of(HERS, 2, name).written(), HERS);
        }
    }

    #[test]
    fn a_list_emptied_and_filled_again_is_the_same_text() {
        let mut props = List::of(HERS, 2, "props");
        let entries = std::mem::take(&mut props.entries);
        assert_eq!(entries.len(), 2);
        let emptied = props.written();
        assert!(emptied.contains("\n  \"props\": [],\n"), "{emptied}");
        let mut again = List::of(&emptied, 2, "props");
        again.entries = entries;
        assert_eq!(again.written(), HERS);
    }

    #[test]
    fn numbers_are_written_as_her_data_writes_them() {
        assert_eq!(number(5.0), "5.0");
        assert_eq!(number(-0.0), "0.0");
        assert_eq!(number(-5.9375), "-5.9375");
        assert_eq!(number(0.700_000_000_1), "0.7");
        assert_eq!(number(-116.717_549), "-116.7175");
    }
}
