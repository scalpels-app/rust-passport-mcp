use mcp::{Annotations, Request, Response, Tool};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::models::User;

pub struct WhoAmI;

#[derive(Deserialize, JsonSchema)]
pub struct Input {}

impl Tool for WhoAmI {
    type Input = Input;

    const NAME: &'static str = "who-am-i";
    const DESCRIPTION: &'static str = "Shows which user this MCP client acts as, and the scopes its token grants.";

    fn annotations(&self) -> Option<Annotations> {
        Some(Annotations::new().read_only(true))
    }

    async fn handle(&self, _input: Input, request: Request) -> laravel::Result<Response> {
        let Some(user) = request.user::<User>().await? else {
            return Ok(Response::error("No user is signed in."));
        };

        let scopes = passport::access_token(&request.http())
            .await?
            .map(|token| token.scopes.0)
            .unwrap_or_default();

        Response::json(json!({ "name": user.name, "email": user.email, "scopes": scopes }))
    }
}
