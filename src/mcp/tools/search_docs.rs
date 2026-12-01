use mcp::{Annotations, Request, Response, Tool};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::docs;

pub struct SearchDocs;

#[derive(Deserialize, JsonSchema)]
pub struct Input {
    /// What to look for, such as "durable workflow sleep" or "route model binding".
    query: String,
    /// How many sections to return, from 1 to 20. Defaults to 5.
    limit: Option<usize>,
}

impl Tool for SearchDocs {
    type Input = Input;

    const NAME: &'static str = "search-docs";
    const DESCRIPTION: &'static str = "Searches the Laravel Rust documentation for the exact framework version this server runs, \
        streaming progress as it reads each guide. Returns the best-matching sections with links; \
        pass a result's guide and anchor to read-doc for the full text.";

    fn annotations(&self) -> Option<Annotations> {
        Some(Annotations::new().read_only(true))
    }

    async fn handle(&self, input: Input, request: Request) -> laravel::Result<Response> {
        let terms = docs::terms(&input.query);
        if terms.is_empty() {
            return Ok(Response::error("Give the search at least one meaningful word."));
        }

        let limit = input.limit.unwrap_or(5).clamp(1, 20);
        let total = docs::GUIDES.len() as u64;
        let mut matches = Vec::new();

        for (done, (slug, text)) in docs::GUIDES.iter().enumerate() {
            let found: Vec<_> = docs::sections(slug, text)
                .into_iter()
                .filter_map(|section| Some((section.score(&terms), section)).filter(|((matched, _), _)| *matched > 0))
                .collect();

            let message = match found.len() {
                0 => format!("Read {}", docs::title(slug)),
                n => format!("Read {}: {n} matching sections", docs::title(slug)),
            };
            request.progress(done as u64 + 1, Some(total), message).await;

            matches.extend(found);
        }

        matches.sort_by(|(a, _), (b, _)| b.cmp(a));
        let results: Vec<_> = matches
            .iter()
            .take(limit)
            .map(|((matched, hits), section)| {
                json!({
                    "guide": section.guide,
                    "anchor": section.anchor,
                    "title": format!("{} › {}", docs::title(section.guide), section.heading),
                    "url": section.url(),
                    "snippet": section.snippet(&terms),
                    "matched_terms": matched,
                    "hits": hits,
                })
            })
            .collect();

        Response::json(json!({
            "laravel_rust_version": docs::LARAVEL_RUST_VERSION,
            "query": input.query,
            "total_matches": matches.len(),
            "results": results,
        }))
    }
}
