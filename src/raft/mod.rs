//! Raft Consensus Module
//!
//! This module implements the Raft consensus algorithm for distributed
//! consensus in the key-value store cluster.
//!
//! ## Components
//!
//! - **State Machine**: Manages node states (Follower, Candidate, Leader)
//! - **Log**: Replicated log of commands
//! - **RPC**: Communication between nodes
//!
//! ## Verus Verification
//!
//! Key safety properties verified:
//! - Election Safety: At most one leader per term
//! - Leader Append-Only: Leaders never overwrite or delete entries
//! - Log Matching: If two logs contain an entry with same index and term,
//!   logs are identical up to that index
//! - State Machine Safety: If a server has applied a log entry at index,
//!   no other server will apply a different entry at that index

pub mod state;
pub mod log;
pub mod rpc;
pub mod node;

pub use state::{RaftState, NodeState};
pub use log::{LogEntry, RaftLog};
pub use node::{RaftNode, RaftConfig};
