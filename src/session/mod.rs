//! Per-task session state and lifecycle.
//!
//! Each task must receive fresh agent and temporary state; never reuse task
//! history or credentials across evaluator sessions.
