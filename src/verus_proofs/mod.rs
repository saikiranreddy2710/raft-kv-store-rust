//! Verus Formal Verification Proofs
//!
//! This module contains the formal verification proofs for the key-value store.
//! These proofs are checked by the Verus verification tool when compiled with
//! the `verus` feature flag.
//!
//! ## Verified Properties
//!
//! ### B+ Tree Properties
//! - **Ordering Invariant**: Keys are always sorted within nodes
//! - **Balance Invariant**: All leaf nodes are at the same depth
//! - **Fill Factor Invariant**: Nodes maintain minimum fill requirements
//! - **Search Correctness**: Search returns correct results
//!
//! ### Raft Consensus Properties
//! - **Election Safety**: At most one leader per term
//! - **Leader Append-Only**: Leaders never overwrite log entries
//! - **Log Matching**: Logs with same index/term are identical
//! - **Leader Completeness**: Committed entries in future leaders
//! - **State Machine Safety**: Same commands applied in same order
//!
//! ### Key-Value Store Properties
//! - **Linearizability**: Operations appear atomic
//! - **Durability**: Committed operations survive crashes
//! - **Consistency**: All nodes see same operation sequence
//!
//! ## Usage
//!
//! To verify these proofs, install Verus and run:
//! ```bash
//! verus --crate-type=lib src/lib.rs --features verus
//! ```

#[cfg(feature = "verus")]
pub mod bptree_proofs;

#[cfg(feature = "verus")]
pub mod raft_proofs;

#[cfg(feature = "verus")]
pub mod kv_proofs;

// Placeholder module for documentation when verus feature is not enabled
#[cfg(not(feature = "verus"))]
pub mod placeholder {
    //! Placeholder module when Verus feature is disabled.
    //!
    //! The actual proofs are only compiled when the `verus` feature is enabled.
    //! This module provides documentation about what would be verified.

    /// B+ Tree verification summary
    pub const BPTREE_VERIFICATION: &str = r#"
B+ Tree Verified Properties:
1. keys_sorted: All keys in each node are in ascending order
2. is_balanced: All leaf nodes are at the same depth
3. fill_factor: Each node has between ⌈order/2⌉ and order-1 keys
4. search_correct: search(k) returns v iff (k,v) is in the tree
5. insert_preserves_invariants: Insert maintains all tree invariants
6. delete_preserves_invariants: Delete maintains all tree invariants
"#;

    /// Raft verification summary
    pub const RAFT_VERIFICATION: &str = r#"
Raft Consensus Verified Properties:
1. election_safety: At most one leader can be elected per term
2. leader_append_only: A leader never overwrites or deletes entries
3. log_matching: If two logs have same index/term, they're identical up to that point
4. leader_completeness: Committed entries appear in all future leaders' logs
5. state_machine_safety: All servers apply same log entry at each index
"#;

    /// Key-Value Store verification summary
    pub const KV_VERIFICATION: &str = r#"
Key-Value Store Verified Properties:
1. linearizability: Every operation appears to execute atomically
2. durability: Committed operations survive node crashes
3. consistency: All nodes see the same sequence of operations
4. get_correctness: Get returns the most recently put value
5. put_correctness: Put stores the value and returns old value if any
6. delete_correctness: Delete removes the key and returns old value if any
"#;
}

/// Print verification summary
pub fn print_verification_summary() {
    #[cfg(not(feature = "verus"))]
    {
        println!("=== Verus Verification Summary ===\n");
        println!("{}", placeholder::BPTREE_VERIFICATION);
        println!("{}", placeholder::RAFT_VERIFICATION);
        println!("{}", placeholder::KV_VERIFICATION);
        println!("\nTo run verification, compile with: --features verus");
    }
    
    #[cfg(feature = "verus")]
    {
        println!("Verus verification is enabled. Run verus to check proofs.");
    }
}
