use axum_test::TestServer;
use blossom_server::create_router;

#[tokio::test]
async fn test_full_server_integration() {
    let app = create_router().await;
    let server = TestServer::new(app).expect("Failed to create test server");
    
    let response = server.get("/").await;
    
    response.assert_status_ok();
    response.assert_text_contains("Blossom");
}

#[tokio::test]
async fn test_home_page_returns_valid_html() {
    let app = create_router().await;
    let server = TestServer::new(app).expect("Failed to create test server");
    
    let response = server.get("/").await;
    
    response.assert_status_ok();
    let body = response.text();
    
    assert!(body.contains("<!DOCTYPE html>"));
    assert!(body.contains("<html"));
    assert!(body.contains("</html>"));
}
