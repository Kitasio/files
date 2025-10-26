use crate::models::blob::{BlobHash, BlobMetadata, BlobDescriptor};
use std::path::PathBuf;
use tokio::fs;
use tokio::io::AsyncReadExt;
use async_trait::async_trait;
use std::collections::HashMap;
use tokio::sync::RwLock;

#[async_trait]
pub trait BlobStorage: Send + Sync {
    async fn get(&self, hash: &BlobHash) -> Result<Vec<u8>, StorageError>;
    async fn has(&self, hash: &BlobHash) -> Result<bool, StorageError>;
    async fn metadata(&self, hash: &BlobHash) -> Result<BlobMetadata, StorageError>;
    async fn put(&self, data: Vec<u8>, mime_type: Option<String>) -> Result<BlobMetadata, StorageError>;
    async fn delete(&self, hash: &BlobHash) -> Result<(), StorageError>;
    async fn put_with_owner(&self, data: Vec<u8>, mime_type: Option<String>, owner_pubkey: &str, server_url: &str) -> Result<BlobDescriptor, StorageError>;
    async fn list_by_pubkey(&self, pubkey: &str) -> Result<Vec<BlobDescriptor>, StorageError>;
}

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("Blob not found: {0}")]
    NotFound(String),
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Invalid hash: {0}")]
    InvalidHash(String),
    
    #[error("Upload failed: {0}")]
    UploadFailed(String),
    
    #[error("Delete failed: {0}")]
    DeleteFailed(String),
}

pub struct FileSystemStorage {
    base_path: PathBuf,
    // In-memory metadata tracking: hash -> (pubkey, BlobDescriptor)
    metadata_db: RwLock<HashMap<String, (String, BlobDescriptor)>>,
}

impl FileSystemStorage {
    pub fn new(base_path: PathBuf) -> Self {
        Self {
            base_path,
            metadata_db: RwLock::new(HashMap::new()),
        }
    }

    fn get_blob_path(&self, hash: &BlobHash) -> PathBuf {
        let hash_str = hash.as_str();
        let prefix1 = &hash_str[..2];
        let prefix2 = &hash_str[2..4];
        self.base_path
            .join(prefix1)
            .join(prefix2)
            .join(hash_str)
    }

    pub async fn ensure_directories(&self) -> Result<(), std::io::Error> {
        fs::create_dir_all(&self.base_path).await
    }
}

#[async_trait]
impl BlobStorage for FileSystemStorage {
    async fn get(&self, hash: &BlobHash) -> Result<Vec<u8>, StorageError> {
        let path = self.get_blob_path(hash);
        
        match fs::read(&path).await {
            Ok(data) => {
                let actual_hash = BlobHash::from_bytes(&data);
                if actual_hash.as_str() != hash.as_str() {
                    return Err(StorageError::InvalidHash(
                        format!("Hash mismatch: expected {}, got {}", hash, actual_hash)
                    ));
                }
                Ok(data)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Err(StorageError::NotFound(hash.to_string()))
            }
            Err(e) => Err(StorageError::Io(e)),
        }
    }

    async fn has(&self, hash: &BlobHash) -> Result<bool, StorageError> {
        let path = self.get_blob_path(hash);
        Ok(path.exists())
    }

