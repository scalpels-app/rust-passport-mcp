use app::models::User;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::testing::prelude::*;
use sha2::{Digest, Sha256};

const REDIRECT: &str = "http://127.0.0.1:33418/callback";
const VERIFIER: &str = "a-long-random-pkce-verifier-that-is-at-least-43-characters-long";

fn challenge() -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(VERIFIER))
}

async fn register(app: &Application) -> String {
    let response = app
        .post("/oauth/register")
        .json(json!({ "client_name": "Test Client", "redirect_uris": [REDIRECT] }))
        .await;
    response.assert_status(201);
    response.json()["client_id"].as_str().unwrap().to_owned()
}

/// Walks the authorization code flow with PKCE and returns the token response.
async fn authorize(app: &Application, user: &User, client_id: &str) -> serde_json::Value {
    let challenge = challenge();
    let params = [
        ("response_type", "code"),
        ("client_id", client_id),
        ("redirect_uri", REDIRECT),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("scope", "mcp:use"),
        ("state", "xyz"),
    ];
    let query = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(params)
        .finish();

    app.get(format!("/oauth/authorize?{query}"))
        .acting_as(user)
        .await
        .assert_ok()
        .assert_see("Test Client")
        .assert_see("mcp:use");

    let mut form: Vec<(&str, &str)> = params.to_vec();
    form.push(("decision", "approve"));
    let approved = app.post("/oauth/authorize").form(form).acting_as(user).await;
    approved.assert_redirect();

    let location = url::Url::parse(approved.header("location").unwrap()).unwrap();
    let query: std::collections::HashMap<_, _> = location.query_pairs().into_owned().collect();
    assert_eq!(query["state"], "xyz");
    let code = query["code"].clone();

    let token = app
        .post("/oauth/token")
        .form([
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", REDIRECT),
            ("code_verifier", VERIFIER),
            ("client_id", client_id),
        ])
        .await;
    token.assert_ok();
    let body = token.json();

    // The code is single use.
    app.post("/oauth/token")
        .form([
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", REDIRECT),
            ("code_verifier", VERIFIER),
            ("client_id", client_id),
        ])
        .await
        .assert_status(400)
        .assert_json_path("error", "invalid_grant");

    body
}

/// Sends one JSON-RPC message and returns every message in the response: one for a JSON
/// response, or each `data:` event of a `text/event-stream`, in order.
async fn rpc_stream(
    app: &Application,
    token: &str,
    method: &str,
    params: serde_json::Value,
) -> (String, Vec<serde_json::Value>) {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let response = app
        .post("/mcp")
        .token(token)
        .header("accept", "application/json, text/event-stream")
        .header("content-type", "application/json")
        .header("mcp-protocol-version", "2025-06-18")
        .body(body.to_string())
        .await;
    response.assert_ok();

    let content_type = response.header("content-type").unwrap_or_default().to_owned();
    let messages = if content_type.starts_with("text/event-stream") {
        response
            .text()
            .lines()
            .filter_map(|line| line.strip_prefix("data:"))
            .map(str::trim)
            .filter(|data| !data.is_empty())
            .map(|data| serde_json::from_str(data).unwrap())
            .collect()
    } else {
        vec![response.json()]
    };

    (content_type, messages)
}

async fn rpc(app: &Application, token: &str, method: &str, params: serde_json::Value) -> serde_json::Value {
    let (_, mut messages) = rpc_stream(app, token, method, params).await;
    messages.pop().unwrap()
}

fn tool_names(list: &serde_json::Value) -> Vec<String> {
    list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect()
}

#[laravel::test]
async fn clients_discover_the_authorization_server(app: Application) {
    let response = app
        .post("/mcp")
        .header("content-type", "application/json")
        .body("{}")
        .await;
    response.assert_status(401);
    let challenge = response.header("www-authenticate").unwrap().to_owned();
    assert!(
        challenge.contains("/.well-known/oauth-protected-resource/mcp"),
        "{challenge}"
    );

    let resource = app.get("/.well-known/oauth-protected-resource/mcp").await;
    resource.assert_ok();
    let issuer = resource.json()["authorization_servers"][0].as_str().unwrap().to_owned();
    assert!(resource.json()["resource"].as_str().unwrap().ends_with("/mcp"));

    app.get("/.well-known/oauth-authorization-server")
        .await
        .assert_ok()
        .assert_json_path("issuer", issuer)
        .assert_json_path("code_challenge_methods_supported", json!(["S256"]));
}

