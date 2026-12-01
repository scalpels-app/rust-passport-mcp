use mcp::{Annotations, Request, Response, Tool};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::models::User;

/// Only administrators see this tool, like `shouldRegister` in Laravel MCP.
pub struct TeamStats;

#[derive(Deserialize, JsonSchema)]
pub struct Input {}

impl Tool for TeamStats {
    type Input = Input;

    const NAME: &'static str = "team-stats";
    const DESCRIPTION: &'static str = "Counts the application's users. Administrators only.";

    fn annotations(&self) -> Option<Annotations> {
        Some(Annotations::new().read_only(true))
    }

    async fn should_register(&self, request: &Request) -> laravel::Result<bool> {
        Ok(request.user::<User>().await?.is_some_and(|user| user.is_admin))
    }

    async fn handle(&self, _input: Input, _request: Request) -> laravel::Result<Response> {
        let users = User::query().count().await?;

        Response::json(json!({ "users": users }))
    }
}
