//! Fernback's agent: runs backups through an engine and keeps a searchable timeline.

pub mod api;
pub mod app;
pub mod catalog;
pub mod changes;
pub mod cleanup;
pub mod engine;
#[cfg(target_os = "macos")]
pub mod launchd;
pub mod plan;
pub mod service;
pub mod setup;
