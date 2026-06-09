//! Model Context Protocol (MCP) client.
//!
//! MCP lets external "tool servers" (think: github, postgres, filesystem
//! mounts, browser-use, …) register their tools with HeliusAI via a
//! standardised JSON-RPC 2.0 protocol. We support two transports:
//!
//! - **stdio** — spawn the server as a subprocess, exchange messages
//!   over its stdin/stdout. Most community servers (`npx @mcp/...`,
//!   `uvx mcp-server-...`) use this.
//! - **sse/http** — connect to a remote server over HTTP+Server-Sent
//!   Events (added in M5.T2).
//!
//! All MCP tools are registered into the central `ToolRegistry` with
//! an id of the form `mcp.<server-name>.<tool-name>` and
//! `display_name = <server-name> / <tool-display-name>`. The chat
//! loop never sees the difference between a built-in tool and an
//! MCP tool — they go through the same permission check, approval
//! flow, and dispatch.

pub mod client;
pub mod manager;
pub mod sse;
pub mod stdio;
pub mod types;

pub use client::McpClient;
pub use manager::{McpManager, McpStatus};
pub use sse::SseTransport;
pub use types::{McpServer, McpServerConfig, McpToolInfo};
