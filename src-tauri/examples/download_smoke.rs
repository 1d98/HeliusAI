use heliusai_lib::hf::downloader::{DownloadRequest, Downloader, MAX_CONCURRENT_DOWNLOADS};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let dest = tmp.path().join("example-model.gguf");
    let request = DownloadRequest {
        id: "example-id".into(),
        hf_repo: "Qwen/Qwen2.5-0.5B-Instruct-GGUF".into(),
        hf_file: "qwen2.5-0.5b-instruct-q4_k_m.gguf".into(),
        dest_path: dest,
        hf_token: std::env::var("HF_TOKEN").ok(),
    };

    let downloader = Downloader::new();
    eprintln!(
        "Downloader ready (max {} concurrent). Progress events require a Tauri AppHandle — use the UI instead.",
        MAX_CONCURRENT_DOWNLOADS
    );
    eprintln!("Request: {:?}", request);
    eprintln!(
        "(This example is a stub — wire it into the Tauri runtime for real progress events.)"
    );
    let _ = downloader;
    Ok(())
}
