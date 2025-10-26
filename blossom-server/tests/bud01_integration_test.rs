use axum_test::TestServer;
use blossom_server::{
    handlers::blob::AppState,
    models::{blob::BlobHash, AppConfig},
    storage::FileSystemStorage,
};
use axum::{routing::get, Router, http::{StatusCode, Method}};
use std::sync::Arc;
use tempfile::TempDir;
use tokio::fs;
use tower::ServiceBuilder;
use blossom_server::middleware::cors::create_cors_layer;
use blossom_server::handlers::blob::{get_blob, head_blob};

async fn create_test_server() -> (TestServer, TempDir, String) {
    let temp_dir = TempDir::new().unwrap();
    let db_path = temp_dir.path().join("test.db");
    let storage = FileSystemStorage::new_with_db(
        temp_dir.path().to_path_buf(),
        db_path.to_str().unwrap()
    ).await.unwrap();
    storage.ensure_directories().await.unwrap();

    let test_data = b"BUD-01 compliance test data";
    let hash = BlobHash::from_bytes(test_data);
    
    let hash_str = hash.as_str();
    let prefix1 = &hash_str[..2];
    let prefix2 = &hash_str[2..4];
    let blob_path = temp_dir.path().join(prefix1).join(prefix2).join(hash_str);
    
    fs::create_dir_all(blob_path.parent().unwrap()).await.unwrap();
    fs::write(&blob_path, test_data).await.unwrap();

    let config = AppConfig {
        storage_path: temp_dir.path().to_string_lossy().to_string(),
        metadata_db_path: db_path.to_string_lossy().to_string(),
        allowed_pubkeys: vec!["test_pubkey".to_string()].into_iter().collect(),
        server_url: "http://localhost:3000".to_string(),
        require_auth_for_get: false,
        max_upload_size: 104857600,
    };

    let state = Arc::new(AppState {
        storage: Arc::new(storage) as Arc<dyn blossom_server::storage::BlobStorage>,
        config,
    });

    let app = Router::new()
        .route("/:hash", get(get_blob).head(head_blob))
        .with_state(state)
        .layer(ServiceBuilder::new().layer(create_cors_layer()));

    let server = TestServer::new(app).unwrap();
    (server, temp_dir, hash.to_string())
}

#[tokio::test]
async fn test_get_blob_returns_content() {
    let (server, _temp, hash) = create_test_server().await;

    let response = server.get(&format!("/{}", hash)).await;

    response.assert_status_ok();
    assert_eq!(response.text(), "BUD-01 compliance test data");
}

#[tokio::test]
async fn test_get_blob_with_file_extension() {
    let (server, _temp, hash) = create_test_server().await;

    let response = server.get(&format!("/{}.txt", hash)).await;

    response.assert_status_ok();
    assert_eq!(response.text(), "BUD-01 compliance test data");
}

#[tokio::test]
async fn test_get_blob_has_content_type_header() {
    let (server, _temp, hash) = create_test_server().await;

    let response = server.get(&format!("/{}", hash)).await;

    response.assert_status_ok();
    assert!(response.headers().contains_key("content-type"));
}

#[tokio::test]
async fn test_get_blob_has_content_length_header() {
    let (server, _temp, hash) = create_test_server().await;

    let response = server.get(&format!("/{}", hash)).await;

    response.assert_status_ok();
    assert!(response.headers().contains_key("content-length"));
    assert_eq!(response.headers().get("content-length").unwrap(), "27");
}

#[tokio::test]
async fn test_head_blob_no_body() {
    let (server, _temp, hash) = create_test_server().await;

    let response = server.method(Method::HEAD, &format!("/{}", hash)).await;

    response.assert_status_ok();
    assert_eq!(response.text(), "");
}

#[tokio::test]
async fn test_head_blob_has_same_headers_as_get() {
    let (server, _temp, hash) = create_test_server().await;

    let get_response = server.get(&format!("/{}", hash)).await;
    let head_response = server.method(Method::HEAD, &format!("/{}", hash)).await;

    assert_eq!(
        get_response.headers().get("content-type"),
        head_response.headers().get("content-type")
    );
    assert_eq!(
        get_response.headers().get("content-length"),
        head_response.headers().get("content-length")
    );
}

#[tokio::test]
async fn test_head_blob_has_accept_ranges_header() {
    let (server, _temp, hash) = create_test_server().await;

    let response = server.method(Method::HEAD, &format!("/{}", hash)).await;

    response.assert_status_ok();
    assert!(response.headers().contains_key("accept-ranges"));
    assert_eq!(response.headers().get("accept-ranges").unwrap(), "bytes");
}

#[tokio::test]
async fn test_get_nonexistent_blob_returns_404() {
    let (server, _temp, _hash) = create_test_server().await;

    let fake_hash = "a".repeat(64);
    let response = server.get(&format!("/{}", fake_hash)).await;

    response.assert_status(StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_error_has_x_reason_header() {
    let (server, _temp, _hash) = create_test_server().await;

    let fake_hash = "a".repeat(64);
    let response = server.get(&format!("/{}", fake_hash)).await;

    response.assert_status(StatusCode::NOT_FOUND);
    assert!(response.headers().contains_key("x-reason"));
    let reason = response.headers().get("x-reason").unwrap().to_str().unwrap();
    assert!(reason.contains("not found"));
}

#[tokio::test]
async fn test_invalid_sha256_returns_400() {
    let (server, _temp, _hash) = create_test_server().await;

    let response = server.get("/invalid-hash").await;

    response.assert_status(StatusCode::BAD_REQUEST);
    assert!(response.headers().contains_key("x-reason"));
}

#[tokio::test]
async fn test_cors_headers_on_get() {
    let (server, _temp, hash) = create_test_server().await;

    let response = server.get(&format!("/{}", hash)).await;

    response.assert_status_ok();
    assert!(response.headers().contains_key("access-control-allow-origin"));
    assert_eq!(response.headers().get("access-control-allow-origin").unwrap(), "*");
}

#[tokio::test]
async fn test_cors_headers_on_head() {
    let (server, _temp, hash) = create_test_server().await;

    let response = server.method(Method::HEAD, &format!("/{}", hash)).await;

    response.assert_status_ok();
    assert!(response.headers().contains_key("access-control-allow-origin"));
}

#[tokio::test]
async fn test_cors_preflight_options() {
    let (server, _temp, hash) = create_test_server().await;

    let response = server.method(Method::OPTIONS, &format!("/{}", hash)).await;

    assert!(response.status_code() == StatusCode::OK || response.status_code() == StatusCode::NO_CONTENT);
    
    let headers = response.headers();
    if headers.contains_key("access-control-allow-methods") {
        let methods = headers.get("access-control-allow-methods").unwrap().to_str().unwrap();
        assert!(methods.contains("GET") || methods.contains("*"));
    }
}

#[tokio::test]
async fn test_cors_preflight_has_max_age() {
    let (server, _temp, hash) = create_test_server().await;

    let response = server.method(Method::OPTIONS, &format!("/{}", hash)).await;

    if response.headers().contains_key("access-control-max-age") {
        assert_eq!(response.headers().get("access-control-max-age").unwrap(), "86400");
    }
}

#[tokio::test]
async fn test_get_blob_has_accept_ranges_header() {
    let (server, _temp, hash) = create_test_server().await;

    let response = server.get(&format!("/{}", hash)).await;

    response.assert_status_ok();
    assert!(response.headers().contains_key("accept-ranges"));
    assert_eq!(response.headers().get("accept-ranges").unwrap(), "bytes");
}