#[laravel::test]
async fn an_mcp_client_acts_as_the_user_who_approved_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let client_id = register(&app).await;
    let tokens = authorize(&app, &user, &client_id).await;
    let access = tokens["access_token"].as_str().unwrap();

    let init = rpc(
        &app,
        access,
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "1" },
        }),
    )
    .await;
    assert_eq!(init["result"]["serverInfo"]["name"], "Laravel Rust Docs");

    let list = rpc(&app, access, "tools/list", json!({})).await;
    assert_eq!(tool_names(&list), ["search-docs", "read-doc", "who-am-i"]);
    let search = &list["result"]["tools"][0];
    assert_eq!(search["inputSchema"]["required"], json!(["query"]));
    assert_eq!(search["annotations"]["readOnlyHint"], true);

    let me = rpc(
        &app,
        access,
        "tools/call",
        json!({ "name": "who-am-i", "arguments": {} }),
    )
    .await;
    assert_eq!(me["result"]["structuredContent"]["email"], user.email);
    assert_eq!(me["result"]["structuredContent"]["scopes"], json!(["mcp:use"]));

    // Non-admins can't call a tool they can't see.
    let hidden = rpc(
        &app,
        access,
        "tools/call",
        json!({ "name": "team-stats", "arguments": {} }),
    )
    .await;
    assert!(hidden["error"].is_object(), "{hidden}");

    Ok(())
}

#[laravel::test]
async fn admins_see_admin_tools_that_query_the_database(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    User::factory().count(2).create().await?;
    let client_id = register(&app).await;
    let tokens = authorize(&app, &admin, &client_id).await;
    let access = tokens["access_token"].as_str().unwrap();

    let list = rpc(&app, access, "tools/list", json!({})).await;
    assert_eq!(tool_names(&list), ["search-docs", "read-doc", "who-am-i", "team-stats"]);

    let stats = rpc(
        &app,
        access,
        "tools/call",
        json!({ "name": "team-stats", "arguments": {} }),
    )
    .await;
    assert_eq!(stats["result"]["structuredContent"]["users"], 3);

    Ok(())
}

#[laravel::test]
async fn refresh_tokens_rotate_and_revoke_the_old_access_token(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let client_id = register(&app).await;
    let tokens = authorize(&app, &user, &client_id).await;
    let old_access = tokens["access_token"].as_str().unwrap();
    let refresh = tokens["refresh_token"].as_str().unwrap();

    let refreshed = app
        .post("/oauth/token")
        .form([
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
            ("client_id", client_id.as_str()),
        ])
        .await;
    refreshed.assert_ok();
    let new_access = refreshed.json()["access_token"].as_str().unwrap().to_owned();

    rpc(&app, &new_access, "tools/list", json!({})).await;
    app.post("/mcp")
        .token(old_access)
        .header("content-type", "application/json")
        .body("{}")
        .await
        .assert_status(401);

    app.post("/oauth/token")
        .form([
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
            ("client_id", client_id.as_str()),
        ])
        .await
        .assert_status(400);

    Ok(())
}

#[laravel::test]
async fn a_wrong_pkce_verifier_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let client_id = register(&app).await;
    let challenge = challenge();
    let approved = app
        .post("/oauth/authorize")
        .form([
            ("response_type", "code"),
            ("client_id", client_id.as_str()),
            ("redirect_uri", REDIRECT),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("decision", "approve"),
        ])
        .acting_as(&user)
        .await;
    let location = url::Url::parse(approved.header("location").unwrap()).unwrap();
    let code = location
        .query_pairs()
        .find(|(k, _)| k == "code")
        .unwrap()
        .1
        .into_owned();

    app.post("/oauth/token")
        .form([
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", REDIRECT),
            ("code_verifier", "not-the-verifier-at-all-but-long-enough-to-look-real"),
            ("client_id", client_id.as_str()),
        ])
        .await
        .assert_status(400)
        .assert_json_path("error", "invalid_grant");

    Ok(())
}

#[laravel::test]
async fn unregistered_redirect_uris_never_receive_a_redirect(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let client_id = register(&app).await;

    app.get(format!(
        "/oauth/authorize?response_type=code&client_id={client_id}&redirect_uri=https://evil.example/cb&code_challenge=x&code_challenge_method=S256"
    ))
    .acting_as(&user)
    .await
    .assert_status(400)
    .assert_see("redirect URI");

    Ok(())
}

