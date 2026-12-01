//! The Laravel Rust guides for the framework version this binary was built with.

include!(concat!(env!("OUT_DIR"), "/laravel_docs.rs"));

/// A `##` or `###` section of a guide.
pub struct Section {
    pub guide: &'static str,
    pub anchor: &'static str,
    pub heading: &'static str,
    pub body: &'static str,
}

impl Section {
    pub fn url(&self) -> String {
        format!("https://laravel.com/rust/docs/{}#{}", self.guide, self.anchor)
    }

    /// How well the section matches: first how many distinct terms it contains, then how often,
    /// with heading hits counting most. `(0, _)` when no term matches.
    pub fn score(&self, terms: &[String]) -> (usize, usize) {
        let heading = self.heading.to_lowercase();
        let body = self.body.to_lowercase();
        let mut matched = 0;
        let mut hits = 0;
        for term in terms {
            let count = heading.matches(term.as_str()).count() * 10 + body.matches(term.as_str()).count();
            if count > 0 {
                matched += 1;
                hits += count;
            }
        }
        // A heading that contains the whole query, such as "Route model binding", is what the reader is after.
        if terms.len() > 1 && heading.contains(&terms.join(" ")) {
            hits += 100;
        }
        (matched, hits)
    }

    /// The prose around the first term, without code fences, for a search result.
    pub fn snippet(&self, terms: &[String]) -> String {
        let prose: Vec<&str> = self
            .body
            .split("```")
            .step_by(2)
            .flat_map(str::lines)
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with("<a "))
            .collect();
        let line = prose
            .iter()
            .find(|line| terms.iter().any(|term| line.to_lowercase().contains(term.as_str())))
            .or(prose.first())
            .copied()
            .unwrap_or_default();
        let mut snippet: String = line.chars().take(280).collect();
        if line.chars().count() > 280 {
            snippet.push('…');
        }
        snippet
    }
}

/// The guide's title, from its `# ` line.
pub fn title(guide: &'static str) -> &'static str {
    GUIDES
        .iter()
        .find(|(slug, _)| *slug == guide)
        .and_then(|(_, text)| text.lines().find_map(|line| line.strip_prefix("# ")))
        .unwrap_or(guide)
}

/// The guide's sections, each starting at an `<a name="..."></a>` anchor and its heading.
pub fn sections(guide: &'static str, text: &'static str) -> Vec<Section> {
    let mut sections = Vec::new();
    let starts: Vec<usize> = text.match_indices("<a name=\"").map(|(index, _)| index).collect();

    for (i, &start) in starts.iter().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(text.len());
        let chunk = &text[start..end];
        let Some(anchor) = chunk["<a name=\"".len()..].split('"').next() else {
            continue;
        };
        let Some(heading) = chunk.lines().find_map(|line| {
            line.trim_start_matches('#')
                .strip_prefix(' ')
                .filter(|_| line.starts_with('#'))
        }) else {
            continue;
        };
        sections.push(Section {
            guide,
            anchor,
            heading,
            body: chunk,
        });
    }

    sections
}

/// Splits a query into lowercase terms, dropping words too common to search for.
pub fn terms(query: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "a", "an", "and", "the", "to", "of", "in", "on", "for", "how", "do", "i", "is", "with", "my", "what",
    ];
    query
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != ':')
        .map(str::to_lowercase)
        .filter(|term| !term.is_empty() && !STOP.contains(&term.as_str()))
        .collect()
}
