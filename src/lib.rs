//! # RaftKV - A Verified Key-Value Store
//!
//! This crate provides a distributed key-value store implementation using:
//! - **Raft Consensus**: For distributed consensus and fault tolerance
//! - **B+ Tree Storage**: For efficient key-value storage and retrieval
//! - **Verus Verification**: For formal verification of correctness properties
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────┐
//! │                      Client API Layer                        │
//! │                  (get, put, delete, scan)                    │
//! └─────────────────────────────────────────────────────────────┘
//!                              │
//!                              ▼
//! ┌─────────────────────────────────────────────────────────────┐
//! │                    Raft Consensus Layer                      │
//! │         (Leader Election, Log Replication, Safety)           │
//! └─────────────────────────────────────────────────────────────┘
//!                              │
//!                              ▼
//! ┌─────────────────────────────────────────────────────────────┐
//! │                   B+ Tree Storage Layer                      │
//! │            (Ordered Storage, Range Queries)                  │
//! └─────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Example Usage
//!
//! ```rust,ignore
//! use raft_kv_store::{KvStore, Config};
//!
//! #[tokio::main]
//! async fn main() {
//!     let config = Config::default();
//!     let store = KvStore::new(config).await.unwrap();
//!     
//!     // Put a value
//!     store.put(b"key1", b"value1").await.unwrap();
//!     
//!     // Get a value
//!     let value = store.get(b"key1").await.unwrap();
//!     
//!     // Delete a value
//!     store.delete(b"key1").await.unwrap();
//! }
//! ```
//!
//! ## Verus Verification
//!
//! This crate includes formal verification proofs using Verus. The proofs verify:
//!
//! - **B+ Tree Properties**: Ordering, balance, fill factor, search correctness
//! - **Raft Properties**: Election safety, log matching, leader completeness
//! - **KV Store Properties**: Linearizability, durability, consistency
//!
//! To run verification:
//! ```bash
//! cargo build --features verus
//! verus --crate-type=lib src/lib.rs
//! ```

pub mod storage;
pub mod raft;
pub mod kv;
pub mod verus_proofs;

// Re-export main types
pub use kv::{KvStore, KvError, KvResult};
pub use storage::bptree::{BPlusTree, BPlusTreeConfig};
pub use raft::{RaftNode, RaftConfig, RaftState};

/// Configuration for the entire key-value store system
#[derive(Debug, Clone)]
pub struct Config {
    /// Raft consensus configuration
    pub raft: RaftConfig,
    /// B+ tree storage configuration
    pub storage: BPlusTreeConfig,
    /// Node ID for this instance
    pub node_id: u64,
    /// Data directory path
    pub data_dir: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            raft: RaftConfig::default(),
            storage: BPlusTreeConfig::default(),
            node_id: 1,
            data_dir: "./data".to_string(),
        }
    }
}

/// Version information
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const NAME: &str = env!("CARGO_PKG_NAME");

/// Print version information
pub fn print_version() {
    println!("{} v{}", NAME, VERSION);
}
