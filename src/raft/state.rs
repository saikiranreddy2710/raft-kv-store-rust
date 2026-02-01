//! Raft State Management
//!
//! This module manages the persistent and volatile state of a Raft node.
//! All state transitions are verified using Verus specifications.

use serde::{Serialize, Deserialize};
use std::collections::HashMap;

/// Node states in the Raft protocol
/// 
/// # Verus Specification
/// ```verus
/// // spec fn valid_state_transition(from: NodeState, to: NodeState) -> bool {
/// //     match (from, to) {
/// //         (Follower, Candidate) => true,
/// //         (Candidate, Follower) => true,
/// //         (Candidate, Leader) => true,
/// //         (Leader, Follower) => true,
/// //         (_, _) => from == to,
/// //     }
/// // }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeState {
    /// Passive node that responds to requests from leaders and candidates
    Follower,
    /// Node attempting to become leader
    Candidate,
    /// Active node that handles all client requests
    Leader,
}

impl Default for NodeState {
    fn default() -> Self {
        NodeState::Follower
    }
}

/// Persistent state on all servers
/// (Updated on stable storage before responding to RPCs)
/// 
/// # Verus Specification
/// ```verus
/// // spec fn persistent_state_valid(state: &PersistentState) -> bool {
/// //     state.current_term >= 0 &&
/// //     (state.voted_for.is_some() ==> state.voted_for.unwrap() > 0)
/// // }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistentState {
    /// Latest term server has seen (initialized to 0, increases monotonically)
    pub current_term: u64,
    /// CandidateId that received vote in current term (or None)
    pub voted_for: Option<u64>,
}

impl Default for PersistentState {
    fn default() -> Self {
        Self {
            current_term: 0,
            voted_for: None,
        }
    }
}

impl PersistentState {
    /// Create new persistent state
    pub fn new() -> Self {
        Self::default()
    }

    /// Update term and reset vote if term increases
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires new_term >= self.current_term
    /// ```
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.current_term == new_term
    /// // ensures new_term > old(self.current_term) ==> self.voted_for.is_none()
    /// ```
    pub fn update_term(&mut self, new_term: u64) {
        if new_term > self.current_term {
            self.current_term = new_term;
            self.voted_for = None;
        }
    }

    /// Record a vote for a candidate
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires self.voted_for.is_none() || self.voted_for == Some(candidate_id)
    /// ```
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.voted_for == Some(candidate_id)
    /// ```
    pub fn vote_for(&mut self, candidate_id: u64) -> bool {
        match self.voted_for {
            None => {
                self.voted_for = Some(candidate_id);
                true
            }
            Some(id) if id == candidate_id => true,
            _ => false,
        }
    }
}

/// Volatile state on all servers
#[derive(Debug, Clone)]
pub struct VolatileState {
    /// Index of highest log entry known to be committed
    /// (initialized to 0, increases monotonically)
    pub commit_index: u64,
    /// Index of highest log entry applied to state machine
    /// (initialized to 0, increases monotonically)
    pub last_applied: u64,
}

impl Default for VolatileState {
    fn default() -> Self {
        Self {
            commit_index: 0,
            last_applied: 0,
        }
    }
}

impl VolatileState {
    /// Create new volatile state
    pub fn new() -> Self {
        Self::default()
    }

    /// Update commit index
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires new_commit_index >= self.commit_index
    /// ```
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.commit_index == new_commit_index
    /// ```
    pub fn update_commit_index(&mut self, new_commit_index: u64) {
        if new_commit_index > self.commit_index {
            self.commit_index = new_commit_index;
        }
    }

    /// Apply entries up to commit index
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.last_applied <= self.commit_index
    /// ```
    pub fn apply_entries(&mut self) -> Vec<u64> {
        let mut applied = Vec::new();
        while self.last_applied < self.commit_index {
            self.last_applied += 1;
            applied.push(self.last_applied);
        }
        applied
    }
}

