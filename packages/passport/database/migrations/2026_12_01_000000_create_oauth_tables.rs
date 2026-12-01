use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("oauth_clients", |table| {
            table.uuid("id").primary();
            table.string("name");
            table.string("secret").nullable();
            table.json("redirect_uris");
            table.boolean("revoked").default(false);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("oauth_auth_codes", |table| {
            table.string("id").length(64).primary();
            table.uuid("client_id").index();
            table.big_integer("user_id").index();
            table.json("scopes");
            table.text("redirect_uri");
            table.string("code_challenge");
            table.boolean("revoked").default(false);
            table.timestamp("expires_at");
        })
        .await?;

    tx.schema()
        .create("oauth_access_tokens", |table| {
            table.string("id").length(64).primary();
            table.uuid("client_id").index();
            table.big_integer("user_id").index();
            table.json("scopes");
            table.boolean("revoked").default(false);
            table.timestamp("expires_at");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("oauth_refresh_tokens", |table| {
            table.string("id").length(64).primary();
            table.string("access_token_id").length(64).index();
            table.boolean("revoked").default(false);
            table.timestamp("expires_at");
        })
        .await
}
