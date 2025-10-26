use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use bytes::Bytes;

#[cfg(test)]
use axum::http::Method;
use std::sync::Arc;
use crate::{
    middleware::error::BlossomError,
    middleware::{RequireAuth, OptionalAuth},
    models::{blob::{BlobHash, BlobDescriptor}, auth::AuthVerb, AppConfig},
    storage::BlobStorage,
};

pub struct AppState {
    pub storage: Arc<dyn BlobStorage>,
    pub config: AppConfig,
}

pub async fn get_blob(
    State(state): State<Arc<AppState>>,
    Path(path): Path<String>,
    auth: OptionalAuth,
) -> Result<Response, BlossomError> {
    let (hash, _extension) = BlobHash::parse_with_extension(&path)
        .map_err(|e| BlossomError::BadRequest(e))?;

    // Check if auth is required for GET requests
    if state.config.require_auth_for_get {
        match &auth.event {
            Some(event) => {
                event.validate_verb(AuthVerb::Get)
                    .map_err(|e| BlossomError::Unauthorized(e))?;
                
                if !state.config.is_authorized(event.pubkey()) {
                    return Err(BlossomError::Unauthorized("Pubkey not authorized".to_string()));
                }
                
                event.validate_for_get(Some(hash.as_str()), Some(&state.config.server_url))
                    .map_err(|e| BlossomError::Unauthorized(e))?;
            }
            None => {
                return Err(BlossomError::Unauthorized("Authorization required for GET requests".to_string()));
            }
        }
    }

    let metadata = state.storage.metadata(&hash).await?;
    let data = state.storage.get(&hash).await?;

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        metadata.mime_type.parse().unwrap(),
    );
    headers.insert(
        header::CONTENT_LENGTH,
        metadata.size.to_string().parse().unwrap(),
    );
    headers.insert(
        header::ACCEPT_RANGES,
        "bytes".parse().unwrap(),
    );

    Ok((StatusCode::OK, headers, data).into_response())
}

pub async fn head_blob(
    State(state): State<Arc<AppState>>,
    Path(path): Path<String>,
    auth: OptionalAuth,
) -> Result<Response, BlossomError> {
    let (hash, _extension) = BlobHash::parse_with_extension(&path)
        .map_err(|e| BlossomError::BadRequest(e))?;

    // Check if auth is required for GET requests (HEAD uses same auth as GET)
    if state.config.require_auth_for_get {
        match &auth.event {
            Some(event) => {
                event.validate_verb(AuthVerb::Get)
                    .map_err(|e| BlossomError::Unauthorized(e))?;
                
                if !state.config.is_authorized(event.pubkey()) {
                    return Err(BlossomError::Unauthorized("Pubkey not authorized".to_string()));
                }
                
                event.validate_for_get(Some(hash.as_str()), Some(&state.config.server_url))
                    .map_err(|e| BlossomError::Unauthorized(e))?;
            }
            None => {
                return Err(BlossomError::Unauthorized("Authorization required for HEAD requests".to_string()));
            }
        }
    }

    let metadata = state.storage.metadata(&hash).await?;

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        metadata.mime_type.parse().unwrap(),
    );
    headers.insert(
        header::CONTENT_LENGTH,
        metadata.size.to_string().parse().unwrap(),
    );
    headers.insert(
        header::ACCEPT_RANGES,
        "bytes".parse().unwrap(),
    );

    Ok((StatusCode::OK, headers).into_response())
}

pub async fn upload_blob(
    State(state): State<Arc<AppState>>,
    auth: RequireAuth,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<BlobDescriptor>, BlossomError> {
    auth.event.validate_verb(AuthVerb::Upload)
        .map_err(|e| BlossomError::Unauthorized(e))?;
    
    if !state.config.is_authorized(auth.event.pubkey()) {
        return Err(BlossomError::Unauthorized("Pubkey not authorized".to_string()));
    }
    
    if body.len() > state.config.max_upload_size as usize {
        return Err(BlossomError::BadRequest(format!(
            "File too large: {} bytes (max: {} bytes)",
            body.len(),
            state.config.max_upload_size
        )));
    }
    
    let data = body.to_vec();
    let hash = BlobHash::from_bytes(&data);
    let x_tags = auth.event.event.get_x_tags();
    
    if !x_tags.contains(&hash.to_string()) {
        return Err(BlossomError::Unauthorized(
            "Hash does not match x tag in authorization event".to_string()
        ));
    }
    
    let mime_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|h| h.to_str().ok())
        .map(|s| s.to_string());
    
    let descriptor = state.storage.put_with_owner(
        data,
        mime_type,
        auth.event.pubkey(),
        &state.config.server_url,
    ).await?;
    
    Ok(Json(descriptor))
}

