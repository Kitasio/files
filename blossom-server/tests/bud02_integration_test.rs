use axum_test::TestServer;
use blossom_server::{
    handlers::blob::{AppState, upload_blob, delete_blob, get_blob, list_blobs},
    models::{blob::{BlobHash, BlobDescriptor}, AppConfig, NostrEvent},
    storage::FileSystemStorage,
};
use axum::{routing::{put, get}, Router, http::StatusCode};
use std::sync::Arc;
use tempfile::TempDir;
use tower::ServiceBuilder;
use blossom_server::middleware::cors::create_cors_layer;
use base64::{Engine as _, engine::general_purpose};
use std::time::{SystemTime, UNIX_EPOCH};
use bytes::Bytes;

async fn create_test_server() -> (TestServer, TempDir, AppConfig) {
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
        max_upload_size: 104857600,
    };

    let state = Arc::new(AppState {
        storage: Arc::new(storage) as Arc<dyn blossom_server::storage::BlobStorage>,
        config: config.clone(),
    });

    let app = Router::new()
        .route("/upload", put(upload_blob))
        .route("/list/:pubkey", get(list_blobs))
        .route("/:hash", axum::routing::delete(delete_blob))
        .with_state(state)
        .layer(ServiceBuilder::new().layer(create_cors_layer()));

    let server = TestServer::new(app).unwrap();
    (server, temp_dir, config)
}

fn create_upload_auth_event(hash: &str, pubkey: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    
    let event = NostrEvent {
        id: "test_upload_id".to_string(),
        pubkey: pubkey.to_string(),
        kind: 24242,
        content: "Upload test file".to_string(),
        created_at: now - 10,
        tags: vec![
            vec!["t".to_string(), "upload".to_string()],
            vec!["x".to_string(), hash.to_string()],
            vec!["expiration".to_string(), (now + 3600).to_string()],
        ],
        sig: "test_signature".to_string(),
    };
    
    let json = serde_json::to_string(&event).unwrap();
    format!("Nostr {}", general_purpose::STANDARD.encode(&json))
}

fn create_delete_auth_event(hash: &str, pubkey: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    
    let event = NostrEvent {
        id: "test_delete_id".to_string(),
        pubkey: pubkey.to_string(),
        kind: 24242,
        content: "Delete test file".to_string(),
        created_at: now - 10,
        tags: vec![
            vec!["t".to_string(), "delete".to_string()],
            vec!["x".to_string(), hash.to_string()],
            vec!["expiration".to_string(), (now + 3600).to_string()],
        ],
        sig: "test_signature".to_string(),
    };
    
    let json = serde_json::to_string(&event).unwrap();
    format!("Nostr {}", general_purpose::STANDARD.encode(&json))
}

#[tokio::test]
async fn test_upload_with_valid_auth() {
    let (server, _temp, _config) = create_test_server().await;
    
    let test_data = b"Test file content for upload";
    let hash = BlobHash::from_bytes(test_data);
    let auth_header = create_upload_auth_event(hash.as_str(), "test_pubkey_authorized");
    
    let response = server
        .put("/upload")
        .add_header("Authorization", auth_header)
        .add_header("Content-Type", "text/plain")
        .bytes(Bytes::from(&test_data[..]))
        .await;
    
    response.assert_status_ok();
    
    let descriptor: BlobDescriptor = response.json();
    assert_eq!(descriptor.sha256, hash.to_string());
    assert_eq!(descriptor.size, test_data.len() as u64);
    assert!(descriptor.url.contains(&hash.to_string()));
}

#[tokio::test]
async fn test_upload_without_auth_fails() {
    let (server, _temp, _config) = create_test_server().await;
    
    let test_data = b"Test file content";
    
    let response = server
        .put("/upload")
        .bytes(Bytes::from(&test_data[..]))
        .await;
    
    response.assert_status(StatusCode::UNAUTHORIZED);
    assert!(response.headers().contains_key("x-reason"));
}

#[tokio::test]
async fn test_upload_with_wrong_pubkey_fails() {
    let (server, _temp, _config) = create_test_server().await;
    
    let test_data = b"Test file content";
    let hash = BlobHash::from_bytes(test_data);
    let auth_header = create_upload_auth_event(hash.as_str(), "unauthorized_pubkey");
    
    let response = server
        .put("/upload")
        .add_header("Authorization", auth_header)
        .bytes(Bytes::from(&test_data[..]))
        .await;
    
    response.assert_status(StatusCode::UNAUTHORIZED);
    let reason = response.headers().get("x-reason").unwrap().to_str().unwrap();
    assert!(reason.contains("not authorized"));
}

