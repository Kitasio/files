use axum::{routing::{get, put}, Router};
use std::sync::Arc;
use std::path::PathBuf;
use tower::ServiceBuilder;
use crate::handlers::{home::home_handler, blob::{get_blob, head_blob, upload_blob, delete_blob, list_blobs, head_upload_requirements, AppState}};
use crate::middleware::cors::create_cors_layer;
use crate::models::AppConfig;
use crate::storage::FileSystemStorage;

/// Creates and configures the application router with all routes.
///
/// Currently includes:
/// - GET "/" - Home page handler
/// - GET "/:hash" - Get blob by SHA256 hash
/// - HEAD "/:hash" - Get blob metadata by SHA256 hash
/// - PUT "/upload" - Upload blob with authorization
/// - HEAD "/upload" - Check upload requirements (BUD-06)
/// - DELETE "/:hash" - Delete blob with authorization
pub async fn create_router() -> Router {
    let config = AppConfig::from_env().expect("Failed to load configuration from .env");
    
    let storage_path = PathBuf::from(&config.storage_path);
    let storage = FileSystemStorage::new_with_db(storage_path, &config.metadata_db_path)
        .await
        .expect("Failed to initialize storage");
    
    // Ensure storage directories exist
    storage.ensure_directories().await.expect("Failed to create storage directories");
    
    let state = Arc::new(AppState {
        storage: Arc::new(storage) as Arc<dyn crate::storage::BlobStorage>,
        config,
    });

    Router::new()
        .route("/", get(home_handler))
        .route("/upload", put(upload_blob).head(head_upload_requirements))
        .route("/list/:pubkey", get(list_blobs))
        .route("/:hash", 
            get(get_blob)
            .head(head_blob)
            .delete(delete_blob)
        )
        .with_state(state)
        .layer(ServiceBuilder::new().layer(create_cors_layer()))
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
    let app = create_router().await;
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
        let app = create_router().await;
        let server = TestServer::new(app).expect("Failed to create test server");
        
        let response = server.get("/").await;
        
        response.assert_status_ok();
    }

    #[tokio::test]
    async fn test_home_route_returns_html() {
        let app = create_router().await;
        let server = TestServer::new(app).expect("Failed to create test server");
        
        let response = server.get("/").await;
        
        response.assert_status_ok();
        assert!(response.text().contains("Blossom"));
    }

    #[tokio::test]
    async fn test_cors_headers_on_home() {
        let app = create_router().await;
        let server = TestServer::new(app).expect("Failed to create test server");
        
        let response = server.get("/").await;
        
        response.assert_status_ok();
        assert!(response.headers().contains_key("access-control-allow-origin"));
    }
}
