use sqlx::{SqlitePool, sqlite::SqlitePoolOptions, Row};
use crate::models::blob::{BlobDescriptor, BlobHash};

pub struct MetadataDb {
    pool: SqlitePool,
}

impl MetadataDb {
    pub async fn new(db_path: &str) -> Result<Self, sqlx::Error> {
        // Ensure parent directory exists
        if let Some(parent) = std::path::Path::new(db_path).parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                sqlx::Error::Io(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("Failed to create database directory: {}", e)
                ))
            })?;
        }
        
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(&format!("sqlite://{}?mode=rwc", db_path))
            .await?;
        
        Ok(Self { pool })
    }
    
    pub async fn initialize(&self) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS blob_metadata (
                sha256 TEXT PRIMARY KEY,
                pubkey TEXT NOT NULL,
                size INTEGER NOT NULL,
                mime_type TEXT NOT NULL,
                uploaded_at INTEGER NOT NULL
            )
            "#
        )
        .execute(&self.pool)
        .await?;
        
        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS idx_pubkey_uploaded 
            ON blob_metadata(pubkey, uploaded_at DESC)
            "#
        )
        .execute(&self.pool)
        .await?;
        
        Ok(())
    }
    
    pub async fn insert_blob(
        &self,
        sha256: &str,
        pubkey: &str,
        size: u64,
        mime_type: &str,
        uploaded_at: i64,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT OR REPLACE INTO blob_metadata 
             (sha256, pubkey, size, mime_type, uploaded_at) 
             VALUES (?, ?, ?, ?, ?)"
        )
        .bind(sha256)
        .bind(pubkey)
        .bind(size as i64)
        .bind(mime_type)
        .bind(uploaded_at)
        .execute(&self.pool)
        .await?;
        
        Ok(())
    }
    
    pub async fn list_by_pubkey(
        &self,
        pubkey: &str,
        server_url: &str,
    ) -> Result<Vec<BlobDescriptor>, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT sha256, size, mime_type, uploaded_at 
             FROM blob_metadata 
             WHERE pubkey = ? 
             ORDER BY uploaded_at DESC"
        )
        .bind(pubkey)
        .fetch_all(&self.pool)
        .await?;
        
        let descriptors = rows.into_iter().map(|row| {
            let sha256: String = row.get("sha256");
            let size: i64 = row.get("size");
            let mime_type: String = row.get("mime_type");
            let uploaded_at: i64 = row.get("uploaded_at");
            
            let hash = BlobHash::new(sha256).unwrap();
            BlobDescriptor::new(
                server_url,
                &hash,
                size as u64,
                mime_type,
                uploaded_at,
                None,
            )
        }).collect();
        
        Ok(descriptors)
    }
    
    pub async fn delete(&self, sha256: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM blob_metadata WHERE sha256 = ?")
            .bind(sha256)
            .execute(&self.pool)
            .await?;
        
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_metadata_db_initialization() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        
        let db = MetadataDb::new(db_path.to_str().unwrap()).await.unwrap();
        db.initialize().await.unwrap();
        
        // Should be able to initialize multiple times without error
        db.initialize().await.unwrap();
    }

    #[tokio::test]
    async fn test_insert_and_list() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        
        let db = MetadataDb::new(db_path.to_str().unwrap()).await.unwrap();
        db.initialize().await.unwrap();
        
        // Insert blob
        db.insert_blob(
            "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553",
            "test_pubkey",
            1024,
            "text/plain",
            1234567890,
        ).await.unwrap();
        
        // List blobs
        let blobs = db.list_by_pubkey("test_pubkey", "http://localhost:3000").await.unwrap();
        assert_eq!(blobs.len(), 1);
        assert_eq!(blobs[0].sha256, "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553");
        assert_eq!(blobs[0].size, 1024);
    }

    #[tokio::test]
    async fn test_delete_blob() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        
        let db = MetadataDb::new(db_path.to_str().unwrap()).await.unwrap();
        db.initialize().await.unwrap();
        
        // Insert blob
        db.insert_blob(
            "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553",
            "test_pubkey",
            1024,
            "text/plain",
            1234567890,
        ).await.unwrap();
        
        // Delete blob
        db.delete("b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553").await.unwrap();
        
        // List should be empty
        let blobs = db.list_by_pubkey("test_pubkey", "http://localhost:3000").await.unwrap();
        assert_eq!(blobs.len(), 0);
    }

    #[tokio::test]
    async fn test_list_multiple_pubkeys() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        
        let db = MetadataDb::new(db_path.to_str().unwrap()).await.unwrap();
        db.initialize().await.unwrap();
        
        // Insert blobs for different pubkeys (using valid 64-char hashes)
        db.insert_blob("a".repeat(64).as_str(), "pubkey1", 100, "text/plain", 1000).await.unwrap();
        db.insert_blob("b".repeat(64).as_str(), "pubkey1", 200, "text/plain", 2000).await.unwrap();
        db.insert_blob("c".repeat(64).as_str(), "pubkey2", 300, "text/plain", 3000).await.unwrap();
        
        // List for pubkey1
        let blobs1 = db.list_by_pubkey("pubkey1", "http://localhost:3000").await.unwrap();
        assert_eq!(blobs1.len(), 2);
        
        // List for pubkey2
        let blobs2 = db.list_by_pubkey("pubkey2", "http://localhost:3000").await.unwrap();
        assert_eq!(blobs2.len(), 1);
        
        // List for unknown pubkey
        let blobs3 = db.list_by_pubkey("unknown", "http://localhost:3000").await.unwrap();
        assert_eq!(blobs3.len(), 0);
    }
}
