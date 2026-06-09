use heliusai_lib::hf::api::{HfClient, SearchOpts};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let query = std::env::args().nth(1);
    let client = HfClient::new();
    let resp = client
        .search(SearchOpts {
            query,
            library: Some("gguf".to_string()),
            sort: Some("downloads".to_string()),
            direction: Some(-1),
            limit: Some(10),
            full: Some(true),
            ..Default::default()
        })
        .await?;
    println!("Found {} models:", resp.models.len());
    for m in &resp.models {
        println!("  {}  ↓{}  {}", m.id, m.downloads, m.last_modified);
    }
    Ok(())
}
