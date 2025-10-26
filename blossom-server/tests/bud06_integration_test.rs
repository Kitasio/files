use axum_test::TestServer;
use axum::http::{Method, StatusCode};
use base64::{Engine as _, engine::general_purpose};
use blossom_server::{
    handlers::blob::{AppState, head_upload_requirements},
    models::{blob::BlobHash, AppConfig, NostrEvent},
    storage::FileSystemStorage,
};
use axum::{routing::head, Router};
use std::sync::Arc;
use tempfile::TempDir;
use tower::ServiceBuilder;
use blossom_server::middleware::cors::create_cors_layer;
use std::time::{SystemTime, UNIX_EPOCH};

async fn create_test_server() -> (TestServer, TempDir) {
    let temp_dir = TempDir::new().unwrap();
    let db_path = temp_dir.path().join("test.db");
    let storage = FileSystemStorage::new_with_db(
        temp_dir.path().to_path_buf(),
        db_path.to_str().unwrap()
    ).await.unwrap();
    storage.ensure_directories().await.unwrap();

    let config = AppConfig {
        storage_path: temp_dir.path().to_string_lossy().to_string(),
        metadata_db_path: db_path.to_string_lossy().to_string(),
        allowed_pubkeys: vec!["test_pubkey_authorized".to_string()].into_iter().collect(),
        server_url: "http://localhost:3000".to_string(),
        require_auth_for_get: false,
        max_upload_size: 104857600, // 100MB
    };

    let state = Arc::new(AppState {
        storage: Arc::new(storage) as Arc<dyn blossom_server::storage::BlobStorage>,
        config,
    });

    let app = Router::new()
        .route("/upload", head(head_upload_requirements))
        .with_state(state)
        .layer(ServiceBuilder::new().layer(create_cors_layer()));

    let server = TestServer::new(app).unwrap();
    (server, temp_dir)
}

fn create_auth_event(verb: &str, hash: &str, pubkey: &str) -> NostrEvent {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    
    NostrEvent {
        id: format!("test_{}_id", verb),
        pubkey: pubkey.to_string(),
        kind: 24242,
        content: format!("{} test file", verb),
        created_at: now - 10,
        tags: vec![
            vec!["t".to_string(), verb.to_string()],
            vec!["x".to_string(), hash.to_string()],
            vec!["expiration".to_string(), (now + 3600).to_string()],
        ],
        sig: "test_signature".to_string(),
    }
}

#[tokio::test]
async fn test_head_upload_success() {
    let (server, _temp) = create_test_server().await;
    
    let test_data = b"test file content for upload check";
    let hash = BlobHash::from_bytes(test_data);
    
    let auth_event = create_auth_event("upload", hash.as_str(), "test_pubkey_authorized");
    let auth_header = format!("Nostr {}", general_purpose::STANDARD.encode(serde_json::to_string(&auth_event).unwrap()));
    
    let response = server
        .method(Method::HEAD, "/upload")
        .add_header("Authorization", &auth_header)
        .add_header("X-SHA-256", hash.as_str())
        .add_header("X-Content-Length", test_data.len().to_string())
        .add_header("X-Content-Type", "text/plain")
        .await;
    
    response.assert_status_ok();
}

#[tokio::test]
async fn test_head_upload_missing_sha256_header() {
    let (server, _temp) = create_test_server().await;
    
    let test_data = b"test file";
    let hash = BlobHash::from_bytes(test_data);
    
    let auth_event = create_auth_event("upload", hash.as_str(), "test_pubkey_authorized");
    let auth_header = format!("Nostr {}", general_purpose::STANDARD.encode(serde_json::to_string(&auth_event).unwrap()));
    
    let response = server
        .method(Method::HEAD, "/upload")
        .add_header("Authorization", &auth_header)
        .add_header("X-Content-Length", test_data.len().to_string())
        .await;
    
    response.assert_status(StatusCode::BAD_REQUEST);
    assert!(response.headers().contains_key("x-reason"));
    let reason = response.headers().get("x-reason").unwrap().to_str().unwrap();
    assert!(reason.contains("Missing X-SHA-256"));
}

#[tokio::test]
async fn test_head_upload_missing_content_length() {
    let (server, _temp) = create_test_server().await;
    
    let test_data = b"test file";
    let hash = BlobHash::from_bytes(test_data);
    
    let auth_event = create_auth_event("upload", hash.as_str(), "test_pubkey_authorized");
    let auth_header = format!("Nostr {}", general_purpose::STANDARD.encode(serde_json::to_string(&auth_event).unwrap()));
    
    let response = server
        .method(Method::HEAD, "/upload")
        .add_header("Authorization", &auth_header)
        .add_header("X-SHA-256", hash.as_str())
        .await;
    
    response.assert_status(StatusCode::BAD_REQUEST);
    assert!(response.headers().contains_key("x-reason"));
    let reason = response.headers().get("x-reason").unwrap().to_str().unwrap();
    assert!(reason.contains("Missing X-Content-Length"));
}

#[tokio::test]
async fn test_head_upload_invalid_sha256_format() {
    let (server, _temp) = create_test_server().await;
    
    let invalid_hash = "not-a-valid-hash";
    
    let auth_event = create_auth_event("upload", invalid_hash, "test_pubkey_authorized");
    let auth_header = format!("Nostr {}", general_purpose::STANDARD.encode(serde_json::to_string(&auth_event).unwrap()));
    
    let response = server
        .method(Method::HEAD, "/upload")
        .add_header("Authorization", &auth_header)
        .add_header("X-SHA-256", invalid_hash)
        .add_header("X-Content-Length", "100")
        .await;
    
    response.assert_status(StatusCode::BAD_REQUEST);
    assert!(response.headers().contains_key("x-reason"));
    let reason = response.headers().get("x-reason").unwrap().to_str().unwrap();
    assert!(reason.contains("Invalid X-SHA-256"));
}

