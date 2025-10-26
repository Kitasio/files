use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use crate::storage::StorageError;

#[derive(Debug)]
pub enum BlossomError {
    NotFound(String),
    Unauthorized(String),
    BadRequest(String),
    InternalError(String),
    PayloadTooLarge(String),
}

impl BlossomError {
    fn status_code(&self) -> StatusCode {
        match self {
            BlossomError::NotFound(_) => StatusCode::NOT_FOUND,
            BlossomError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            BlossomError::BadRequest(_) => StatusCode::BAD_REQUEST,
            BlossomError::InternalError(_) => StatusCode::INTERNAL_SERVER_ERROR,
            BlossomError::PayloadTooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
        }
    }

    fn reason(&self) -> &str {
        match self {
            BlossomError::NotFound(msg) => msg,
            BlossomError::Unauthorized(msg) => msg,
            BlossomError::BadRequest(msg) => msg,
            BlossomError::InternalError(msg) => msg,
            BlossomError::PayloadTooLarge(msg) => msg,
        }
    }
}

impl IntoResponse for BlossomError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        let reason = self.reason().to_string();

        (
            status,
            [("X-Reason", reason.clone())],
            reason,
        )
            .into_response()
    }
}

impl From<StorageError> for BlossomError {
    fn from(err: StorageError) -> Self {
        match err {
            StorageError::NotFound(hash) => BlossomError::NotFound(format!("Blob not found: {}", hash)),
            StorageError::InvalidHash(msg) => BlossomError::InternalError(msg),
            StorageError::Io(e) => BlossomError::InternalError(format!("IO error: {}", e)),
            StorageError::UploadFailed(msg) => BlossomError::InternalError(format!("Upload failed: {}", msg)),
            StorageError::DeleteFailed(msg) => BlossomError::InternalError(format!("Delete failed: {}", msg)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{routing::get, Router};
    use axum_test::TestServer;

    async fn error_handler() -> Result<String, BlossomError> {
        Err(BlossomError::NotFound("test blob".to_string()))
    }

    async fn unauthorized_handler() -> Result<String, BlossomError> {
        Err(BlossomError::Unauthorized("Invalid authorization".to_string()))
    }

    #[tokio::test]
    async fn test_error_response_has_x_reason_header() {
        let app = Router::new().route("/error", get(error_handler));
        let server = TestServer::new(app).unwrap();

        let response = server.get("/error").await;

        response.assert_status(StatusCode::NOT_FOUND);
        let headers = response.headers();
        assert!(headers.contains_key("x-reason"));
        let reason = headers.get("x-reason").unwrap().to_str().unwrap();
        assert!(reason.contains("test blob"));
    }

    #[tokio::test]
    async fn test_unauthorized_error() {
        let app = Router::new().route("/auth", get(unauthorized_handler));
        let server = TestServer::new(app).unwrap();

        let response = server.get("/auth").await;

        response.assert_status(StatusCode::UNAUTHORIZED);
        let headers = response.headers();
        assert_eq!(headers.get("x-reason").unwrap(), "Invalid authorization");
    }

    #[tokio::test]
    async fn test_error_status_codes() {
        assert_eq!(BlossomError::NotFound("".to_string()).status_code(), StatusCode::NOT_FOUND);
        assert_eq!(BlossomError::Unauthorized("".to_string()).status_code(), StatusCode::UNAUTHORIZED);
        assert_eq!(BlossomError::BadRequest("".to_string()).status_code(), StatusCode::BAD_REQUEST);
        assert_eq!(BlossomError::InternalError("".to_string()).status_code(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
