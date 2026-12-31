//! Agent-facing tools backed by PLE evaluator requests.
//!
//! Tools must operate on the task container through the evaluator, not on the
//! harness container's local filesystem or shell.

pub mod command;
pub mod files;
pub mod mcp;
