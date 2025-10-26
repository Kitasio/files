use tower_http::cors::{CorsLayer, Any};
use std::time::Duration;

#[cfg(test)]
use axum::http::Method;

pub fn create_cors_layer() -> CorsLayer {
    CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
        .expose_headers(Any)
        .max_age(Duration::from_secs(86400))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{routing::get, Router, http::StatusCode};
    use axum_test::TestServer;
    use tower::ServiceBuilder;

    async fn test_handler() -> &'static str {
        "ok"
    }

    #[tokio::test]
    async fn test_cors_headers_present() {
        let app = Router::new()
            .route("/test", get(test_handler))
            .layer(ServiceBuilder::new().layer(create_cors_layer()));

        let server = TestServer::new(app).unwrap();
        let response = server.get("/test").await;

        response.assert_status_ok();
        assert!(response.headers().contains_key("access-control-allow-origin"));
    }

    #[tokio::test]
    async fn test_cors_preflight_options() {
        let app = Router::new()
            .route("/test", get(test_handler))
            .layer(ServiceBuilder::new().layer(create_cors_layer()));

        let server = TestServer::new(app).unwrap();
        let response = server.method(Method::OPTIONS, "/test").await;

        assert!(response.status_code() == StatusCode::OK || response.status_code() == StatusCode::NO_CONTENT);
    }
}
