use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};

#[cfg(test)]
use axum::http::Method;
use std::sync::Arc;
use crate::{
    middleware::error::BlossomError,
    models::blob::BlobHash,
    storage::BlobStorage,
};

pub struct AppState {
    pub storage: Arc<dyn BlobStorage>,
}

pub async fn get_blob(
    State(state): State<Arc<AppState>>,
    Path(path): Path<String>,
) -> Result<Response, BlossomError> {
    let (hash, _extension) = BlobHash::parse_with_extension(&path)
        .map_err(|e| BlossomError::BadRequest(e))?;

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
) -> Result<Response, BlossomError> {
    let (hash, _extension) = BlobHash::parse_with_extension(&path)
        .map_err(|e| BlossomError::BadRequest(e))?;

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
        let storage = FileSystemStorage::new(temp_dir.path().to_path_buf());
        storage.ensure_directories().await.unwrap();

        let test_data = b"hello world test data";
        let hash = BlobHash::from_bytes(test_data);
        
        let hash_str = hash.as_str();
        let prefix1 = &hash_str[..2];
        let prefix2 = &hash_str[2..4];
        let blob_path = temp_dir.path().join(prefix1).join(prefix2).join(hash_str);
        
        fs::create_dir_all(blob_path.parent().unwrap()).await.unwrap();
        fs::write(&blob_path, test_data).await.unwrap();

        let state = Arc::new(AppState {
            storage: Arc::new(storage),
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