#[tokio::test]
async fn test_upload_with_wrong_hash_in_x_tag_fails() {
    let (server, _temp, _config) = create_test_server().await;
    
    let test_data = b"Test file content";
    let wrong_hash = "0".repeat(64);
    let auth_header = create_upload_auth_event(&wrong_hash, "test_pubkey_authorized");
    
    let response = server
        .put("/upload")
        .add_header("Authorization", auth_header)
        .bytes(Bytes::from(&test_data[..]))
        .await;
    
    response.assert_status(StatusCode::UNAUTHORIZED);
    let reason = response.headers().get("x-reason").unwrap().to_str().unwrap();
    assert!(reason.contains("does not match x tag"));
}

#[tokio::test]
async fn test_delete_with_valid_auth() {
    let (server, _temp, _config) = create_test_server().await;
    
    let test_data = b"Test file to delete";
    let hash = BlobHash::from_bytes(test_data);
    
    let upload_auth = create_upload_auth_event(hash.as_str(), "test_pubkey_authorized");
    server
        .put("/upload")
        .add_header("Authorization", upload_auth)
        .bytes(Bytes::from(&test_data[..]))
        .await
        .assert_status_ok();
    
    let delete_auth = create_delete_auth_event(hash.as_str(), "test_pubkey_authorized");
    let response = server
        .delete(&format!("/{}", hash))
        .add_header("Authorization", delete_auth)
        .await;
    
    response.assert_status_ok();
}

