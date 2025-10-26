use sha2::{Sha256, Digest};
use std::fmt;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlobHash(String);

impl BlobHash {
    pub fn new(hash: String) -> Result<Self, String> {
        if hash.len() != 64 {
            return Err("SHA256 hash must be 64 characters".to_string());
        }

        if !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("SHA256 hash must contain only hex characters".to_string());
        }

        Ok(Self(hash.to_lowercase()))
    }

    pub fn from_bytes(data: &[u8]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(data);
        let result = hasher.finalize();
        Self(hex::encode(result))
    }

    pub fn parse_with_extension(path: &str) -> Result<(Self, Option<String>), String> {
        let path = path.trim_start_matches('/');
        
        if let Some(dot_pos) = path.rfind('.') {
            let hash_part = &path[..dot_pos];
            let ext = &path[dot_pos..];
            
            if hash_part.len() == 64 {
                return Ok((Self::new(hash_part.to_string())?, Some(ext.to_string())));
            }
        }
        
        Ok((Self::new(path.to_string())?, None))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn to_storage_path(&self, base_dir: &str) -> String {
        let prefix1 = &self.0[..2];
        let prefix2 = &self.0[2..4];
        format!("{}/{}/{}/{}", base_dir, prefix1, prefix2, self.0)
    }
}

impl fmt::Display for BlobHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone)]
pub struct BlobMetadata {
    pub hash: BlobHash,
    pub size: u64,
    pub mime_type: String,
}

impl BlobMetadata {
    pub fn new(hash: BlobHash, size: u64, mime_type: String) -> Self {
        Self {
            hash,
            size,
            mime_type,
        }
    }

    pub fn detect_mime_type(filename: Option<&str>, data: Option<&[u8]>) -> String {
        if let Some(name) = filename {
            if let Some(guess) = mime_guess::from_path(name).first() {
                return guess.to_string();
            }
        }

        if let Some(bytes) = data {
            if let Some(kind) = infer::get(bytes) {
                return kind.mime_type().to_string();
            }
        }

        "application/octet-stream".to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlobDescriptor {
    pub url: String,
    pub sha256: String,
    pub size: u64,
    #[serde(rename = "type")]
    pub mime_type: String,
    pub uploaded: i64,
}

impl BlobDescriptor {
    pub fn new(
        server_url: &str,
        hash: &BlobHash,
        size: u64,
        mime_type: String,
        uploaded: i64,
        extension: Option<&str>,
    ) -> Self {
        let ext = extension
            .or_else(|| {
                mime_guess::get_mime_extensions_str(&mime_type)
                    .and_then(|exts| exts.first().copied())
            })
            .map(|e| format!(".{}", e))
            .unwrap_or_default();
        
        let url = format!("{}/{}{}", server_url.trim_end_matches('/'), hash, ext);
        
        Self {
            url,
            sha256: hash.to_string(),
            size,
            mime_type,
            uploaded,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_blob_hash_new_valid() {
        let hash = "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553";
        let result = BlobHash::new(hash.to_string());
        assert!(result.is_ok());
        assert_eq!(result.unwrap().as_str(), hash);
    }

    #[test]
    fn test_blob_hash_new_invalid_length() {
        let hash = "too_short";
        let result = BlobHash::new(hash.to_string());
        assert!(result.is_err());
    }

    #[test]
    fn test_blob_hash_new_invalid_chars() {
        let hash = "g1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553";
        let result = BlobHash::new(hash.to_string());
        assert!(result.is_err());
    }

    #[test]
    fn test_blob_hash_from_bytes() {
        let data = b"hello world";
        let hash = BlobHash::from_bytes(data);
        assert_eq!(hash.as_str().len(), 64);
    }

    #[test]
    fn test_blob_hash_parse_with_extension() {
        let path = "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553.pdf";
        let result = BlobHash::parse_with_extension(path);
        assert!(result.is_ok());
        
        let (hash, ext) = result.unwrap();
        assert_eq!(hash.as_str(), "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553");
        assert_eq!(ext, Some(".pdf".to_string()));
    }

    #[test]
    fn test_blob_hash_parse_without_extension() {
        let path = "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553";
        let result = BlobHash::parse_with_extension(path);
        assert!(result.is_ok());
        
        let (hash, ext) = result.unwrap();
        assert_eq!(hash.as_str(), "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553");
        assert_eq!(ext, None);
    }

    #[test]
    fn test_blob_hash_to_storage_path() {
        let hash = BlobHash::new("b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553".to_string()).unwrap();
        let path = hash.to_storage_path("/data/blobs");
        assert_eq!(path, "/data/blobs/b1/67/b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553");
    }

    #[test]
    fn test_blob_metadata_detect_mime_type_from_filename() {
        let mime = BlobMetadata::detect_mime_type(Some("test.pdf"), None);
        assert_eq!(mime, "application/pdf");

        let mime = BlobMetadata::detect_mime_type(Some("test.png"), None);
        assert_eq!(mime, "image/png");
    }

    #[test]
    fn test_blob_metadata_detect_mime_type_default() {
        let mime = BlobMetadata::detect_mime_type(None, None);
        assert_eq!(mime, "application/octet-stream");
    }
}
