use axum::{
    body::Body,
    extract::Path,
    http::{HeaderMap, Method, StatusCode},
    response::Response,
};
use bytes::Bytes;

use crate::{models::Config, tor::TorClient};

/// Proxy upload requests to Tor server
pub async fn proxy_upload(
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    // Get server URL from environment
    let config = Config::from_env();
    let server_url = format!("{}/upload", config.default_server_url);
    
    tracing::info!("📤 Proxying upload request, body size: {} bytes", body.len());
    tracing::info!("🎯 Target URL: {}", server_url);
    
    // Get authorization header
    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            tracing::error!("❌ Missing authorization header");
            (
                StatusCode::UNAUTHORIZED,
                "Missing authorization header".to_string(),
            )
        })?;
    
    // Get content type
    let content_type = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream");
    
    tracing::debug!("📝 Content-Type: {}", content_type);
    
    // Get Tor client
    let tor_client = TorClient::global().map_err(|e| {
        tracing::error!("❌ Tor client error: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Tor client error: {}", e),
        )
    })?;
    
    // Build headers
    let request_headers = vec![
        ("Authorization".to_string(), auth.to_string()),
        ("Content-Type".to_string(), content_type.to_string()),
    ];
    
    // Send request through Tor
    let response = tor_client
        .request(Method::PUT, &server_url, request_headers, Some(body))
        .await
        .map_err(|e| {
            tracing::error!("❌ Tor request failed: {}", e);
            (
                StatusCode::BAD_GATEWAY,
                format!("Tor request failed: {}", e),
            )
        })?;
    
    tracing::info!("✓ Got response from Tor server, status: {}", response.status());
    
    // Convert reqwest::Response to axum::Response
    convert_reqwest_response(response).await
}

/// Proxy GET requests for blobs
pub async fn proxy_get(
    Path(hash): Path<String>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    let config = Config::from_env();
    let server_url = format!("{}/{}", config.default_server_url, hash);
    
    tracing::info!("📥 Proxying GET request for hash: {}", hash);
    tracing::info!("🎯 Target URL: {}", server_url);
    
    let tor_client = TorClient::global().map_err(|e| {
        tracing::error!("❌ Tor client error: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Tor client error: {}", e),
        )
    })?;
    
    // Get authorization header if present
    let mut request_headers = vec![];
    if let Some(auth) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        request_headers.push(("Authorization".to_string(), auth.to_string()));
        tracing::debug!("🔑 Authorization header present");
    }
    
    let response = tor_client
        .request(Method::GET, &server_url, request_headers, None)
        .await
        .map_err(|e| {
            tracing::error!("❌ Tor request failed: {}", e);
            (
                StatusCode::BAD_GATEWAY,
                format!("Tor request failed: {}", e),
            )
        })?;
    
    tracing::info!("✓ Got response from Tor server, status: {}", response.status());
    
    convert_reqwest_response(response).await
}

/// Proxy DELETE requests
pub async fn proxy_delete(
    Path(hash): Path<String>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    let config = Config::from_env();
    let server_url = format!("{}/{}", config.default_server_url, hash);
    
    tracing::info!("🗑️  Proxying DELETE request for hash: {}", hash);
    tracing::info!("🎯 Target URL: {}", server_url);
    
    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            tracing::error!("❌ Missing authorization header");
            (
                StatusCode::UNAUTHORIZED,
                "Missing authorization header".to_string(),
            )
        })?;
    
    let tor_client = TorClient::global().map_err(|e| {
        tracing::error!("❌ Tor client error: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Tor client error: {}", e),
        )
    })?;
    
    let request_headers = vec![("Authorization".to_string(), auth.to_string())];
    
    let response = tor_client
        .request(Method::DELETE, &server_url, request_headers, None)
        .await
        .map_err(|e| {
            tracing::error!("❌ Tor request failed: {}", e);
            (
                StatusCode::BAD_GATEWAY,
                format!("Tor request failed: {}", e),
            )
        })?;
    
    tracing::info!("✓ Got response from Tor server, status: {}", response.status());
    
    convert_reqwest_response(response).await
}

/// Proxy list requests
pub async fn proxy_list(Path(pubkey): Path<String>) -> Result<Response, (StatusCode, String)> {
    let config = Config::from_env();
    let server_url = format!("{}/list/{}", config.default_server_url, pubkey);
    
    tracing::info!("📋 Proxying list request for pubkey: {}", pubkey);
    tracing::info!("🎯 Target URL: {}", server_url);
    
    let tor_client = TorClient::global().map_err(|e| {
        tracing::error!("❌ Tor client error: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Tor client error: {}", e),
        )
    })?;
    
    let response = tor_client
        .request(Method::GET, &server_url, vec![], None)
        .await
        .map_err(|e| {
            tracing::error!("❌ Tor request failed: {}", e);
            (
                StatusCode::BAD_GATEWAY,
                format!("Tor request failed: {}", e),
            )
        })?;
    
    tracing::info!("✓ Got response from Tor server, status: {}", response.status());
    
    convert_reqwest_response(response).await
}

/// Convert reqwest::Response to axum::Response
async fn convert_reqwest_response(
    reqwest_response: reqwest::Response,
) -> Result<Response, (StatusCode, String)> {
    let status = reqwest_response.status();
    let headers = reqwest_response.headers().clone();
    
    // Get body bytes
    let body_bytes = reqwest_response
        .bytes()
        .await
        .map_err(|e| {
            (
                StatusCode::BAD_GATEWAY,
                format!("Failed to read response body: {}", e),
            )
        })?;
    
    // Build axum response
    let mut response = Response::builder()
        .status(status)
        .body(Body::from(body_bytes))
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to build response: {}", e),
            )
        })?;
    
    // Copy headers
    *response.headers_mut() = headers;
    
    Ok(response)
}
