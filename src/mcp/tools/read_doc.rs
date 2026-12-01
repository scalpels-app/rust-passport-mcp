use mcp::{Annotations, Request, Response, Tool};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::docs;

pub struct ReadDoc;

#[derive(Deserialize, JsonSchema)]
pub struct Input {
    /// The guide's slug, such as "workflows" or "routing".
    guide: String,
    /// A section anchor from search-docs, such as "route-model-binding". Omit it for the guide's table of contents.
    anchor: Option<String>,
}

impl Tool for ReadDoc {
    type Input = Input;

    const NAME: &'static str = "read-doc";
    const DESCRIPTION: &'static str =
        "Reads a section of the Laravel Rust documentation as Markdown, or a guide's table of contents.";

    fn annotations(&self) -> Option<Annotations> {
        Some(Annotations::new().read_only(true))
    }

    async fn handle(&self, input: Input, _request: Request) -> laravel::Result<Response> {
        let Some((slug, text)) = docs::GUIDES.iter().find(|(slug, _)| *slug == input.guide) else {
            let guides: Vec<&str> = docs::GUIDES.iter().map(|(slug, _)| *slug).collect();
            return Ok(Response::error(format!(
                "There's no `{}` guide. Guides: {}",
                input.guide,
                guides.join(", ")
            )));
        };

        let sections = docs::sections(slug, text);

        let Some(anchor) = input.anchor else {
            let contents: Vec<String> = sections
                .iter()
                .map(|section| format!("- {} (`{}`)", section.heading, section.anchor))
                .collect();
            return Ok(Response::text(format!(
                "# {}\n\n{}",
                docs::title(slug),
                contents.join("\n")
            )));
        };

        match sections.iter().find(|section| section.anchor == anchor) {
            Some(section) => Ok(Response::text(format!(
                "{}\n\nSource: {}",
                section.body.trim(),
                section.url()
            ))),
            None => Ok(Response::error(format!(
                "The {slug} guide has no `{anchor}` section. Omit the anchor to list them."
            ))),
        }
    }
}
