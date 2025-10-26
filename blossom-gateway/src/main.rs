use axum::{
    routing::{delete, get, put},
    Router,
};
use blossom_gateway::{
    handlers::{home_handler, proxy_delete, proxy_get, proxy_list, proxy_upload},
    middleware::cors_layer,
    Config, TorClient,
};
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::fmt::init();

    // Load configuration
    let config = Config::from_env();
    
    println!("🌸 Blossom Gateway starting...");
    println!("📡 Default server: {}", config.default_server_url);
    println!("🧅 Initializing Tor client (this may take a minute)...");
    
    // Initialize Tor client
    if let Err(e) = TorClient::init().await {
        eprintln!("❌ Failed to initialize Tor client: {}", e);
        eprintln!("   Make sure you have internet connectivity");
        std::process::exit(1);
    }
    
    println!("✓ Tor client initialized");
    
    // Build router
    let app = Router::new()
        .route("/", get(home_handler))
        .route("/upload", put(proxy_upload))
        .route("/:hash", get(proxy_get))
        .route("/:hash", delete(proxy_delete))
        .route("/list/:pubkey", get(proxy_list))
        .layer(cors_layer())
        .layer(TraceLayer::new_for_http());

    // Start server
    let addr = config.server_address();
    println!("🚀 Gateway listening on http://{}", addr);
    println!("💡 Open http://{} in your browser", addr);
    
    let listener = TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| {
            eprintln!("❌ Failed to bind to {}: {}", addr, e);
            std::process::exit(1);
        });
    
    axum::serve(listener, app)
        .await
        .unwrap_or_else(|e| {
            eprintln!("❌ Server error: {}", e);
            std::process::exit(1);
        });
}
