use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub gateway_host: String,
    pub gateway_port: u16,
    pub default_server_url: String,
}

impl Config {
    pub fn from_env() -> Self {
        dotenvy::dotenv().ok();

        // Get server URL and remove trailing slash
        let server_url = env::var("DEFAULT_SERVER_URL")
            .expect("DEFAULT_SERVER_URL must be set in .env");
        let server_url = server_url.trim_end_matches('/').to_string();

        Self {
            gateway_host: env::var("GATEWAY_HOST").unwrap_or_else(|_| "0.0.0.0".to_string()),
            gateway_port: env::var("PORT")
                .or_else(|_| env::var("GATEWAY_PORT"))
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(3001),
            default_server_url: server_url,
        }
    }

    pub fn server_address(&self) -> String {
        format!("{}:{}", self.gateway_host, self.gateway_port)
    }
}
