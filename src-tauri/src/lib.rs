use tauri::{Emitter, Manager};

pub mod commands;
pub mod error;
pub mod events;
pub mod hf;
pub mod mcp;
pub mod providers;
pub mod sidecar;
pub mod state;
pub mod storage;
pub mod tools;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .compact()
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            use tauri::Manager;

            let paths = storage::paths::AppPaths::new();
            paths.ensure_all()?;
            let handle = app.handle().clone();

            // Detect sidecar binary up front
            let sidecar_path = sidecar::manager::SidecarManager::locate_binary(&paths.data_dir)
                .unwrap_or_else(|_| std::path::PathBuf::from(""));
            let sidecar = std::sync::Arc::new(sidecar::manager::SidecarManager::new(sidecar_path));
            let hf_client = std::sync::Arc::new(hf::api::HfClient::new());

            // Управляем sidecar/hf_client сразу — они не зависят от DB
            handle.manage(sidecar.clone());
            handle.manage(hf_client.clone());

            // Блокируем setup пока DB инициализируется — это 50-500мс, приемлемо
            // (альтернатива: OnceCell/AppState с .get_or_init, но block_on проще)
            let db_path_for_log = paths.db_path.clone();
            let pool_result = tauri::async_runtime::block_on(storage::db::init(&paths.db_path));

            match pool_result {
                Ok(pool) => {
                    let downloader = std::sync::Arc::new(
                        hf::downloader::Downloader::new().with_db(pool.clone()),
                    );
                    handle.manage(downloader.clone());

                    // Built-in tool set is registered up front so that
                    // the chat command can populate `ChatRequest::tools`
                    // and dispatch incoming tool calls to the same
                    // registry. MCP tools will be added later by the
                    // MCP module via `registry.register()`.
                    let tool_registry = std::sync::Arc::new(crate::tools::ToolRegistry::new());
                    tools::builtin::register_builtins(&tool_registry);

                    // MCP server manager — owns the lifecycle of every
                    // `McpClient` and publishes their tools into the
                    // shared `tool_registry`. Created here so the app
                    // state holds an `Arc<McpManager>` from boot.
                    let mcp_manager = std::sync::Arc::new(
                        mcp::McpManager::new(pool.clone()),
                    );

                    let app_state = state::AppState::new_with_sidecar(
                        pool.clone(),
                        paths.clone(),
                        sidecar,
                        hf_client,
                        downloader,
                        tool_registry.clone(),
                        mcp_manager.clone(),
                    );
                    let registry = std::sync::Arc::new(
                        commands::providers::ProvidersRegistry::new(app_state.sidecar.clone()),
                    );
                    let chat_state = std::sync::Arc::new(commands::chat::ChatState::new());
                    let approval_state = std::sync::Arc::new(commands::chat::ApprovalState::new());
                    handle.manage(chat_state);
                    handle.manage(approval_state);
                    handle.manage(registry);
                    handle.manage(app_state.clone());

                    let _ = handle.emit(events::DB_READY, ());
                    tracing::info!("database initialized at {:?}", db_path_for_log);

                    // After AppState is registered, kick off MCP server
                    // connections in the background. We don't block the
                    // setup on it — a slow/failing MCP server must not
                    // delay app launch.
                    let mcp_for_init = app_state.mcp.clone();
                    let registry_for_init = app_state.tools.clone();
                    tauri::async_runtime::spawn(async move {
                        if let Err(e) = mcp_for_init.connect_all(&registry_for_init).await {
                            tracing::warn!("MCP connect_all failed: {e}");
                        }
                    });
                }
                Err(e) => {
                    tracing::error!("database init failed: {e}");
                    // Возвращаем Ok(()) всё равно — setup не должен падать,
                    // команды будут возвращать ошибки через AppError::Internal
                }
            }

            // Graceful shutdown: при закрытии любого окна — гасим sidecar,
            // чтобы `llama-server` подпроцесс не остался висеть в системе.
            // `kill_on_drop(true)` в `spawn_llama_server` уже подстраховывает,
            // но явный stop гарантирует быстрый kill и нормальный emit state.
            // Подписываемся на все уже существующие окна.
            let sidecar_for_cleanup = handle
                .state::<std::sync::Arc<sidecar::manager::SidecarManager>>()
                .inner()
                .clone();
            let mcp_for_cleanup = handle
                .state::<state::AppState>()
                .mcp
                .clone();
            for (_label, window) in app.webview_windows() {
                let sm = sidecar_for_cleanup.clone();
                let mcp = mcp_for_cleanup.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { .. } = event {
                        tracing::info!(
                            "window CloseRequested: stopping MCP servers and sidecar"
                        );
                        // MCP first — their stdio subprocesses are
                        // independent of the llama-server sidecar.
                        // Disconnecting them ensures the chat loop
                        // can't dispatch a tool call against a
                        // half-torn-down client. Detached runtime
                        // — same rationale as the global exit hook
                        // above. Clone the Arc because the
                        // `on_window_event` closure is `Fn` (it
                        // may fire on multiple events), so we
                        // can't move `mcp` into the inner closure.
                        let mcp_for_thread = mcp.clone();
                        std::thread::Builder::new()
                            .name("mcp-shutdown-window".into())
                            .spawn(move || {
                                let rt = tokio::runtime::Builder::new_current_thread()
                                    .enable_all()
                                    .build();
                                if let Ok(rt) = rt {
                                    rt.block_on(async move { mcp_for_thread.shutdown().await });
                                }
                            })
                            .ok();
                        // Sidecar: synchronous kill so we don't race
                        // the window teardown.
                        if let Err(e) = sm.stop_all_blocking() {
                            tracing::warn!("stop_all_blocking failed during shutdown: {e}");
                        }
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings::settings_get,
            commands::settings::settings_set,
            commands::system::get_app_info,
            commands::system::check_first_run,
            commands::system::set_first_run_done,
            commands::sidecar::start_sidecar,
            commands::sidecar::stop_sidecar,
            commands::sidecar::sidecar_status,
            commands::providers::list_providers,
            commands::providers::list_provider_models,
            commands::huggingface::hf_search,
            commands::huggingface::hf_model_files,
            commands::download::start_download,
            commands::download::pause_download,
            commands::download::resume_download,
            commands::download::cancel_download,
            commands::download::download_status,
            commands::models::list_local_models,
            commands::models::get_local_model,
            commands::models::delete_local_model,
            commands::models::register_model,
            commands::models::scan_models_dir,
            commands::sessions::list_sessions,
            commands::sessions::get_session,
            commands::sessions::create_session,
            commands::sessions::update_session,
            commands::sessions::pin_session,
            commands::sessions::archive_session,
            commands::sessions::delete_session,
            commands::sessions::list_messages,
            commands::sessions::append_message,
            commands::export::export_session,
            commands::chat::chat_stream,
            commands::chat::chat_stop,
            commands::chat::tool_approval_respond,
            commands::permissions::list_tool_permissions,
            commands::permissions::set_tool_permission,
            commands::permissions::delete_tool_permission,
            commands::permissions::reset_tool_permissions,
            commands::mcp::list_mcp_servers,
            commands::mcp::add_mcp_server,
            commands::mcp::remove_mcp_server,
            commands::mcp::reconnect_mcp_server,
            commands::mcp::toggle_mcp_server,
            commands::system_prompts::list_system_prompts,
            commands::system_prompts::add_system_prompt,
            commands::system_prompts::update_system_prompt,
            commands::system_prompts::delete_system_prompt,
        ])
        .build(tauri::generate_context!())
        .expect("error building app")
        .run(|app, event| {
            // Global shutdown hook — fires on Cmd+Q (macOS), window close
            // (Win/Linux), `app.exit()` and `restart()`. The window-level
            // `CloseRequested` handler in `setup` only fires on the
            // window-close path, so it can miss app-level exits on macOS.
            //
            // IMPORTANT: keep this handler synchronous where possible.
            // The previous implementation did
            //   tauri::async_runtime::spawn(async move { sm.stop_all().await; });
            // which races the process exit — the Tauri runtime
            // drops pending tasks as the loop unwinds, so the
            // SIGTERM/SIGKILL never lands and `llama-server` is
            // left running. `stop_all_blocking` issues the kill
            // via `std::process::Command` synchronously, so it
            // finishes before the process tears down.
            match event {
                tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit => {
                    // MCP cleanup is async, so we run it on a
                    // dedicated single-thread tokio runtime in a
                    // detached thread. We can't use the global
                    // `tauri::async_runtime` because it's already
                    // shutting down by the time `Exit` fires —
                    // `spawn` there would either fail or have its
                    // future dropped before the awaits complete.
                    // We deliberately don't block the main thread
                    // here: MCP shutdowns can be slow (each client
                    // has to flush its stdio buffer) and the user's
                    // window is already gone. Best-effort.
                    if let Some(state) = app.try_state::<crate::state::AppState>() {
                        let mcp = state.mcp.clone();
                        std::thread::Builder::new()
                            .name("mcp-shutdown".into())
                            .spawn(move || {
                                let rt = tokio::runtime::Builder::new_current_thread()
                                    .enable_all()
                                    .build();
                                match rt {
                                    Ok(rt) => {
                                        rt.block_on(async move { mcp.shutdown().await });
                                    }
                                    Err(e) => tracing::warn!(
                                        "failed to build tokio runtime for mcp shutdown: {e}"
                                    ),
                                }
                            })
                            .ok();
                    }
                    if let Some(sm) = app.try_state::<std::sync::Arc<sidecar::manager::SidecarManager>>() {
                        if let Err(e) = sm.stop_all_blocking() {
                            tracing::warn!("stop_all_blocking on app exit failed: {e}");
                        } else {
                            tracing::info!("sidecar stopped on app exit");
                        }
                    }
                }
                _ => {}
            }
        });
}
