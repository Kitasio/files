use axum::{
    body::Body,
    extract::Path,
    http::{HeaderMap, Method, StatusCode},
    response::Response,
};
use bytes::Bytes;
use serde_json::Value;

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
    tracing::info!("📋 Response headers: {:?}", response.headers());
    
    // Convert reqwest::Response to axum::Response with URL rewriting
    convert_reqwest_response_with_url_rewrite(response).await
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
    
    convert_reqwest_response_with_url_rewrite(response).await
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

/// Convert reqwest::Response to axum::Response with URL rewriting
async fn convert_reqwest_response_with_url_rewrite(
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
    
    // Log response body from onion service
    tracing::info!("📦 Response body size: {} bytes", body_bytes.len());
    if let Ok(body_str) = std::str::from_utf8(&body_bytes) {
        tracing::info!("📄 Response body from onion service:\n{}", body_str);
    } else {
        tracing::warn!("⚠️  Response body is not valid UTF-8 (binary data)");
    }
    
    // Check if response is JSON and rewrite URLs if needed
    let is_json = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.contains("application/json"))
        .unwrap_or(false);
    
    let final_body = if is_json && status.is_success() {
        let rewritten = rewrite_urls_in_json(&body_bytes)
            .unwrap_or_else(|| body_bytes.to_vec());
        
        // Log the rewritten body
        if let Ok(rewritten_str) = std::str::from_utf8(&rewritten) {
            tracing::info!("🔄 Rewritten response body:\n{}", rewritten_str);
        }
        
        rewritten
    } else {
        body_bytes.to_vec()
    };
    
    // Build axum response
    let mut response = Response::builder()
        .status(status)
        .body(Body::from(final_body))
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

/// Rewrite .onion URLs to gateway URLs in JSON responses
fn rewrite_urls_in_json(body: &[u8]) -> Option<Vec<u8>> {
    let config = Config::from_env();
    rewrite_urls_in_json_with_config(body, &config.default_server_url, &config.gateway_url)
}

/// Rewrite .onion URLs to gateway URLs in JSON responses (with explicit config)
fn rewrite_urls_in_json_with_config(body: &[u8], onion_url: &str, gateway_url: &str) -> Option<Vec<u8>> {
    // Parse JSON
    let mut json: Value = serde_json::from_slice(body).ok()?;
    
    // Recursively rewrite URLs
    rewrite_urls_recursive(&mut json, onion_url, gateway_url);
    
    // Serialize back to JSON
    serde_json::to_vec(&json).ok()
}

/// Recursively rewrite URLs in JSON values
fn rewrite_urls_recursive(value: &mut Value, onion_url: &str, gateway_url: &str) {
    match value {
        Value::String(s) => {
            // Replace onion URL with gateway URL
            if s.starts_with(onion_url) {
                *s = s.replace(onion_url, gateway_url);
            }
        }
        Value::Array(arr) => {
            for item in arr.iter_mut() {
                rewrite_urls_recursive(item, onion_url, gateway_url);
            }
        }
        Value::Object(obj) => {
            for (_key, val) in obj.iter_mut() {
                rewrite_urls_recursive(val, onion_url, gateway_url);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rewrite_urls_in_blob_descriptor() {
        let json_input = r#"{
            "url": "http://test.onion:3000/abc123.jpg",
            "sha256": "abc123",
            "size": 1024,
            "type": "image/jpeg",
            "uploaded": 1234567890
        }"#;
        
        let result = rewrite_urls_in_json_with_config(
            json_input.as_bytes(),
            "http://test.onion:3000",
            "http://gateway.example.com"
        ).unwrap();
        let result_json: Value = serde_json::from_slice(&result).unwrap();
        
        assert_eq!(
            result_json["url"].as_str().unwrap(),
            "http://gateway.example.com/abc123.jpg"
        );
        assert_eq!(result_json["sha256"].as_str().unwrap(), "abc123");
    }

    #[test]
    fn test_rewrite_urls_in_array_of_descriptors() {
        let json_input = r#"[
            {
                "url": "http://test.onion:3000/file1.pdf",
                "sha256": "hash1",
                "size": 2048,
                "type": "application/pdf",
                "uploaded": 1234567890
            },
            {
                "url": "http://test.onion:3000/file2.png",
                "sha256": "hash2",
                "size": 4096,
                "type": "image/png",
                "uploaded": 1234567891
            }
        ]"#;
        
        let result = rewrite_urls_in_json_with_config(
            json_input.as_bytes(),
            "http://test.onion:3000",
            "http://gateway.example.com"
        ).unwrap();
        let result_json: Value = serde_json::from_slice(&result).unwrap();
        
        assert_eq!(
            result_json[0]["url"].as_str().unwrap(),
            "http://gateway.example.com/file1.pdf"
        );
        assert_eq!(
            result_json[1]["url"].as_str().unwrap(),
            "http://gateway.example.com/file2.png"
        );
    }

    #[test]
    fn test_rewrite_urls_preserves_non_matching_urls() {
        let json_input = r#"{
            "url": "http://other-server.com/file.jpg",
            "sha256": "abc123"
        }"#;
        
        let result = rewrite_urls_in_json_with_config(
            json_input.as_bytes(),
            "http://test.onion:3000",
            "http://gateway.example.com"
        ).unwrap();
        let result_json: Value = serde_json::from_slice(&result).unwrap();
        
        // URL should remain unchanged
        assert_eq!(
            result_json["url"].as_str().unwrap(),
            "http://other-server.com/file.jpg"
        );
    }
}