#[laravel::test]
async fn search_docs_streams_progress_then_answers(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let client_id = register(&app).await;
    let tokens = authorize(&app, &user, &client_id).await;
    let access = tokens["access_token"].as_str().unwrap();

    let (content_type, messages) = rpc_stream(
        &app,
        access,
        "tools/call",
        json!({
            "name": "search-docs",
            "arguments": { "query": "durable workflow sleep", "limit": 3 },
            "_meta": { "progressToken": "search-1" },
        }),
    )
    .await;

    assert!(content_type.starts_with("text/event-stream"), "{content_type}");
    let (result, progress) = messages.split_last().unwrap();

    // One notification per guide, counting up to the total, before the result.
    let guides = app::docs::GUIDES.len();
    assert_eq!(progress.len(), guides);
    for (i, message) in progress.iter().enumerate() {
        assert_eq!(message["method"], "notifications/progress");
        assert_eq!(message["params"]["progressToken"], "search-1");
        assert_eq!(message["params"]["progress"], (i + 1) as f64);
        assert_eq!(message["params"]["total"], guides as f64);
    }
    assert!(
        progress
            .iter()
            .any(|m| m["params"]["message"].as_str().unwrap().starts_with("Read Workflows: "))
    );

    let found = &result["result"]["structuredContent"];
    assert_eq!(found["laravel_rust_version"], app::docs::LARAVEL_RUST_VERSION);
    assert_eq!(found["results"].as_array().unwrap().len(), 3);
    assert_eq!(found["results"][0]["guide"], "workflows");
    assert!(
        found["results"][0]["url"]
            .as_str()
            .unwrap()
            .starts_with("https://laravel.com/rust/docs/workflows#")
    );

    let binding = rpc(
        &app,
        access,
        "tools/call",
        json!({ "name": "search-docs", "arguments": { "query": "route model binding", "limit": 1 } }),
    )
    .await;
    assert_eq!(
        binding["result"]["structuredContent"]["results"][0]["url"],
        "https://laravel.com/rust/docs/models#route-model-binding"
    );

    // Following a result with read-doc returns that section's Markdown.
    let anchor = found["results"][0]["anchor"].as_str().unwrap();
    let section = rpc(
        &app,
        access,
        "tools/call",
        json!({ "name": "read-doc", "arguments": { "guide": "workflows", "anchor": anchor } }),
    )
    .await;
    let text = section["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains(&format!("<a name=\"{anchor}\">")), "{text}");

    // Without a progress token, the same call answers with plain JSON.
    let (content_type, messages) = rpc_stream(
        &app,
        access,
        "tools/call",
        json!({
            "name": "search-docs",
            "arguments": { "query": "durable workflow sleep" },
        }),
    )
    .await;
    assert!(content_type.starts_with("application/json"), "{content_type}");
    assert_eq!(messages.len(), 1);

    Ok(())
}

#[laravel::test]
async fn visitors_can_sign_up_and_see_how_to_connect(app: Application) -> laravel::Result<()> {
    let response = app
        .post("/register")
        .form([
            ("name", "Ada"),
            ("email", "Ada@Example.com"),
            ("password", "correct horse battery staple"),
            ("password_confirmation", "correct horse battery staple"),
        ])
        .await;
    response.assert_redirect_to("/");

    let user = User::first_where(User::email.eq("ada@example.com"))
        .await?
        .expect("the user was created");
    assert!(!user.is_admin);

    app.get("/")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_see("claude mcp add --transport http");

    Ok(())
}

fn sign_up_form(n: usize) -> Vec<(String, String)> {
    vec![
        ("name".into(), format!("User {n}")),
        ("email".into(), format!("user{n}@example.com")),
        ("password".into(), "correct horse battery staple".into()),
        ("password_confirmation".into(), "correct horse battery staple".into()),
    ]
}

#[laravel::test]
async fn sign_ups_are_limited_per_address(app: Application) {
    for n in 0..5 {
        app.post("/register").form(sign_up_form(n)).await.assert_redirect();
    }

    app.post("/register").form(sign_up_form(5)).await.assert_status(429);
}

#[laravel::test]
async fn logins_are_limited_per_address(app: Application) {
    for _ in 0..5 {
        app.post("/login")
            .form([("email", "nobody@example.com"), ("password", "wrong")])
            .await
            .assert_redirect();
    }

    app.post("/login")
        .form([("email", "nobody@example.com"), ("password", "wrong")])
        .await
        .assert_status(429);
}

#[laravel::test]
async fn client_registrations_are_limited_per_address(app: Application) {
    for _ in 0..10 {
        register(&app).await;
    }

    app.post("/oauth/register")
        .json(json!({ "client_name": "Flood", "redirect_uris": [REDIRECT] }))
        .await
        .assert_status(429);
}

#[laravel::test]
async fn each_user_gets_their_own_mcp_allowance(app: Application) -> laravel::Result<()> {
    let ada = User::factory().create().await?;
    let bob = User::factory().create().await?;
    let client_id = register(&app).await;
    let ada_token = authorize(&app, &ada, &client_id).await["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let bob_token = authorize(&app, &bob, &client_id).await["access_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let list = |token: String| {
        app.post("/mcp")
            .token(&token)
            .header("accept", "application/json, text/event-stream")
            .header("content-type", "application/json")
            .header("mcp-protocol-version", "2025-06-18")
            .body(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string())
    };

    for _ in 0..120 {
        list(ada_token.clone()).await.assert_ok();
    }
    list(ada_token).await.assert_status(429);
    list(bob_token).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn make_admin_leaves_exactly_one_administrator(app: Application) -> laravel::Result<()> {
    let old_admin = User::factory().admin().create().await?;
    let ed = User::factory().create().await?;

    app.command(&format!("users:make-admin {}", ed.email.to_uppercase()))
        .await
        .assert_successful()
        .assert_error_output_contains("is now the only administrator (1 demoted)");

    assert!(User::find(ed.id).await?.unwrap().is_admin);
    assert!(!User::find(old_admin.id).await?.unwrap().is_admin);

    app.command("users:make-admin missing@example.com")
        .await
        .assert_failed();

    Ok(())
}

#[laravel::test]
async fn the_login_page_shows_how_to_connect(app: Application) {
    let mcp_url = app.scope(async || laravel::url::to("/mcp")).await;

    app.get("/login")
        .await
        .assert_ok()
        .assert_see(&format!("claude mcp add --transport http laravel-rust-docs {mcp_url}"));
}