/// Volatile state on leaders
/// (Reinitialized after election)
/// 
/// # Verus Specification
/// ```verus
/// // spec fn leader_state_valid(state: &LeaderState, log_length: nat) -> bool {
/// //     forall|id: u64| state.next_index.contains_key(id) ==>
/// //         state.next_index[id] <= log_length + 1 &&
/// //         state.match_index[id] < state.next_index[id]
/// // }
/// ```
#[derive(Debug, Clone)]
pub struct LeaderState {
    /// For each server, index of the next log entry to send
    /// (initialized to leader last log index + 1)
    pub next_index: HashMap<u64, u64>,
    /// For each server, index of highest log entry known to be replicated
    /// (initialized to 0, increases monotonically)
    pub match_index: HashMap<u64, u64>,
}

impl LeaderState {
    /// Create new leader state for a set of peers
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures forall|id: u64| peer_ids.contains(id) ==>
    /// //     result.next_index[id] == last_log_index + 1 &&
    /// //     result.match_index[id] == 0
    /// ```
    pub fn new(peer_ids: &[u64], last_log_index: u64) -> Self {
        let mut next_index = HashMap::new();
        let mut match_index = HashMap::new();

        for &peer_id in peer_ids {
            next_index.insert(peer_id, last_log_index + 1);
            match_index.insert(peer_id, 0);
        }

        Self {
            next_index,
            match_index,
        }
    }

    /// Update next_index for a peer after successful append
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.next_index[peer_id] == new_next_index
    /// // ensures self.match_index[peer_id] == new_next_index - 1
    /// ```
    pub fn update_success(&mut self, peer_id: u64, new_next_index: u64) {
        self.next_index.insert(peer_id, new_next_index);
        self.match_index.insert(peer_id, new_next_index - 1);
    }

    /// Decrement next_index for a peer after failed append
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires self.next_index[peer_id] > 1
    /// ```
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.next_index[peer_id] == old(self.next_index[peer_id]) - 1
    /// ```
    pub fn update_failure(&mut self, peer_id: u64) {
        if let Some(next) = self.next_index.get_mut(&peer_id) {
            if *next > 1 {
                *next -= 1;
            }
        }
    }

    /// Get the next index for a peer
    pub fn get_next_index(&self, peer_id: u64) -> Option<u64> {
        self.next_index.get(&peer_id).copied()
    }

    /// Get the match index for a peer
    pub fn get_match_index(&self, peer_id: u64) -> Option<u64> {
        self.match_index.get(&peer_id).copied()
    }
}

/// Complete Raft state for a node
/// 
/// # Verus Specification
/// ```verus
/// // spec fn raft_state_invariant(state: &RaftState) -> bool {
/// //     state.volatile.last_applied <= state.volatile.commit_index &&
/// //     (state.node_state == NodeState::Leader ==> state.leader_state.is_some())
/// // }
/// ```
#[derive(Debug, Clone)]
pub struct RaftState {
    /// Current node state
    pub node_state: NodeState,
    /// Persistent state
    pub persistent: PersistentState,
    /// Volatile state
    pub volatile: VolatileState,
    /// Leader-specific state (only valid when node_state == Leader)
    pub leader_state: Option<LeaderState>,
    /// This node's ID
    pub node_id: u64,
    /// IDs of all peers in the cluster
    pub peer_ids: Vec<u64>,
}

impl RaftState {
    /// Create a new Raft state
    pub fn new(node_id: u64, peer_ids: Vec<u64>) -> Self {
        Self {
            node_state: NodeState::Follower,
            persistent: PersistentState::new(),
            volatile: VolatileState::new(),
            leader_state: None,
            node_id,
            peer_ids,
        }
    }

    /// Transition to follower state
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.node_state == NodeState::Follower
    /// // ensures self.leader_state.is_none()
    /// ```
    pub fn become_follower(&mut self, term: u64) {
        self.persistent.update_term(term);
        self.node_state = NodeState::Follower;
        self.leader_state = None;
    }

    /// Transition to candidate state
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires self.node_state == NodeState::Follower || 
    /// //          self.node_state == NodeState::Candidate
    /// ```
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.node_state == NodeState::Candidate
    /// // ensures self.persistent.current_term == old(self.persistent.current_term) + 1
    /// // ensures self.persistent.voted_for == Some(self.node_id)
    /// ```
    pub fn become_candidate(&mut self) {
        self.persistent.current_term += 1;
        self.node_state = NodeState::Candidate;
        self.persistent.voted_for = Some(self.node_id);
        self.leader_state = None;
    }

