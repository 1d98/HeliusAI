//! Built-in tool system.
//!
//! Tools extend the chat model with side-effects: reading files,
//! running shell commands, fetching URLs. Each tool declares an
//! OpenAI-compatible JSON schema for its arguments; the chat
//! provider's tool-calling layer (see `providers::trait_def::ChatRequest`)
//! passes that schema to the model and the model returns a
//! `tool_calls` array in its response. We dispatch those calls
//! through the `ToolRegistry`, gated by `permissions::check()`.

pub mod builtin;
pub mod permissions;
pub mod registry;
pub mod tool;

pub use permissions::{PermissionDecision, ToolPermissions};
pub use registry::ToolRegistry;
pub use tool::{to_openai_spec, to_openai_specs, Tool, ToolDescriptor, ToolResult};
