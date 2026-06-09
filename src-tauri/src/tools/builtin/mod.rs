pub mod copy_file;
pub mod create_directory;
pub mod datetime;
pub mod delete_file;
pub mod file_info;
pub mod find_files;
pub mod http_fetch;
pub mod list_directory;
pub mod move_file;
pub mod read_file;
pub mod search_files;
pub mod shell;
pub mod web_search;
pub mod write_file;

pub use copy_file::CopyFileTool;
pub use create_directory::CreateDirectoryTool;
pub use datetime::DatetimeTool;
pub use delete_file::DeleteFileTool;
pub use file_info::FileInfoTool;
pub use find_files::FindFilesTool;
pub use http_fetch::HttpFetchTool;
pub use list_directory::ListDirectoryTool;
pub use move_file::MoveFileTool;
pub use read_file::ReadFileTool;
pub use search_files::SearchFilesTool;
pub use shell::ShellTool;
pub use web_search::WebSearchTool;
pub use write_file::WriteFileTool;

/// Register all built-in tools into the given registry.
pub fn register_builtins(registry: &crate::tools::ToolRegistry) {
    registry.register(std::sync::Arc::new(ReadFileTool::new()));
    registry.register(std::sync::Arc::new(WriteFileTool::new()));
    registry.register(std::sync::Arc::new(ListDirectoryTool::new()));
    registry.register(std::sync::Arc::new(CreateDirectoryTool::new()));
    registry.register(std::sync::Arc::new(DeleteFileTool::new()));
    registry.register(std::sync::Arc::new(MoveFileTool::new()));
    registry.register(std::sync::Arc::new(CopyFileTool::new()));
    registry.register(std::sync::Arc::new(SearchFilesTool::new()));
    registry.register(std::sync::Arc::new(FindFilesTool::new()));
    registry.register(std::sync::Arc::new(FileInfoTool::new()));
    registry.register(std::sync::Arc::new(ShellTool::new()));
    registry.register(std::sync::Arc::new(HttpFetchTool::new()));
    registry.register(std::sync::Arc::new(WebSearchTool::new()));
    registry.register(std::sync::Arc::new(DatetimeTool::new()));
}
