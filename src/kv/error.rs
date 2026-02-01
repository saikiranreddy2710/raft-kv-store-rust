//! Error Types for Key-Value Store
//!
//! This module defines the error types used throughout the key-value store.

use std::io;
use thiserror::Error;

/// Errors that can occur in the key-value store
#[derive(Error, Debug)]
pub enum KvError {
    /// The key was not found
    #[error("Key not found")]
    KeyNotFound,

    /// The operation timed out
    #[error("Operation timed out")]
    Timeout,

    /// This node is not the leader
    #[error("Not the leader, leader is node {leader_id:?}")]
    NotLeader { leader_id: Option<u64> },

    /// The cluster has no leader
    #[error("No leader available")]
    NoLeader,

    /// Storage error
    #[error("Storage error: {0}")]
    Storage(#[from] io::Error),

    /// Serialization error
    #[error("Serialization error: {0}")]
    Serialization(String),

    /// Consensus error
    #[error("Consensus error: {0}")]
    Consensus(String),

    /// Internal error
    #[error("Internal error: {0}")]
    Internal(String),

    /// Invalid argument
    #[error("Invalid argument: {0}")]
    InvalidArgument(String),

    /// Channel error
    #[error("Channel error: {0}")]
    Channel(String),
}

/// Result type for key-value store operations
pub type KvResult<T> = Result<T, KvError>;

impl From<bincode::Error> for KvError {
    fn from(err: bincode::Error) -> Self {
        KvError::Serialization(err.to_string())
    }
}

impl From<serde_json::Error> for KvError {
    fn from(err: serde_json::Error) -> Self {
        KvError::Serialization(err.to_string())
    }
}

impl<T> From<tokio::sync::mpsc::error::SendError<T>> for KvError {
    fn from(err: tokio::sync::mpsc::error::SendError<T>) -> Self {
        KvError::Channel(err.to_string())
    }
}

impl From<tokio::sync::oneshot::error::RecvError> for KvError {
    fn from(err: tokio::sync::oneshot::error::RecvError) -> Self {
        KvError::Channel(err.to_string())
    }
}
