use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{home, registration, session};

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", session::create);
        route
            .post("/login", session::store)
            .middleware(Throttle::per_minute(5).bucket("login"));
        route.get("/register", registration::create);
        route
            .post("/register", registration::store)
            .middleware(Throttle::per_hour(5).bucket("register"));
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/", home::show);
        route.post("/logout", session::destroy);
    });
}
