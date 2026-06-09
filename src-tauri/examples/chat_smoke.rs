use futures_util::StreamExt;
use heliusai_lib::providers::llamacpp::LlamacppProvider;
use heliusai_lib::providers::trait_def::{ChatMessage, ChatRequest, ChatRole, Provider};
use heliusai_lib::sidecar::manager::SidecarManager;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter("info")
        .with_target(false)
        .compact()
        .init();

    println!("== HeliusAI chat smoke ==");

    let cwd = std::env::current_dir()?;
    let binary = match SidecarManager::locate_binary(&cwd) {
        Ok(p) => p,
        Err(e) => {
            println!("[skip] {e}");
            println!("       run `scripts/fetch-sidecar.sh` first");
            return Ok(());
        }
    };

    let manager = Arc::new(SidecarManager::new(binary));
    let info = match manager.current_info().await {
        Some(i) => i,
        None => {
            println!("[skip] sidecar is not running, start it via `invoke('start_sidecar')` first");
            return Ok(());
        }
    };
    let _ = info;

    let provider = LlamacppProvider::new(manager);
    let models = match provider.list_models().await {
        Ok(m) => m,
        Err(e) => {
            println!("[err] list_models: {e}");
            return Ok(());
        }
    };
    if models.is_empty() {
        println!("[skip] no models available on sidecar");
        return Ok(());
    }
    let model_id = models[0].id.clone();
    println!("[ok] using model: {model_id}");

    let req = ChatRequest {
        model: model_id,
        messages: vec![ChatMessage {
            role: ChatRole::User,
            content: "Say Hello!".to_string(),
            name: None,
            tool_call_id: None,
            tool_calls: None,
        }],
        temperature: None,
        max_tokens: None,
        context_length: None,
        stream: Some(true),
        tools: None,
        tool_choice: None,
    };

    let mut stream = provider.stream_chat(req).await?;
    println!("-- assistant --");
    while let Some(ev) = stream.next().await {
        match ev {
            Ok(heliusai_lib::providers::trait_def::ChatEvent::Delta { content }) => {
                print!("{content}");
                use std::io::Write;
                std::io::stdout().flush().ok();
            }
            Ok(heliusai_lib::providers::trait_def::ChatEvent::Done { finish_reason, .. }) => {
                println!("\n[done] reason={finish_reason}");
                break;
            }
            Ok(heliusai_lib::providers::trait_def::ChatEvent::Error { message }) => {
                println!("\n[err] {message}");
                break;
            }
            Ok(_) => {}
            Err(e) => {
                println!("\n[err] {e}");
                break;
            }
        }
    }

    println!("== smoke complete ==");
    Ok(())
}
