use laravel::foundation::ApplicationBuilder;
use laravel::{Application, model};
use mcp::McpServiceProvider;
use passport::PassportServiceProvider;

use crate::models::User;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(PassportServiceProvider::<User>::new());
            providers.add(McpServiceProvider);
        })
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .routes(routes::ai::routes)
                .health("/up");
        })
}

pub fn create() -> Application {
    configure().create()
}
