//! Storage module providing B+ tree implementation
//!
//! This module contains the B+ tree data structure used for
//! efficient key-value storage with support for range queries.

pub mod bptree;
pub mod page;
pub mod buffer;

pub use bptree::{BPlusTree, BPlusTreeConfig};