#[tokio::test]
async fn test_head_upload_file_too_large() {
    let (server, _temp) = create_test_server().await;
    
    let test_data = b"test file";
    let hash = BlobHash::from_bytes(test_data);
    
    let auth_event = create_auth_event("upload", hash.as_str(), "test_pubkey_authorized");
    let auth_header = format!("Nostr {}", general_purpose::STANDARD.encode(serde_json::to_string(&auth_event).unwrap()));
    
    // Set size larger than max_upload_size (104857600 bytes = 100MB)
    let too_large_size = "200000000"; // 200MB
    
    let response = server
        .method(Method::HEAD, "/upload")
        .add_header("Authorization", &auth_header)
        .add_header("X-SHA-256", hash.as_str())
        .add_header("X-Content-Length", too_large_size)
        .await;
    
    response.assert_status(StatusCode::PAYLOAD_TOO_LARGE);
    assert!(response.headers().contains_key("x-reason"));
    let reason = response.headers().get("x-reason").unwrap().to_str().unwrap();
    assert!(reason.contains("File too large"));
}

#[tokio::test]
async fn test_head_upload_missing_authorization() {
    let (server, _temp) = create_test_server().await;
    
    let test_data = b"test file";
    let hash = BlobHash::from_bytes(test_data);
    
    let response = server
        .method(Method::HEAD, "/upload")
        .add_header("X-SHA-256", hash.as_str())
        .add_header("X-Content-Length", test_data.len().to_string())
        .await;
    
    response.assert_status(StatusCode::UNAUTHORIZED);
    assert!(response.headers().contains_key("x-reason"));
    let reason = response.headers().get("x-reason").unwrap().to_str().unwrap();
    assert!(reason.contains("Authorization required"));
}

#[tokio::test]
async fn test_head_upload_unauthorized_pubkey() {
    let (server, _temp) = create_test_server().await;
    
    let test_data = b"test file";
    let hash = BlobHash::from_bytes(test_data);
    
    let auth_event = create_auth_event("upload", hash.as_str(), "unauthorized_pubkey");
    let auth_header = format!("Nostr {}", general_purpose::STANDARD.encode(serde_json::to_string(&auth_event).unwrap()));
    
    let response = server
        .method(Method::HEAD, "/upload")
        .add_header("Authorization", &auth_header)
        .add_header("X-SHA-256", hash.as_str())
        .add_header("X-Content-Length", test_data.len().to_string())
        .await;
    
    response.assert_status(StatusCode::UNAUTHORIZED);
    assert!(response.headers().contains_key("x-reason"));
    let reason = response.headers().get("x-reason").unwrap().to_str().unwrap();
    assert!(reason.contains("not authorized"));
}

#[tokio::test]
async fn test_head_upload_hash_mismatch() {
    let (server, _temp) = create_test_server().await;
    
    let test_data = b"test file";
    let hash = BlobHash::from_bytes(test_data);
    let wrong_hash = "a".repeat(64);
    
    // Auth event with different hash than request header
    let auth_event = create_auth_event("upload", &wrong_hash, "test_pubkey_authorized");
    let auth_header = format!("Nostr {}", general_purpose::STANDARD.encode(serde_json::to_string(&auth_event).unwrap()));
    
    let response = server
        .method(Method::HEAD, "/upload")
        .add_header("Authorization", &auth_header)
        .add_header("X-SHA-256", hash.as_str())
        .add_header("X-Content-Length", test_data.len().to_string())
        .await;
    
    response.assert_status(StatusCode::UNAUTHORIZED);
    assert!(response.headers().contains_key("x-reason"));
    let reason = response.headers().get("x-reason").unwrap().to_str().unwrap();
    assert!(reason.contains("does not match x tag"));
}

#[tokio::test]
async fn test_head_upload_wrong_verb() {
    let (server, _temp) = create_test_server().await;
    
    let test_data = b"test file";
    let hash = BlobHash::from_bytes(test_data);
    
    // Use wrong verb (delete instead of upload)
    let auth_event = create_auth_event("delete", hash.as_str(), "test_pubkey_authorized");
    let auth_header = format!("Nostr {}", general_purpose::STANDARD.encode(serde_json::to_string(&auth_event).unwrap()));
    
    let response = server
        .method(Method::HEAD, "/upload")
        .add_header("Authorization", &auth_header)
        .add_header("X-SHA-256", hash.as_str())
        .add_header("X-Content-Length", test_data.len().to_string())
        .await;
    
    response.assert_status(StatusCode::UNAUTHORIZED);
    assert!(response.headers().contains_key("x-reason"));
}

#[tokio::test]
async fn test_head_upload_case_insensitive_headers() {
    let (server, _temp) = create_test_server().await;
    
    let test_data = b"test file content";
    let hash = BlobHash::from_bytes(test_data);
    
    let auth_event = create_auth_event("upload", hash.as_str(), "test_pubkey_authorized");
    let auth_header = format!("Nostr {}", general_purpose::STANDARD.encode(serde_json::to_string(&auth_event).unwrap()));
    
    // Test with lowercase headers
    let response = server
        .method(Method::HEAD, "/upload")
        .add_header("Authorization", &auth_header)
        .add_header("x-sha-256", hash.as_str())
        .add_header("x-content-length", test_data.len().to_string())
        .add_header("x-content-type", "application/octet-stream")
        .await;
    
    response.assert_status_ok();
}
