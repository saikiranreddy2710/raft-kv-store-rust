//! Key-Value Store Module
//!
//! This module provides the high-level key-value store API that integrates
//! the B+ tree storage engine with the Raft consensus protocol.
//!
//! ## Architecture
//!
//! ```text
//! Client Request
//!       │
//!       ▼
//! ┌─────────────┐
//! │   KvStore   │ ◄── High-level API
//! └─────────────┘
//!       │
//!       ▼
//! ┌─────────────┐
//! │  RaftNode   │ ◄── Consensus layer
//! └─────────────┘
//!       │
//!       ▼
//! ┌─────────────┐
//! │  BPlusTree  │ ◄── Storage layer
//! └─────────────┘
//! ```

pub mod store;
pub mod error;

pub use store::KvStore;
pub use error::{KvError, KvResult};
