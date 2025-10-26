use std::collections::HashSet;
use nostr::key::PublicKey;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub storage_path: String,
    pub metadata_db_path: String,
    pub allowed_pubkeys: HashSet<String>,
    pub server_url: String,
    pub require_auth_for_get: bool,
    pub max_upload_size: u64,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        dotenvy::dotenv().ok();
        
        let storage_path = std::env::var("BLOSSOM_STORAGE_PATH")
            .unwrap_or_else(|_| "./data/blobs".to_string());
        
        let metadata_db_path = std::env::var("METADATA_DB_PATH")
            .unwrap_or_else(|_| "./data/metadata.db".to_string());
        
        let server_url = std::env::var("SERVER_URL")
            .unwrap_or_else(|_| "http://localhost:3000".to_string());
        
        let allowed_pubkeys_str = std::env::var("ALLOWED_PUBKEYS")
            .map_err(|_| "ALLOWED_PUBKEYS not set in .env file".to_string())?;
        
        let allowed_pubkeys = parse_pubkeys(&allowed_pubkeys_str)?;
        
        let require_auth_for_get = std::env::var("REQUIRE_AUTH_FOR_GET")
            .unwrap_or_else(|_| "false".to_string())
            .parse()
            .unwrap_or(false);
        
        let max_upload_size = std::env::var("MAX_UPLOAD_SIZE")
            .unwrap_or_else(|_| "104857600".to_string())
            .parse()
            .unwrap_or(104857600);
        
        Ok(Self {
            storage_path,
            metadata_db_path,
            allowed_pubkeys,
            server_url,
            require_auth_for_get,
            max_upload_size,
        })
    }
    
    pub fn is_authorized(&self, pubkey: &str) -> bool {
        self.allowed_pubkeys.contains(pubkey)
    }
}

fn parse_pubkeys(input: &str) -> Result<HashSet<String>, String> {
    let mut pubkeys = HashSet::new();
    
    for s in input.split(',') {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            continue;
        }
        
        let hex_pubkey = if trimmed.starts_with("npub") {
            PublicKey::parse(trimmed)
                .map(|pk| pk.to_hex())
                .map_err(|e| format!("Invalid npub '{}': {}", trimmed, e))?
        } else {
            // Validate it's proper hex format
            if trimmed.len() != 64 {
                return Err(format!("Invalid pubkey '{}': must be 64 hex characters or npub format", trimmed));
            }
            trimmed.to_string()
        };
        
        pubkeys.insert(hex_pubkey);
    }
    
    if pubkeys.is_empty() {
        return Err("ALLOWED_PUBKEYS is empty - at least one pubkey must be configured".to_string());
    }
    
    Ok(pubkeys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_pubkeys_hex() {
        let input = "3bf0c63fcb93463407af97a5e5ee64fa883d107ef9e558472c4eb9aaaefa459d";
        let result = parse_pubkeys(input).unwrap();
        assert_eq!(result.len(), 1);
        assert!(result.contains("3bf0c63fcb93463407af97a5e5ee64fa883d107ef9e558472c4eb9aaaefa459d"));
    }

    #[test]
    fn test_parse_pubkeys_multiple() {
        let input = "3bf0c63fcb93463407af97a5e5ee64fa883d107ef9e558472c4eb9aaaefa459d,b53185b9f27962ebdf76b8a9b0a84cd8b27f9f3d4abd59f715788a3bf9e7f75e";
        let result = parse_pubkeys(input).unwrap();
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn test_parse_pubkeys_with_whitespace() {
        let input = " 3bf0c63fcb93463407af97a5e5ee64fa883d107ef9e558472c4eb9aaaefa459d , b53185b9f27962ebdf76b8a9b0a84cd8b27f9f3d4abd59f715788a3bf9e7f75e ";
        let result = parse_pubkeys(input).unwrap();
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn test_parse_pubkeys_empty() {
        let input = "";
        let result = parse_pubkeys(input);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_pubkeys_invalid_hex() {
        let input = "invalid";
        let result = parse_pubkeys(input);
        assert!(result.is_err());
    }

    #[test]
    fn test_is_authorized() {
        let config = AppConfig {
            storage_path: "./data".to_string(),
            metadata_db_path: "./data/metadata.db".to_string(),
            allowed_pubkeys: vec![
                "3bf0c63fcb93463407af97a5e5ee64fa883d107ef9e558472c4eb9aaaefa459d".to_string()
            ].into_iter().collect(),
            server_url: "http://localhost:3000".to_string(),
            require_auth_for_get: false,
            max_upload_size: 104857600,
        };
        
        assert!(config.is_authorized("3bf0c63fcb93463407af97a5e5ee64fa883d107ef9e558472c4eb9aaaefa459d"));
        assert!(!config.is_authorized("b53185b9f27962ebdf76b8a9b0a84cd8b27f9f3d4abd59f715788a3bf9e7f75e"));
    }
}