pub async fn delete_blob(
    State(state): State<Arc<AppState>>,
    Path(path): Path<String>,
    auth: RequireAuth,
) -> Result<StatusCode, BlossomError> {
    let (hash, _) = BlobHash::parse_with_extension(&path)
        .map_err(|e| BlossomError::BadRequest(e))?;
    
    auth.event.validate_verb(AuthVerb::Delete)
        .map_err(|e| BlossomError::Unauthorized(e))?;
    
    if !state.config.is_authorized(auth.event.pubkey()) {
        return Err(BlossomError::Unauthorized("Pubkey not authorized".to_string()));
    }
    
    let x_tags = auth.event.event.get_x_tags();
    if !x_tags.contains(&hash.to_string()) {
        return Err(BlossomError::Unauthorized(
            "Hash does not match x tag in authorization event".to_string()
        ));
    }
    
    state.storage.delete(&hash).await?;
    
    Ok(StatusCode::OK)
}

pub async fn list_blobs(
    State(state): State<Arc<AppState>>,
    Path(pubkey): Path<String>,
) -> Result<Json<Vec<BlobDescriptor>>, BlossomError> {
    let blobs = state.storage.list_by_pubkey(&pubkey, &state.config.server_url).await
        .map_err(|e| BlossomError::InternalError(e.to_string()))?;
    
    Ok(Json(blobs))
}

