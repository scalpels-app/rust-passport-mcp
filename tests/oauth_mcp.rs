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
    let query = url::form_urlencoded::Serializer::new(String::new()).extend_pairs(params).finish();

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

async fn rpc(app: &Application, token: &str, method: &str, params: serde_json::Value) -> serde_json::Value {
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
    response.json()
}

fn tool_names(list: &serde_json::Value) -> Vec<String> {
    list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_owned()).collect()
}

#[laravel::test]
async fn clients_discover_the_authorization_server(app: Application) {
    let response = app.post("/mcp").header("content-type", "application/json").body("{}").await;
    response.assert_status(401);
    let challenge = response.header("www-authenticate").unwrap().to_owned();
    assert!(challenge.contains("/.well-known/oauth-protected-resource/mcp"), "{challenge}");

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

    let init = rpc(&app, access, "initialize", json!({
        "protocolVersion": "2025-06-18",
        "capabilities": {},
        "clientInfo": { "name": "test", "version": "1" },
    }))
    .await;
    assert_eq!(init["result"]["serverInfo"]["name"], "Laravel Rust Demo");

    let list = rpc(&app, access, "tools/list", json!({})).await;
    assert_eq!(tool_names(&list), ["who-am-i", "current-weather"]);
    let weather = &list["result"]["tools"][1];
    assert_eq!(weather["inputSchema"]["required"], json!(["location"]));
    assert_eq!(weather["annotations"]["readOnlyHint"], true);

    let me = rpc(&app, access, "tools/call", json!({ "name": "who-am-i", "arguments": {} })).await;
    assert_eq!(me["result"]["structuredContent"]["email"], user.email);
    assert_eq!(me["result"]["structuredContent"]["scopes"], json!(["mcp:use"]));

    let call = rpc(&app, access, "tools/call", json!({
        "name": "current-weather",
        "arguments": { "location": "Zurich", "units": "fahrenheit" },
    }))
    .await;
    assert_eq!(call["result"]["content"][0]["text"], "It's 70°F and sunny in Zurich.");

    // Non-admins can't call a tool they can't see.
    let hidden = rpc(&app, access, "tools/call", json!({ "name": "team-stats", "arguments": {} })).await;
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
    assert_eq!(tool_names(&list), ["who-am-i", "current-weather", "team-stats"]);

    let stats = rpc(&app, access, "tools/call", json!({ "name": "team-stats", "arguments": {} })).await;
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
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh), ("client_id", client_id.as_str())])
        .await;
    refreshed.assert_ok();
    let new_access = refreshed.json()["access_token"].as_str().unwrap().to_owned();

    rpc(&app, &new_access, "tools/list", json!({})).await;
    app.post("/mcp").token(old_access).header("content-type", "application/json").body("{}").await.assert_status(401);

    app.post("/oauth/token")
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh), ("client_id", client_id.as_str())])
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
    let code = location.query_pairs().find(|(k, _)| k == "code").unwrap().1.into_owned();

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
