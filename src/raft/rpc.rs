//! Raft RPC Message Definitions
//!
//! This module defines the RPC messages used for communication between
//! Raft nodes. The two main RPCs are:
//! - RequestVote: Used by candidates to gather votes
//! - AppendEntries: Used by leader to replicate log entries and as heartbeat

use serde::{Serialize, Deserialize};
use super::log::LogEntry;

/// RequestVote RPC arguments
/// 
/// Invoked by candidates to gather votes.
/// 
/// # Verus Specification
/// ```verus
/// // spec fn request_vote_valid(req: &RequestVoteRequest) -> bool {
/// //     req.term > 0 && req.candidate_id > 0
/// // }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestVoteRequest {
    /// Candidate's term
    pub term: u64,
    /// Candidate requesting vote
    pub candidate_id: u64,
    /// Index of candidate's last log entry
    pub last_log_index: u64,
    /// Term of candidate's last log entry
    pub last_log_term: u64,
}

/// RequestVote RPC response
/// 
/// # Verus Specification
/// ```verus
/// // spec fn request_vote_response_valid(
/// //     req: &RequestVoteRequest,
/// //     resp: &RequestVoteResponse,
/// //     voter_state: &RaftState,
/// // ) -> bool {
/// //     resp.vote_granted ==> (
/// //         req.term >= voter_state.current_term &&
/// //         voter_state.voted_for == Some(req.candidate_id) &&
/// //         voter_state.log.is_up_to_date(req.last_log_term, req.last_log_index)
/// //     )
/// // }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestVoteResponse {
    /// Current term, for candidate to update itself
    pub term: u64,
    /// True means candidate received vote
    pub vote_granted: bool,
}

/// AppendEntries RPC arguments
/// 
/// Invoked by leader to replicate log entries; also used as heartbeat.
/// 
/// # Verus Specification
/// ```verus
/// // spec fn append_entries_valid(req: &AppendEntriesRequest) -> bool {
/// //     req.term > 0 &&
/// //     req.leader_id > 0 &&
/// //     req.prev_log_index >= 0 &&
/// //     req.leader_commit >= 0 &&
/// //     forall|i: int| 0 <= i < req.entries.len() ==>
/// //         req.entries[i].index == req.prev_log_index + i + 1
/// // }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppendEntriesRequest {
    /// Leader's term
    pub term: u64,
    /// So follower can redirect clients
    pub leader_id: u64,
    /// Index of log entry immediately preceding new ones
    pub prev_log_index: u64,
    /// Term of prev_log_index entry
    pub prev_log_term: u64,
    /// Log entries to store (empty for heartbeat)
    pub entries: Vec<LogEntry>,
    /// Leader's commit index
    pub leader_commit: u64,
}

/// AppendEntries RPC response
/// 
/// # Verus Specification
/// ```verus
/// // spec fn append_entries_response_valid(
/// //     req: &AppendEntriesRequest,
/// //     resp: &AppendEntriesResponse,
/// //     follower_log: &RaftLog,
/// // ) -> bool {
/// //     resp.success ==> (
/// //         req.term >= follower_log.last_term() &&
/// //         follower_log.term_at(req.prev_log_index) == Some(req.prev_log_term)
/// //     )
/// // }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppendEntriesResponse {
    /// Current term, for leader to update itself
    pub term: u64,
    /// True if follower contained entry matching prev_log_index and prev_log_term
    pub success: bool,
    /// The index of the last entry in follower's log (for fast backup)
    pub match_index: u64,
    /// Hint for the next index to try (for fast backup on conflict)
    pub conflict_index: Option<u64>,
    /// Term of the conflicting entry (for fast backup)
    pub conflict_term: Option<u64>,
}

/// InstallSnapshot RPC arguments
/// 
/// Invoked by leader to send chunks of a snapshot to a follower.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallSnapshotRequest {
    /// Leader's term
    pub term: u64,
    /// So follower can redirect clients
    pub leader_id: u64,
    /// The snapshot replaces all entries up through and including this index
    pub last_included_index: u64,
    /// Term of last_included_index
    pub last_included_term: u64,
    /// Byte offset where chunk is positioned in the snapshot file
    pub offset: u64,
    /// Raw bytes of the snapshot chunk
    pub data: Vec<u8>,
    /// True if this is the last chunk
    pub done: bool,
}

/// InstallSnapshot RPC response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallSnapshotResponse {
    /// Current term, for leader to update itself
    pub term: u64,
}

/// All possible RPC messages
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RaftMessage {
    RequestVote(RequestVoteRequest),
    RequestVoteResponse(RequestVoteResponse),
    AppendEntries(AppendEntriesRequest),
    AppendEntriesResponse(AppendEntriesResponse),
    InstallSnapshot(InstallSnapshotRequest),
    InstallSnapshotResponse(InstallSnapshotResponse),
}

impl RequestVoteRequest {
    /// Create a new RequestVote request
    pub fn new(
        term: u64,
        candidate_id: u64,
        last_log_index: u64,
        last_log_term: u64,
    ) -> Self {
        Self {
            term,
            candidate_id,
            last_log_index,
            last_log_term,
        }
    }
}