pub async fn head_upload_requirements(
    State(state): State<Arc<AppState>>,
    auth: OptionalAuth,
    headers: HeaderMap,
) -> Result<Response, BlossomError> {
    // Extract X-SHA-256 header
    let sha256_header = headers
        .get("X-SHA-256")
        .or_else(|| headers.get("x-sha-256"));
    
    let sha256 = if let Some(header_value) = sha256_header {
        let hash_str = header_value
            .to_str()
            .map_err(|_| BlossomError::BadRequest("Invalid X-SHA-256 header format".to_string()))?;
        
        // Validate hash format
        BlobHash::new(hash_str.to_string())
            .map_err(|e| BlossomError::BadRequest(format!("Invalid X-SHA-256 header format: {}", e)))?
    } else {
        return Err(BlossomError::BadRequest("Missing X-SHA-256 header".to_string()));
    };
    
    // Extract X-Content-Length header
    let content_length_header = headers
        .get("X-Content-Length")
        .or_else(|| headers.get("x-content-length"));
    
    let content_length = if let Some(header_value) = content_length_header {
        let length_str = header_value
            .to_str()
            .map_err(|_| BlossomError::BadRequest("Invalid X-Content-Length header format".to_string()))?;
        
        length_str.parse::<u64>()
            .map_err(|_| BlossomError::BadRequest("X-Content-Length must be a valid number".to_string()))?
    } else {
        return Err(BlossomError::BadRequest("Missing X-Content-Length header".to_string()));
    };
    
    // Extract X-Content-Type header (optional)
    let _content_type = headers
        .get("X-Content-Type")
        .or_else(|| headers.get("x-content-type"))
        .and_then(|h| h.to_str().ok())
        .map(|s| s.to_string());
    
    // Check if authorization is required or provided
    if let Some(event) = &auth.event {
        // Validate authorization event
        event.validate_verb(AuthVerb::Upload)
            .map_err(|e| BlossomError::Unauthorized(e))?;
        
        // Check if pubkey is authorized
        if !state.config.is_authorized(event.pubkey()) {
            return Err(BlossomError::Unauthorized("Pubkey not authorized".to_string()));
        }
        
        // Validate that the hash matches the x tag
        let x_tags = event.event.get_x_tags();
        if !x_tags.contains(&sha256.to_string()) {
            return Err(BlossomError::Unauthorized(
                "Hash does not match x tag in authorization event".to_string()
            ));
        }
    } else {
        // If no auth provided, check if it's required
        // For now, we always require auth for uploads
        return Err(BlossomError::Unauthorized("Authorization required for uploading".to_string()));
    }
    
    // Check file size limit
    if content_length > state.config.max_upload_size {
        return Err(BlossomError::PayloadTooLarge(format!(
            "File too large: {} bytes (max: {} bytes)",
            content_length,
            state.config.max_upload_size
        )));
    }
    
    // All checks passed
    Ok(StatusCode::OK.into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::FileSystemStorage;
    use tempfile::TempDir;
    use tokio::fs;
    use axum::{routing::get, Router};
    use axum_test::TestServer;

    async fn create_test_app() -> (Router, TempDir, String) {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        let storage = FileSystemStorage::new_with_db(
            temp_dir.path().to_path_buf(),
            db_path.to_str().unwrap()
        ).await.unwrap();
        storage.ensure_directories().await.unwrap();

        let test_data = b"hello world test data";
        let hash = BlobHash::from_bytes(test_data);
        
        let hash_str = hash.as_str();
        let prefix1 = &hash_str[..2];
        let prefix2 = &hash_str[2..4];
        let blob_path = temp_dir.path().join(prefix1).join(prefix2).join(hash_str);
        
        fs::create_dir_all(blob_path.parent().unwrap()).await.unwrap();
        fs::write(&blob_path, test_data).await.unwrap();

        let config = AppConfig {
            storage_path: temp_dir.path().to_string_lossy().to_string(),
            metadata_db_path: temp_dir.path().join("test.db").to_string_lossy().to_string(),
            allowed_pubkeys: vec!["test_pubkey".to_string()].into_iter().collect(),
            server_url: "http://localhost:3000".to_string(),
            require_auth_for_get: false,
            max_upload_size: 104857600,
        };

        let state = Arc::new(AppState {
            storage: Arc::new(storage),
            config,
        });

        let app = Router::new()
            .route("/:hash", get(get_blob).head(head_blob))
            .with_state(state);

        (app, temp_dir, hash.to_string())
    }

    #[tokio::test]
    async fn test_get_blob_success() {
        let (app, _temp, hash) = create_test_app().await;
        let server = TestServer::new(app).unwrap();

        let response = server.get(&format!("/{}", hash)).await;

        response.assert_status_ok();
        assert_eq!(response.text(), "hello world test data");
    }

    #[tokio::test]
    async fn test_get_blob_with_extension() {
        let (app, _temp, hash) = create_test_app().await;
        let server = TestServer::new(app).unwrap();

        let response = server.get(&format!("/{}.txt", hash)).await;

        response.assert_status_ok();
        assert_eq!(response.text(), "hello world test data");
    }

    #[tokio::test]
    async fn test_get_blob_has_headers() {
        let (app, _temp, hash) = create_test_app().await;
        let server = TestServer::new(app).unwrap();

        let response = server.get(&format!("/{}", hash)).await;

        response.assert_status_ok();
        let headers = response.headers();
        assert!(headers.contains_key("content-type"));
        assert!(headers.contains_key("content-length"));
        assert!(headers.contains_key("accept-ranges"));
        assert_eq!(headers.get("accept-ranges").unwrap(), "bytes");
    }

    #[tokio::test]
    async fn test_get_blob_not_found() {
        let (app, _temp, _hash) = create_test_app().await;
        let server = TestServer::new(app).unwrap();

        let fake_hash = "a".repeat(64);
        let response = server.get(&format!("/{}", fake_hash)).await;

        response.assert_status(StatusCode::NOT_FOUND);
        assert!(response.headers().contains_key("x-reason"));
    }

    #[tokio::test]
    async fn test_head_blob_success() {
        let (app, _temp, hash) = create_test_app().await;
        let server = TestServer::new(app).unwrap();

        let response = server.method(Method::HEAD, &format!("/{}", hash)).await;

        response.assert_status_ok();
        assert_eq!(response.text(), "");
    }

    #[tokio::test]
    async fn test_head_blob_has_headers() {
        let (app, _temp, hash) = create_test_app().await;
        let server = TestServer::new(app).unwrap();

        let response = server.method(Method::HEAD, &format!("/{}", hash)).await;

        response.assert_status_ok();
        let headers = response.headers();
        assert!(headers.contains_key("content-type"));
        assert!(headers.contains_key("content-length"));
        assert!(headers.contains_key("accept-ranges"));
    }

    #[tokio::test]
    async fn test_invalid_hash() {
        let (app, _temp, _hash) = create_test_app().await;
        let server = TestServer::new(app).unwrap();

        let response = server.get("/invalid-hash").await;

        response.assert_status(StatusCode::BAD_REQUEST);
        assert!(response.headers().contains_key("x-reason"));
    }
}
