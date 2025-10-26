use super::NostrEvent;
use std::time::{SystemTime, UNIX_EPOCH};
use base64::{Engine as _, engine::general_purpose};

#[derive(Debug, Clone, PartialEq)]
pub enum AuthVerb {
    Get,
    Upload,
    List,
    Delete,
}

impl AuthVerb {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "get" => Some(AuthVerb::Get),
            "upload" => Some(AuthVerb::Upload),
            "list" => Some(AuthVerb::List),
            "delete" => Some(AuthVerb::Delete),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            AuthVerb::Get => "get",
            AuthVerb::Upload => "upload",
            AuthVerb::List => "list",
            AuthVerb::Delete => "delete",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AuthorizationEvent {
    pub event: NostrEvent,
}

impl AuthorizationEvent {
    pub fn new(event: NostrEvent) -> Self {
        Self { event }
    }

    pub fn from_base64(encoded: &str) -> Result<Self, String> {
        let decoded = general_purpose::STANDARD.decode(encoded)
            .map_err(|e| format!("Failed to decode base64: {}", e))?;
        
        let event: NostrEvent = serde_json::from_slice(&decoded)
            .map_err(|e| format!("Failed to parse JSON: {}", e))?;
        
        Ok(Self::new(event))
    }

    pub fn validate_basic(&self) -> Result<(), String> {
        if !self.event.is_valid_kind_24242() {
            return Err("Event kind must be 24242".to_string());
        }

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        // if !self.event.is_created_in_past(now) {
        //     return Err("Event created_at must be in the past".to_string());
        // }

        if !self.event.is_not_expired(now) {
            return Err("Event has expired or missing expiration tag".to_string());
        }

        Ok(())
    }

    pub fn get_verb(&self) -> Option<AuthVerb> {
        self.event.get_t_tag()
            .and_then(|t| AuthVerb::from_str(&t))
    }

    pub fn validate_verb(&self, expected: AuthVerb) -> Result<(), String> {
        match self.get_verb() {
            Some(verb) if verb == expected => Ok(()),
            Some(verb) => Err(format!(
                "Invalid verb: expected {}, got {}",
                expected.as_str(),
                verb.as_str()
            )),
            None => Err("Missing t tag".to_string()),
        }
    }

    pub fn validate_for_get(&self, sha256: Option<&str>, server_url: Option<&str>) -> Result<(), String> {
        self.validate_basic()?;
        self.validate_verb(AuthVerb::Get)?;

        let x_tags = self.event.get_x_tags();
        let server_tag = self.event.get_server_tag();

        if let Some(hash) = sha256 {
            if x_tags.contains(&hash.to_string()) {
                return Ok(());
            }
        }

        if let Some(url) = server_url {
            if let Some(ref tag_url) = server_tag {
                if tag_url == url {
                    return Ok(());
                }
            }
        }

        if !x_tags.is_empty() || server_tag.is_some() {
            Err("Authorization does not grant access to this blob".to_string())
        } else {
            Err("Authorization must contain x tag(s) or server tag".to_string())
        }
    }

    pub fn pubkey(&self) -> &str {
        &self.event.pubkey
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_valid_event() -> NostrEvent {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        NostrEvent {
            id: "test_id".to_string(),
            pubkey: "test_pubkey".to_string(),
            kind: 24242,
            content: "Get bitcoin.pdf".to_string(),
            created_at: now - 10,
            tags: vec![
                vec!["t".to_string(), "get".to_string()],
                vec!["x".to_string(), "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553".to_string()],
                vec!["expiration".to_string(), (now + 3600).to_string()],
            ],
            sig: "test_sig".to_string(),
        }
    }

    #[test]
    fn test_auth_verb_from_str() {
        assert_eq!(AuthVerb::from_str("get"), Some(AuthVerb::Get));
        assert_eq!(AuthVerb::from_str("upload"), Some(AuthVerb::Upload));
        assert_eq!(AuthVerb::from_str("list"), Some(AuthVerb::List));
        assert_eq!(AuthVerb::from_str("delete"), Some(AuthVerb::Delete));
        assert_eq!(AuthVerb::from_str("invalid"), None);
    }

    #[test]
    fn test_validate_basic_success() {
        let auth = AuthorizationEvent::new(create_valid_event());
        assert!(auth.validate_basic().is_ok());
    }

    #[test]
    fn test_validate_basic_wrong_kind() {
        let mut event = create_valid_event();
        event.kind = 1;
        let auth = AuthorizationEvent::new(event);
        assert!(auth.validate_basic().is_err());
    }

    #[test]
    fn test_validate_basic_future_created_at() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        let mut event = create_valid_event();
        event.created_at = now + 3600;
        let auth = AuthorizationEvent::new(event);
        assert!(auth.validate_basic().is_err());
    }

    #[test]
    fn test_validate_basic_expired() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        let mut event = create_valid_event();
        event.tags = vec![
            vec!["t".to_string(), "get".to_string()],
            vec!["expiration".to_string(), (now - 10).to_string()],
        ];
        let auth = AuthorizationEvent::new(event);
        assert!(auth.validate_basic().is_err());
    }

    #[test]
    fn test_get_verb() {
        let auth = AuthorizationEvent::new(create_valid_event());
        assert_eq!(auth.get_verb(), Some(AuthVerb::Get));
    }

    #[test]
    fn test_validate_verb() {
        let auth = AuthorizationEvent::new(create_valid_event());
        assert!(auth.validate_verb(AuthVerb::Get).is_ok());
        assert!(auth.validate_verb(AuthVerb::Upload).is_err());
    }

    #[test]
    fn test_validate_for_get_with_matching_x_tag() {
        let auth = AuthorizationEvent::new(create_valid_event());
        let result = auth.validate_for_get(
            Some("b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553"),
            None
        );
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_for_get_with_server_tag() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        let mut event = create_valid_event();
        event.tags = vec![
            vec!["t".to_string(), "get".to_string()],
            vec!["server".to_string(), "https://cdn.example.com/".to_string()],
            vec!["expiration".to_string(), (now + 3600).to_string()],
        ];
        
        let auth = AuthorizationEvent::new(event);
        let result = auth.validate_for_get(None, Some("https://cdn.example.com/"));
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_for_get_no_match() {
        let auth = AuthorizationEvent::new(create_valid_event());
        let result = auth.validate_for_get(Some("wrong_hash"), None);
        assert!(result.is_err());
    }

    #[test]
    fn test_from_base64() {
        let event = create_valid_event();
        let json = serde_json::to_string(&event).unwrap();
        let encoded = general_purpose::STANDARD.encode(&json);
        
        let result = AuthorizationEvent::from_base64(&encoded);
        assert!(result.is_ok());
        
        let auth = result.unwrap();
        assert_eq!(auth.event.pubkey, "test_pubkey");
    }

    #[test]
    fn test_pubkey() {
        let auth = AuthorizationEvent::new(create_valid_event());
        assert_eq!(auth.pubkey(), "test_pubkey");
    }
}
