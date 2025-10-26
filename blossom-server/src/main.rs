use blossom_server::run_server;

#[tokio::main]
async fn main() {
    match run_server().await {
        Ok(()) => println!("Server stopped gracefully"),
        Err(e) => eprintln!("Server error: {}", e),
    }
}
