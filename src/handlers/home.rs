use crate::templates::HomeTemplate;

/// Handles requests to the home page.
///
/// Returns a rendered HTML template containing a "Hello World" message.
pub async fn home_handler() -> HomeTemplate {
    HomeTemplate
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::response::IntoResponse;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn test_home_handler_returns_ok_status() {
        let response = home_handler().await.into_response();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_home_handler_contains_hello_world() {
        let response = home_handler().await.into_response();
        let (parts, body) = response.into_parts();
        
        let bytes = axum::body::to_bytes(body, usize::MAX)
            .await
            .expect("Failed to read body");
        let body_str = String::from_utf8(bytes.to_vec())
            .expect("Body is not valid UTF-8");
        
        assert_eq!(parts.status, StatusCode::OK);
        assert!(body_str.contains("Hello World"));
    }
}
