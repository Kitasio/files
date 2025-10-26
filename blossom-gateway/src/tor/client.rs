use reqwest::{Client, Method, Response};
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::OnceCell;

#[derive(Error, Debug)]
pub enum TorClientError {
    #[error("Failed to initialize Tor client: {0}")]
    InitError(String),
    
    #[error("HTTP request failed: {0}")]
    RequestError(String),
}

/// Tor client wrapper using reqwest with SOCKS5 proxy
pub struct TorClient {
    client: Client,
}

static TOR_CLIENT: OnceCell<Arc<TorClient>> = OnceCell::const_new();

impl TorClient {
    /// Initialize the Tor client (should be called once at startup)
    pub async fn init() -> Result<(), TorClientError> {
        TOR_CLIENT
            .get_or_try_init(|| async {
                let tor_client = Self::new()?;
                Ok::<Arc<TorClient>, TorClientError>(Arc::new(tor_client))
            })
            .await?;
        Ok(())
    }

    /// Get the global Tor client instance
    pub fn global() -> Result<Arc<TorClient>, TorClientError> {
        TOR_CLIENT
            .get()
            .cloned()
            .ok_or_else(|| TorClientError::InitError("Tor client not initialized".to_string()))
    }

    /// Create a new Tor client
    fn new() -> Result<Self, TorClientError> {
        // Create HTTP client configured to use Tor's SOCKS5 proxy
        let client = Client::builder()
            .proxy(reqwest::Proxy::all("socks5h://127.0.0.1:9050")
                .map_err(|e| TorClientError::InitError(format!("Failed to configure SOCKS5 proxy: {}", e)))?)
            .build()
            .map_err(|e| TorClientError::InitError(format!("Failed to build HTTP client: {}", e)))?;

        Ok(Self { client })
    }

    /// Send an HTTP request through Tor
    pub async fn request(
        &self,
        method: Method,
        url: &str,
        headers: Vec<(String, String)>,
        body: Option<bytes::Bytes>,
    ) -> Result<Response, TorClientError> {
        let mut request = self.client.request(method, url);
        
        // Add headers
        for (key, value) in headers {
            request = request.header(key, value);
        }
        
        // Add body if present
        if let Some(body_bytes) = body {
            request = request.body(body_bytes);
        }
        
        // Send request
        request
            .send()
            .await
            .map_err(|e| TorClientError::RequestError(format!("{}", e)))
    }
}