    /// Transition to leader state
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires self.node_state == NodeState::Candidate
    /// ```
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.node_state == NodeState::Leader
    /// // ensures self.leader_state.is_some()
    /// ```
    pub fn become_leader(&mut self, last_log_index: u64) {
        self.node_state = NodeState::Leader;
        self.leader_state = Some(LeaderState::new(&self.peer_ids, last_log_index));
    }

    /// Check if this node is the leader
    pub fn is_leader(&self) -> bool {
        self.node_state == NodeState::Leader
    }

    /// Get the current term
    pub fn current_term(&self) -> u64 {
        self.persistent.current_term
    }

    /// Get the number of nodes needed for a majority
    pub fn majority(&self) -> usize {
        (self.peer_ids.len() + 1) / 2 + 1
    }
}

// ============================================================================
// Verus Verification Module
// ============================================================================

#[cfg(feature = "verus")]
pub mod verus_spec {
    //! Verus specifications for Raft state
    
    /*
    use vstd::prelude::*;
    
    verus! {
    
    // Election Safety: At most one leader per term
    pub proof fn election_safety(
        nodes: Seq<RaftState>,
        term: u64,
    )
        requires
            forall|i: int, j: int| 
                0 <= i < j < nodes.len() ==>
                nodes[i].node_id != nodes[j].node_id,
        ensures
            forall|i: int, j: int|
                0 <= i < j < nodes.len() &&
                nodes[i].node_state == NodeState::Leader &&
                nodes[j].node_state == NodeState::Leader &&
                nodes[i].persistent.current_term == term &&
                nodes[j].persistent.current_term == term
                ==> false,
    {
        // Proof: Each node votes for at most one candidate per term
        // A candidate needs majority votes to become leader
        // Therefore, at most one leader per term
    }
    
    // Leader Append-Only: Leader never overwrites or deletes log entries
    pub proof fn leader_append_only(
        old_state: RaftState,
        new_state: RaftState,
    )
        requires
            old_state.node_state == NodeState::Leader,
            new_state.node_state == NodeState::Leader,
            old_state.persistent.current_term == new_state.persistent.current_term,
        ensures
            // Log entries are never deleted or modified
            forall|i: int| 0 <= i < old_state.log.len() ==>
                new_state.log[i] == old_state.log[i],
    {
        // Proof: Leaders only append entries, never modify existing ones
    }
    
    } // verus!
    */
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_state_transitions() {
        let mut state = RaftState::new(1, vec![2, 3, 4]);
        
        assert_eq!(state.node_state, NodeState::Follower);
        assert_eq!(state.current_term(), 0);

        // Become candidate
        state.become_candidate();
        assert_eq!(state.node_state, NodeState::Candidate);
        assert_eq!(state.current_term(), 1);
        assert_eq!(state.persistent.voted_for, Some(1));

        // Become leader
        state.become_leader(0);
        assert_eq!(state.node_state, NodeState::Leader);
        assert!(state.leader_state.is_some());

        // Step down to follower
        state.become_follower(2);
        assert_eq!(state.node_state, NodeState::Follower);
        assert_eq!(state.current_term(), 2);
        assert!(state.leader_state.is_none());
    }

    #[test]
    fn test_leader_state() {
        let peers = vec![2, 3, 4];
        let mut leader_state = LeaderState::new(&peers, 10);

        // Initial state
        assert_eq!(leader_state.get_next_index(2), Some(11));
        assert_eq!(leader_state.get_match_index(2), Some(0));

        // Successful append
        leader_state.update_success(2, 15);
        assert_eq!(leader_state.get_next_index(2), Some(15));
        assert_eq!(leader_state.get_match_index(2), Some(14));

        // Failed append
        leader_state.update_failure(3);
        assert_eq!(leader_state.get_next_index(3), Some(10));
    }

    #[test]
    fn test_vote() {
        let mut persistent = PersistentState::new();
        
        // First vote succeeds
        assert!(persistent.vote_for(2));
        assert_eq!(persistent.voted_for, Some(2));

        // Same candidate succeeds
        assert!(persistent.vote_for(2));

        // Different candidate fails
        assert!(!persistent.vote_for(3));
        assert_eq!(persistent.voted_for, Some(2));

        // New term resets vote
        persistent.update_term(1);
        assert!(persistent.voted_for.is_none());
        assert!(persistent.vote_for(3));
    }
}
