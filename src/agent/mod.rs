//! Agent orchestration and the internal interface around JCode.
//!
//! Keep JCode-specific APIs behind this module so PLE protocol code remains
//! independent of the selected agent implementation.

pub mod jcode;
pub mod prompt;
