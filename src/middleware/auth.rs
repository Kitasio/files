use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use crate::models::auth::AuthorizationEvent;
use crate::middleware::error::BlossomError;

pub struct RequireAuth {
    pub event: AuthorizationEvent,
}

pub struct OptionalAuth {
    pub event: Option<AuthorizationEvent>,
}

#[axum::async_trait]
impl<S> FromRequestParts<S> for RequireAuth
where
    S: Send + Sync,
{
    type Rejection = BlossomError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(header::AUTHORIZATION)
            .ok_or(BlossomError::Unauthorized("Missing Authorization header".to_string()))?
            .to_str()
            .map_err(|_| BlossomError::Unauthorized("Invalid Authorization header".to_string()))?;

        let base64_event = auth_header
            .strip_prefix("Nostr ")
            .ok_or(BlossomError::Unauthorized("Invalid Authorization scheme, expected 'Nostr <base64>'".to_string()))?;

        let event = AuthorizationEvent::from_base64(base64_event)
            .map_err(|e| BlossomError::Unauthorized(e))?;

        event.validate_basic()
            .map_err(|e| BlossomError::Unauthorized(e))?;

        Ok(RequireAuth { event })
    }
}

#[axum::async_trait]
impl<S> FromRequestParts<S> for OptionalAuth
where
    S: Send + Sync,
{
    type Rejection = BlossomError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let auth_header = match parts.headers.get(header::AUTHORIZATION) {
            Some(header) => header,
            None => return Ok(OptionalAuth { event: None }),
        };

        let auth_str = auth_header
            .to_str()
            .map_err(|_| BlossomError::Unauthorized("Invalid Authorization header".to_string()))?;

        let base64_event = auth_str
            .strip_prefix("Nostr ")
            .ok_or(BlossomError::Unauthorized("Invalid Authorization scheme, expected 'Nostr <base64>'".to_string()))?;

        let event = AuthorizationEvent::from_base64(base64_event)
            .map_err(|e| BlossomError::Unauthorized(e))?;

        event.validate_basic()
            .map_err(|e| BlossomError::Unauthorized(e))?;

        Ok(OptionalAuth { event: Some(event) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::NostrEvent;
    use base64::{Engine as _, engine::general_purpose};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn create_valid_event() -> NostrEvent {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        NostrEvent {
            id: "test_id".to_string(),
            pubkey: "test_pubkey".to_string(),
            kind: 24242,
            content: "Upload test".to_string(),
            created_at: now - 10,
            tags: vec![
                vec!["t".to_string(), "upload".to_string()],
                vec!["x".to_string(), "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553".to_string()],
                vec!["expiration".to_string(), (now + 3600).to_string()],
            ],
            sig: "test_sig".to_string(),
        }
    }

    #[test]
    fn test_authorization_event_from_base64() {
        let event = create_valid_event();
        let json = serde_json::to_string(&event).unwrap();
        let encoded = general_purpose::STANDARD.encode(&json);
        
        let result = AuthorizationEvent::from_base64(&encoded);
        assert!(result.is_ok());
    }
}