#[tokio::test]
async fn test_delete_without_auth_fails() {
    let (server, _temp, _config) = create_test_server().await;
    
    let hash = "a".repeat(64);
    let response = server.delete(&format!("/{}", hash)).await;
    
    response.assert_status(StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_delete_nonexistent_blob_fails() {
    let (server, _temp, _config) = create_test_server().await;
    
    let hash = "b".repeat(64);
    let delete_auth = create_delete_auth_event(&hash, "test_pubkey_authorized");
    
    let response = server
        .delete(&format!("/{}", hash))
        .add_header("Authorization", delete_auth)
        .await;
    
    response.assert_status(StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_upload_respects_cors() {
    let (server, _temp, _config) = create_test_server().await;
    
    let test_data = b"CORS test";
    let hash = BlobHash::from_bytes(test_data);
    let auth_header = create_upload_auth_event(hash.as_str(), "test_pubkey_authorized");
    
    let response = server
        .put("/upload")
        .add_header("Authorization", auth_header)
        .bytes(Bytes::from(&test_data[..]))
        .await;
    
    assert!(response.headers().contains_key("access-control-allow-origin"));
}

#[tokio::test]
async fn test_list_blobs_by_pubkey() {
    let (server, _temp, _config) = create_test_server().await;
    
    // Upload first blob
    let test_data1 = b"First test file";
    let hash1 = BlobHash::from_bytes(test_data1);
    let auth1 = create_upload_auth_event(hash1.as_str(), "test_pubkey_authorized");
    
    server
        .put("/upload")
        .add_header("Authorization", auth1)
        .add_header("Content-Type", "text/plain")
        .bytes(Bytes::from(&test_data1[..]))
        .await
        .assert_status_ok();
    
    // Upload second blob
    let test_data2 = b"Second test file";
    let hash2 = BlobHash::from_bytes(test_data2);
    let auth2 = create_upload_auth_event(hash2.as_str(), "test_pubkey_authorized");
    
    server
        .put("/upload")
        .add_header("Authorization", auth2)
        .add_header("Content-Type", "text/plain")
        .bytes(Bytes::from(&test_data2[..]))
        .await
        .assert_status_ok();
    
    // List blobs for this pubkey
    let response = server
        .get("/list/test_pubkey_authorized")
        .await;
    
    response.assert_status_ok();
    
    let blobs: Vec<BlobDescriptor> = response.json();
    assert_eq!(blobs.len(), 2);
    
    // Verify both blobs are in the list
    let hashes: Vec<String> = blobs.iter().map(|b| b.sha256.clone()).collect();
    assert!(hashes.contains(&hash1.to_string()));
    assert!(hashes.contains(&hash2.to_string()));
}

#[tokio::test]
async fn test_list_blobs_empty_for_unknown_pubkey() {
    let (server, _temp, _config) = create_test_server().await;
    
    let response = server
        .get("/list/unknown_pubkey")
        .await;
    
    response.assert_status_ok();
    
    let blobs: Vec<BlobDescriptor> = response.json();
    assert_eq!(blobs.len(), 0);
}

fn create_get_auth_event(hash: &str, pubkey: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    
    let event = NostrEvent {
        id: "test_get_id".to_string(),
        pubkey: pubkey.to_string(),
        kind: 24242,
        content: "Get test file".to_string(),
        created_at: now - 10,
        tags: vec![
            vec!["t".to_string(), "get".to_string()],
            vec!["x".to_string(), hash.to_string()],
            vec!["expiration".to_string(), (now + 3600).to_string()],
        ],
        sig: "test_signature".to_string(),
    };
    
    let json = serde_json::to_string(&event).unwrap();
    format!("Nostr {}", general_purpose::STANDARD.encode(&json))
}

async fn create_test_server_with_auth_for_get() -> (TestServer, TempDir, AppConfig) {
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
        require_auth_for_get: true,  // Auth required for GET
        max_upload_size: 104857600,
    };

    let state = Arc::new(AppState {
        storage: Arc::new(storage) as Arc<dyn blossom_server::storage::BlobStorage>,
        config: config.clone(),
    });

    let app = Router::new()
        .route("/upload", put(upload_blob))
        .route("/:hash", 
            get(get_blob)
            .delete(delete_blob)
        )
        .with_state(state)
        .layer(ServiceBuilder::new().layer(create_cors_layer()));

    let server = TestServer::new(app).unwrap();
    (server, temp_dir, config)
}

#[tokio::test]
async fn test_get_blob_with_auth_required_succeeds() {
    let (server, _temp, _config) = create_test_server_with_auth_for_get().await;
    
    // First upload a blob
    let test_data = b"Test file content";
    let hash = BlobHash::from_bytes(test_data);
    let upload_auth = create_upload_auth_event(hash.as_str(), "test_pubkey_authorized");
    
    server
        .put("/upload")
        .add_header("Authorization", upload_auth)
        .bytes(Bytes::from(&test_data[..]))
        .await
        .assert_status_ok();
    
    // Try to GET with auth
    let get_auth = create_get_auth_event(hash.as_str(), "test_pubkey_authorized");
    let response = server
        .get(&format!("/{}", hash))
        .add_header("Authorization", get_auth)
        .await;
    
    response.assert_status_ok();
    assert_eq!(response.text(), std::str::from_utf8(test_data).unwrap());
}

#[tokio::test]
async fn test_get_blob_with_auth_required_fails_without_auth() {
    let (server, _temp, _config) = create_test_server_with_auth_for_get().await;
    
    // First upload a blob
    let test_data = b"Test file content";
    let hash = BlobHash::from_bytes(test_data);
    let upload_auth = create_upload_auth_event(hash.as_str(), "test_pubkey_authorized");
    
    server
        .put("/upload")
        .add_header("Authorization", upload_auth)
        .bytes(Bytes::from(&test_data[..]))
        .await
        .assert_status_ok();
    
    // Try to GET without auth - should fail
    let response = server
        .get(&format!("/{}", hash))
        .await;
    
    response.assert_status(StatusCode::UNAUTHORIZED);
    assert!(response.headers().contains_key("x-reason"));
}

#[tokio::test]
async fn test_get_blob_with_auth_required_fails_with_wrong_pubkey() {
    let (server, _temp, _config) = create_test_server_with_auth_for_get().await;
    
    // First upload a blob
    let test_data = b"Test file content";
    let hash = BlobHash::from_bytes(test_data);
    let upload_auth = create_upload_auth_event(hash.as_str(), "test_pubkey_authorized");
    
    server
        .put("/upload")
        .add_header("Authorization", upload_auth)
        .bytes(Bytes::from(&test_data[..]))
        .await
        .assert_status_ok();
    
    // Try to GET with unauthorized pubkey
    let get_auth = create_get_auth_event(hash.as_str(), "unauthorized_pubkey");
    let response = server
        .get(&format!("/{}", hash))
        .add_header("Authorization", get_auth)
        .await;
    
    response.assert_status(StatusCode::UNAUTHORIZED);
}