    async fn metadata(&self, hash: &BlobHash) -> Result<BlobMetadata, StorageError> {
        let path = self.get_blob_path(hash);
        
        let metadata = fs::metadata(&path).await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                StorageError::NotFound(hash.to_string())
            } else {
                StorageError::Io(e)
            }
        })?;

        let size = metadata.len();
        
        let mut file = fs::File::open(&path).await?;
        let buffer_size = 8192.min(size as usize);
        let mut buffer = vec![0u8; buffer_size];
        file.read_exact(&mut buffer[..]).await?;
        
        let mime_type = BlobMetadata::detect_mime_type(
            path.file_name().and_then(|n| n.to_str()),
            Some(&buffer)
        );

        Ok(BlobMetadata::new(hash.clone(), size, mime_type))
    }

    async fn put(&self, data: Vec<u8>, mime_type: Option<String>) -> Result<BlobMetadata, StorageError> {
        let hash = BlobHash::from_bytes(&data);
        let path = self.get_blob_path(&hash);
        
        fs::create_dir_all(path.parent().unwrap()).await?;
        fs::write(&path, &data).await?;
        
        let detected_mime = mime_type.unwrap_or_else(|| {
            BlobMetadata::detect_mime_type(None, Some(&data))
        });
        
        Ok(BlobMetadata::new(hash, data.len() as u64, detected_mime))
    }

    async fn delete(&self, hash: &BlobHash) -> Result<(), StorageError> {
        let path = self.get_blob_path(hash);
        
        fs::remove_file(&path).await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                StorageError::NotFound(hash.to_string())
            } else {
                StorageError::Io(e)
            }
        })?;
        
        // Remove from metadata tracking
        let mut db = self.metadata_db.write().await;
        db.remove(hash.as_str());
        
        Ok(())
    }

    async fn put_with_owner(&self, data: Vec<u8>, mime_type: Option<String>, owner_pubkey: &str, server_url: &str) -> Result<BlobDescriptor, StorageError> {
        let metadata = self.put(data, mime_type).await?;
        
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        let descriptor = BlobDescriptor::new(
            server_url,
            &metadata.hash,
            metadata.size,
            metadata.mime_type,
            now,
            None,
        );
        
        // Store metadata with owner
        let mut db = self.metadata_db.write().await;
        db.insert(
            metadata.hash.to_string(),
            (owner_pubkey.to_string(), descriptor.clone()),
        );
        
        Ok(descriptor)
    }

    async fn list_by_pubkey(&self, pubkey: &str) -> Result<Vec<BlobDescriptor>, StorageError> {
        let db = self.metadata_db.read().await;
        
        let descriptors: Vec<BlobDescriptor> = db
            .values()
            .filter(|(owner, _)| owner == pubkey)
            .map(|(_, desc)| desc.clone())
            .collect();
        
        Ok(descriptors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    async fn create_test_storage() -> (FileSystemStorage, TempDir) {
        let temp_dir = TempDir::new().unwrap();
        let storage = FileSystemStorage::new(temp_dir.path().to_path_buf());
        storage.ensure_directories().await.unwrap();
        (storage, temp_dir)
    }

    async fn store_test_blob(storage: &FileSystemStorage, data: &[u8]) -> BlobHash {
        let hash = BlobHash::from_bytes(data);
        let path = storage.get_blob_path(&hash);
        
        fs::create_dir_all(path.parent().unwrap()).await.unwrap();
        fs::write(&path, data).await.unwrap();
        
        hash
    }

    #[tokio::test]
    async fn test_get_existing_blob() {
        let (storage, _temp) = create_test_storage().await;
        let data = b"hello world";
        let hash = store_test_blob(&storage, data).await;

        let result = storage.get(&hash).await;
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), data);
    }

    #[tokio::test]
    async fn test_get_nonexistent_blob() {
        let (storage, _temp) = create_test_storage().await;
        let hash = BlobHash::new("b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553".to_string()).unwrap();

        let result = storage.get(&hash).await;
        assert!(matches!(result, Err(StorageError::NotFound(_))));
    }

    #[tokio::test]
    async fn test_has_blob() {
        let (storage, _temp) = create_test_storage().await;
        let data = b"hello world";
        let hash = store_test_blob(&storage, data).await;

        let result = storage.has(&hash).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
    }

    #[tokio::test]
    async fn test_metadata() {
        let (storage, _temp) = create_test_storage().await;
        let data = b"hello world";
        let hash = store_test_blob(&storage, data).await;

        let result = storage.metadata(&hash).await;
        assert!(result.is_ok());
        
        let metadata = result.unwrap();
        assert_eq!(metadata.size, data.len() as u64);
        assert_eq!(metadata.hash.as_str(), hash.as_str());
    }

    #[tokio::test]
    async fn test_get_blob_path_structure() {
        let temp_dir = TempDir::new().unwrap();
        let storage = FileSystemStorage::new(temp_dir.path().to_path_buf());
        
        let hash = BlobHash::new("b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553".to_string()).unwrap();
        let path = storage.get_blob_path(&hash);
        
        let path_str = path.to_string_lossy();
        assert!(path_str.contains("/b1/67/b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553"));
    }
}
