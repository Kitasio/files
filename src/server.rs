use axum::{routing::get, Router};
use crate::handlers::home::home_handler;

/// Creates and configures the application router with all routes.
///
/// Currently includes:
/// - GET "/" - Home page handler
pub fn create_router() -> Router {
    Router::new().route("/", get(home_handler))
}

/// Starts the HTTP server on 0.0.0.0:3000.
///
/// This is the main entry point for running the server. It creates the router,
/// binds to the specified address, and serves incoming requests.
///
/// # Errors
///
/// Returns an error if the server fails to bind to the address or encounters
/// a runtime error during operation.
pub async fn run_server() -> Result<(), std::io::Error> {
    let app = create_router();
    let address = "0.0.0.0:3000";
    let listener = tokio::net::TcpListener::bind(address).await?;
    
    println!("Server running on http://{}", address);
    
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum_test::TestServer;

    #[tokio::test]
    async fn test_router_has_home_route() {
        let app = create_router();
        let server = TestServer::new(app).expect("Failed to create test server");
        
        let response = server.get("/").await;
        
        response.assert_status_ok();
    }

    #[tokio::test]
    async fn test_home_route_returns_html() {
        let app = create_router();
        let server = TestServer::new(app).expect("Failed to create test server");
        
        let response = server.get("/").await;
        
        response.assert_status_ok();
        assert!(response.text().contains("Hello World"));
    }
}
