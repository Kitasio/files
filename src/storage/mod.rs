use crate::models::blob::{BlobHash, BlobMetadata, BlobDescriptor};
use std::path::PathBuf;
use tokio::fs;
use tokio::io::AsyncReadExt;
use async_trait::async_trait;
use std::sync::Arc;

mod metadata;
use metadata::MetadataDb;

#[async_trait]
pub trait BlobStorage: Send + Sync {
    async fn get(&self, hash: &BlobHash) -> Result<Vec<u8>, StorageError>;
    async fn has(&self, hash: &BlobHash) -> Result<bool, StorageError>;
    async fn metadata(&self, hash: &BlobHash) -> Result<BlobMetadata, StorageError>;
    async fn put(&self, data: Vec<u8>, mime_type: Option<String>) -> Result<BlobMetadata, StorageError>;
    async fn delete(&self, hash: &BlobHash) -> Result<(), StorageError>;
    async fn put_with_owner(&self, data: Vec<u8>, mime_type: Option<String>, owner_pubkey: &str, server_url: &str) -> Result<BlobDescriptor, StorageError>;
    async fn list_by_pubkey(&self, pubkey: &str, server_url: &str) -> Result<Vec<BlobDescriptor>, StorageError>;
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
    metadata_db: Arc<MetadataDb>,
}

impl FileSystemStorage {
    pub fn new(_base_path: PathBuf) -> Self {
        // For backward compatibility, create in-memory database
        // This will be deprecated - use new_with_db instead
        panic!("FileSystemStorage::new() is deprecated. Use new_with_db() instead.");
    }
    
    pub async fn new_with_db(base_path: PathBuf, db_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let metadata_db = MetadataDb::new(db_path).await?;
        metadata_db.initialize().await?;
        
        Ok(Self {
            base_path,
            metadata_db: Arc::new(metadata_db),
        })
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
        
        // Remove from metadata database
        self.metadata_db.delete(hash.as_str())
            .await
            .map_err(|e| StorageError::DeleteFailed(e.to_string()))?;
        
        Ok(())
    }

    async fn put_with_owner(&self, data: Vec<u8>, mime_type: Option<String>, owner_pubkey: &str, server_url: &str) -> Result<BlobDescriptor, StorageError> {
        let metadata = self.put(data, mime_type).await?;
        
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        // Store metadata in database
        self.metadata_db.insert_blob(
            metadata.hash.as_str(),
            owner_pubkey,
            metadata.size,
            &metadata.mime_type,
            now,
        ).await.map_err(|e| StorageError::UploadFailed(e.to_string()))?;
        
        let descriptor = BlobDescriptor::new(
            server_url,
            &metadata.hash,
            metadata.size,
            metadata.mime_type,
            now,
            None,
        );
        
        Ok(descriptor)
    }

    async fn list_by_pubkey(&self, pubkey: &str, server_url: &str) -> Result<Vec<BlobDescriptor>, StorageError> {
        self.metadata_db.list_by_pubkey(pubkey, server_url)
            .await
            .map_err(|e| StorageError::UploadFailed(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    async fn create_test_storage() -> (FileSystemStorage, TempDir) {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        let storage = FileSystemStorage::new_with_db(
            temp_dir.path().to_path_buf(),
            db_path.to_str().unwrap()
        ).await.unwrap();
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
        let db_path = temp_dir.path().join("test.db");
        let storage = FileSystemStorage::new_with_db(
            temp_dir.path().to_path_buf(),
            db_path.to_str().unwrap()
        ).await.unwrap();
        
        let hash = BlobHash::new("b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553".to_string()).unwrap();
        let path = storage.get_blob_path(&hash);
        
        let path_str = path.to_string_lossy();
        assert!(path_str.contains("/b1/67/b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553"));
    }

    #[tokio::test]
    async fn test_list_persists_across_restarts() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        
        // First instance - upload a file
        let storage1 = FileSystemStorage::new_with_db(
            temp_dir.path().to_path_buf(),
            db_path.to_str().unwrap()
        ).await.unwrap();
        
        storage1.ensure_directories().await.unwrap();
        
        let data1 = b"First test file";
        let descriptor1 = storage1.put_with_owner(
            data1.to_vec(),
            Some("text/plain".to_string()),
            "test_pubkey_1",
            "http://localhost:3000"
        ).await.unwrap();
        
        let data2 = b"Second test file";
        let descriptor2 = storage1.put_with_owner(
            data2.to_vec(),
            Some("text/plain".to_string()),
            "test_pubkey_2",
            "http://localhost:3000"
        ).await.unwrap();
        
        // Verify list works in first instance
        let blobs = storage1.list_by_pubkey("test_pubkey_1", "http://localhost:3000").await.unwrap();
        assert_eq!(blobs.len(), 1);
        assert_eq!(blobs[0].sha256, descriptor1.sha256);
        
        drop(storage1); // Simulate server restart
        
        // Second instance - should still have the data
        let storage2 = FileSystemStorage::new_with_db(
            temp_dir.path().to_path_buf(),
            db_path.to_str().unwrap()
        ).await.unwrap();
        
        // List should return the uploaded files
        let blobs1 = storage2.list_by_pubkey("test_pubkey_1", "http://localhost:3000").await.unwrap();
        assert_eq!(blobs1.len(), 1);
        assert_eq!(blobs1[0].sha256, descriptor1.sha256);
        
        let blobs2 = storage2.list_by_pubkey("test_pubkey_2", "http://localhost:3000").await.unwrap();
        assert_eq!(blobs2.len(), 1);
        assert_eq!(blobs2[0].sha256, descriptor2.sha256);
        
        // Unknown pubkey should return empty list
        let blobs3 = storage2.list_by_pubkey("unknown_pubkey", "http://localhost:3000").await.unwrap();
        assert_eq!(blobs3.len(), 0);
    }
}