impl RequestVoteResponse {
    /// Create a response granting the vote
    pub fn grant(term: u64) -> Self {
        Self {
            term,
            vote_granted: true,
        }
    }

    /// Create a response denying the vote
    pub fn deny(term: u64) -> Self {
        Self {
            term,
            vote_granted: false,
        }
    }
}

impl AppendEntriesRequest {
    /// Create a new AppendEntries request (heartbeat if entries is empty)
    pub fn new(
        term: u64,
        leader_id: u64,
        prev_log_index: u64,
        prev_log_term: u64,
        entries: Vec<LogEntry>,
        leader_commit: u64,
    ) -> Self {
        Self {
            term,
            leader_id,
            prev_log_index,
            prev_log_term,
            entries,
            leader_commit,
        }
    }

    /// Create a heartbeat (AppendEntries with no entries)
    pub fn heartbeat(
        term: u64,
        leader_id: u64,
        prev_log_index: u64,
        prev_log_term: u64,
        leader_commit: u64,
    ) -> Self {
        Self::new(term, leader_id, prev_log_index, prev_log_term, Vec::new(), leader_commit)
    }

    /// Check if this is a heartbeat (no entries)
    pub fn is_heartbeat(&self) -> bool {
        self.entries.is_empty()
    }
}

impl AppendEntriesResponse {
    /// Create a successful response
    pub fn success(term: u64, match_index: u64) -> Self {
        Self {
            term,
            success: true,
            match_index,
            conflict_index: None,
            conflict_term: None,
        }
    }

    /// Create a failure response with conflict information
    pub fn failure(
        term: u64,
        match_index: u64,
        conflict_index: Option<u64>,
        conflict_term: Option<u64>,
    ) -> Self {
        Self {
            term,
            success: false,
            match_index,
            conflict_index,
            conflict_term,
        }
    }
}

// ============================================================================
// Verus Verification Module
// ============================================================================

#[cfg(feature = "verus")]
pub mod verus_spec {
    //! Verus specifications for Raft RPC
    
    /*
    use vstd::prelude::*;
    
    verus! {
    
    // Specification: Vote is granted only if candidate's log is up-to-date
    pub proof fn vote_granted_implies_up_to_date(
        req: RequestVoteRequest,
        resp: RequestVoteResponse,
        voter_log: RaftLog,
    )
        requires
            resp.vote_granted,
        ensures
            voter_log.is_up_to_date(req.last_log_term, req.last_log_index),
    {
        // Proof: By the RequestVote handler implementation
    }
    
    // Specification: AppendEntries success implies log consistency
    pub proof fn append_success_implies_consistency(
        req: AppendEntriesRequest,
        resp: AppendEntriesResponse,
        follower_log: RaftLog,
    )
        requires
            resp.success,
        ensures
            follower_log.term_at(req.prev_log_index) == Some(req.prev_log_term),
            forall|i: int| 0 <= i < req.entries.len() ==>
                follower_log.get(req.prev_log_index + i + 1) == Some(req.entries[i]),
    {
        // Proof: By the AppendEntries handler implementation
    }
    
    } // verus!
    */
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::log::Command;

    #[test]
    fn test_request_vote() {
        let req = RequestVoteRequest::new(1, 1, 0, 0);
        assert_eq!(req.term, 1);
        assert_eq!(req.candidate_id, 1);

        let grant = RequestVoteResponse::grant(1);
        assert!(grant.vote_granted);

        let deny = RequestVoteResponse::deny(1);
        assert!(!deny.vote_granted);
    }

    #[test]
    fn test_append_entries() {
        let entries = vec![
            LogEntry::new(1, 1, Command::Noop),
            LogEntry::new(2, 1, Command::Noop),
        ];

        let req = AppendEntriesRequest::new(1, 1, 0, 0, entries, 0);
        assert!(!req.is_heartbeat());
        assert_eq!(req.entries.len(), 2);

        let heartbeat = AppendEntriesRequest::heartbeat(1, 1, 0, 0, 0);
        assert!(heartbeat.is_heartbeat());
    }

    #[test]
    fn test_append_entries_response() {
        let success = AppendEntriesResponse::success(1, 5);
        assert!(success.success);
        assert_eq!(success.match_index, 5);

        let failure = AppendEntriesResponse::failure(1, 3, Some(2), Some(1));
        assert!(!failure.success);
        assert_eq!(failure.conflict_index, Some(2));
        assert_eq!(failure.conflict_term, Some(1));
    }

    #[test]
    fn test_message_serialization() {
        let req = RequestVoteRequest::new(1, 1, 5, 2);
        let msg = RaftMessage::RequestVote(req);
        
        let serialized = serde_json::to_string(&msg).unwrap();
        let deserialized: RaftMessage = serde_json::from_str(&serialized).unwrap();
        
        if let RaftMessage::RequestVote(r) = deserialized {
            assert_eq!(r.term, 1);
            assert_eq!(r.candidate_id, 1);
            assert_eq!(r.last_log_index, 5);
            assert_eq!(r.last_log_term, 2);
        } else {
            panic!("Wrong message type");
        }
    }
}
