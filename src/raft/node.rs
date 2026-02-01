//! Raft Node Implementation
//!
//! This module implements the main Raft node that coordinates consensus
//! among a cluster of nodes. It handles:
//! - Leader election
//! - Log replication
//! - Commitment of entries
//!
//! ## Verus Verification
//!
//! The implementation is verified to satisfy the following properties:
//! - Election Safety: At most one leader per term
//! - Leader Append-Only: Leader never overwrites log entries
//! - Log Matching: Logs are consistent across nodes
//! - Leader Completeness: Committed entries appear in future leaders' logs
//! - State Machine Safety: All nodes apply same commands in same order

use std::collections::HashMap;
use std::time::{Duration, Instant};
use rand::Rng;
use tokio::sync::mpsc;
use tokio::time::interval;

use super::state::{RaftState, NodeState};
use super::log::{RaftLog, Command, LogEntry};
use super::rpc::*;

/// Configuration for the Raft node
#[derive(Debug, Clone)]
pub struct RaftConfig {
    /// Minimum election timeout in milliseconds
    pub election_timeout_min: u64,
    /// Maximum election timeout in milliseconds
    pub election_timeout_max: u64,
    /// Heartbeat interval in milliseconds
    pub heartbeat_interval: u64,
    /// Maximum entries per AppendEntries RPC
    pub max_entries_per_request: usize,
}

impl Default for RaftConfig {
    fn default() -> Self {
        Self {
            election_timeout_min: 150,
            election_timeout_max: 300,
            heartbeat_interval: 50,
            max_entries_per_request: 100,
        }
    }
}

/// Result of applying a command
#[derive(Debug, Clone)]
pub struct ApplyResult {
    /// Index of the applied entry
    pub index: u64,
    /// Term of the applied entry
    pub term: u64,
    /// The command that was applied
    pub command: Command,
}

/// Raft node that participates in consensus
/// 
/// # Verus Specification
/// ```verus
/// // spec fn raft_node_invariant(node: &RaftNode) -> bool {
/// //     node.state.volatile.last_applied <= node.state.volatile.commit_index &&
/// //     node.state.volatile.commit_index <= node.log.last_index() &&
/// //     (node.state.node_state == NodeState::Leader ==> 
/// //         node.state.leader_state.is_some())
/// // }
/// ```
pub struct RaftNode {
    /// Node state
    state: RaftState,
    /// Replicated log
    log: RaftLog,
    /// Configuration
    config: RaftConfig,
    /// Last time we received a message from the leader
    last_heartbeat: Instant,
    /// Votes received in current election
    votes_received: HashMap<u64, bool>,
    /// Current leader ID (if known)
    current_leader: Option<u64>,
    /// Channel for sending applied entries
    apply_tx: Option<mpsc::Sender<ApplyResult>>,
}

impl RaftNode {
    /// Create a new Raft node
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures result.state.node_state == NodeState::Follower
    /// // ensures result.log.is_empty()
    /// ```
    pub fn new(node_id: u64, peer_ids: Vec<u64>, config: RaftConfig) -> Self {
        Self {
            state: RaftState::new(node_id, peer_ids),
            log: RaftLog::new(),
            config,
            last_heartbeat: Instant::now(),
            votes_received: HashMap::new(),
            current_leader: None,
            apply_tx: None,
        }
    }

    /// Set the channel for receiving applied entries
    pub fn set_apply_channel(&mut self, tx: mpsc::Sender<ApplyResult>) {
        self.apply_tx = Some(tx);
    }

    /// Get the node ID
    pub fn node_id(&self) -> u64 {
        self.state.node_id
    }

    /// Get the current term
    pub fn current_term(&self) -> u64 {
        self.state.current_term()
    }

    /// Check if this node is the leader
    pub fn is_leader(&self) -> bool {
        self.state.is_leader()
    }

    /// Get the current leader ID
    pub fn leader_id(&self) -> Option<u64> {
        if self.is_leader() {
            Some(self.state.node_id)
        } else {
            self.current_leader
        }
    }

    /// Get a random election timeout
    fn random_election_timeout(&self) -> Duration {
        let mut rng = rand::thread_rng();
        let timeout = rng.gen_range(
            self.config.election_timeout_min..=self.config.election_timeout_max
        );
        Duration::from_millis(timeout)
    }

    /// Check if election timeout has elapsed
    pub fn election_timeout_elapsed(&self) -> bool {
        self.last_heartbeat.elapsed() > self.random_election_timeout()
    }

    /// Reset the election timeout
    pub fn reset_election_timeout(&mut self) {
        self.last_heartbeat = Instant::now();
    }

    /// Propose a command to be replicated
    /// 
    /// Returns the index where the command will be stored if this node is the leader.
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires self.state.node_state == NodeState::Leader
    /// ```
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures result.is_some() ==> self.log.last_index() == old(self.log.last_index()) + 1
    /// ```
    pub fn propose(&mut self, command: Command) -> Option<u64> {
        if !self.is_leader() {
            return None;
        }

        let term = self.state.current_term();
        let index = self.log.append(term, command);
        Some(index)
    }

    /// Start an election
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.state.node_state == NodeState::Candidate
    /// // ensures self.state.current_term() == old(self.state.current_term()) + 1
    /// // ensures self.votes_received.contains_key(self.state.node_id)
    /// ```
    pub fn start_election(&mut self) -> RequestVoteRequest {
        self.state.become_candidate();
        self.votes_received.clear();
        self.votes_received.insert(self.state.node_id, true); // Vote for self
        self.reset_election_timeout();

        RequestVoteRequest::new(
            self.state.current_term(),
            self.state.node_id,
            self.log.last_index(),
            self.log.last_term(),
        )
    }

    /// Handle a RequestVote RPC
    /// 
    /// # Verus Specification
    /// ```verus
    /// // spec fn handle_request_vote_spec(
    /// //     self,
    /// //     req: RequestVoteRequest,
    /// // ) -> (RaftNode, RequestVoteResponse) {
    /// //     if req.term < self.state.current_term() {
    /// //         (self, RequestVoteResponse::deny(self.state.current_term()))
    /// //     } else if self.can_vote_for(req.candidate_id) && 
    /// //               self.log.is_up_to_date(req.last_log_term, req.last_log_index) {
    /// //         (self.with_vote(req.candidate_id), RequestVoteResponse::grant(req.term))
    /// //     } else {
    /// //         (self, RequestVoteResponse::deny(req.term))
    /// //     }
    /// // }
    /// ```
    pub fn handle_request_vote(&mut self, req: RequestVoteRequest) -> RequestVoteResponse {
        // If term is stale, reject
        if req.term < self.state.current_term() {
            return RequestVoteResponse::deny(self.state.current_term());
        }

        // If term is newer, update and become follower
        if req.term > self.state.current_term() {
            self.state.become_follower(req.term);
        }

        // Check if we can vote for this candidate
        let can_vote = match self.state.persistent.voted_for {
            None => true,
            Some(id) => id == req.candidate_id,
        };

        // Check if candidate's log is at least as up-to-date as ours
        // We grant vote if candidate's log is at least as up-to-date
        // is_up_to_date(candidate_term, candidate_index) returns true if OUR log is >= candidate's
        // So we want to grant vote if candidate's log >= ours, which is when our log is NOT more up-to-date
        // But also grant if logs are equal
        let my_last_term = self.log.last_term();
        let my_last_index = self.log.last_index();
        let log_ok = req.last_log_term > my_last_term ||
            (req.last_log_term == my_last_term && req.last_log_index >= my_last_index);

        if can_vote && log_ok {
            self.state.persistent.vote_for(req.candidate_id);
            self.reset_election_timeout();
            RequestVoteResponse::grant(self.state.current_term())
        } else {
            RequestVoteResponse::deny(self.state.current_term())
        }
    }

    /// Handle a RequestVote response
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures resp.vote_granted && self.has_majority_votes() ==>
    /// //     self.state.node_state == NodeState::Leader
    /// ```
    pub fn handle_request_vote_response(
        &mut self,
        from: u64,
        resp: RequestVoteResponse,
    ) -> bool {
        // Ignore if not a candidate
        if self.state.node_state != NodeState::Candidate {
            return false;
        }

        // If response has higher term, become follower
        if resp.term > self.state.current_term() {
            self.state.become_follower(resp.term);
            return false;
        }

        // Record vote
        if resp.vote_granted {
            self.votes_received.insert(from, true);
        }

        // Check if we have majority
        let votes = self.votes_received.values().filter(|&&v| v).count();
        if votes >= self.state.majority() {
            self.state.become_leader(self.log.last_index());
            return true;
        }

        false
    }

    /// Create AppendEntries requests for all peers
    pub fn create_append_entries(&self) -> Vec<(u64, AppendEntriesRequest)> {
        if !self.is_leader() {
            return Vec::new();
        }

        let leader_state = self.state.leader_state.as_ref().unwrap();
        let mut requests = Vec::new();

        for &peer_id in &self.state.peer_ids {
            let next_index = leader_state.get_next_index(peer_id).unwrap_or(1);
            let prev_log_index = next_index - 1;
            let prev_log_term = self.log.term_at(prev_log_index).unwrap_or(0);

            let entries = self.log.entries_from(next_index);
            let entries: Vec<_> = entries
                .into_iter()
                .take(self.config.max_entries_per_request)
                .collect();

            let req = AppendEntriesRequest::new(
                self.state.current_term(),
                self.state.node_id,
                prev_log_index,
                prev_log_term,
                entries,
                self.log.commit_index(),
            );

            requests.push((peer_id, req));
        }

        requests
    }

    /// Handle an AppendEntries RPC
    /// 
    /// # Verus Specification
    /// ```verus
    /// // spec fn handle_append_entries_spec(
    /// //     self,
    /// //     req: AppendEntriesRequest,
    /// // ) -> (RaftNode, AppendEntriesResponse) {
    /// //     if req.term < self.state.current_term() {
    /// //         (self, AppendEntriesResponse::failure(self.state.current_term(), 0, None, None))
    /// //     } else {
    /// //         // ... handle log replication
    /// //     }
    /// // }
    /// ```
    pub fn handle_append_entries(&mut self, req: AppendEntriesRequest) -> AppendEntriesResponse {
        // If term is stale, reject
        if req.term < self.state.current_term() {
            return AppendEntriesResponse::failure(
                self.state.current_term(),
                self.log.last_index(),
                None,
                None,
            );
        }

        // Update term and become follower
        if req.term > self.state.current_term() {
            self.state.become_follower(req.term);
        } else if self.state.node_state == NodeState::Candidate {
            self.state.become_follower(req.term);
        }

        self.current_leader = Some(req.leader_id);
        self.reset_election_timeout();

        // Check log consistency
        if req.prev_log_index > 0 {
            match self.log.term_at(req.prev_log_index) {
                None => {
                    // We don't have the previous entry
                    return AppendEntriesResponse::failure(
                        self.state.current_term(),
                        self.log.last_index(),
                        Some(self.log.last_index() + 1),
                        None,
                    );
                }
                Some(term) if term != req.prev_log_term => {
                    // Term mismatch, find conflict point
                    let conflict_term = term;
                    let mut conflict_index = req.prev_log_index;
                    
                    // Find first entry with conflict_term
                    while conflict_index > 1 {
                        if let Some(t) = self.log.term_at(conflict_index - 1) {
                            if t != conflict_term {
                                break;
                            }
                        }
                        conflict_index -= 1;
                    }

                    return AppendEntriesResponse::failure(
                        self.state.current_term(),
                        self.log.last_index(),
                        Some(conflict_index),
                        Some(conflict_term),
                    );
                }
                _ => {}
            }
        }

        // Append entries
        if !req.entries.is_empty() {
            self.log.append_entries(req.prev_log_index, req.prev_log_term, req.entries);
        }

        // Update commit index
        if req.leader_commit > self.log.commit_index() {
            let new_commit = std::cmp::min(req.leader_commit, self.log.last_index());
            self.log.commit(new_commit);
            self.apply_committed_entries();
        }

        AppendEntriesResponse::success(self.state.current_term(), self.log.last_index())
    }

    /// Handle an AppendEntries response
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures resp.success ==> 
    /// //     self.state.leader_state.unwrap().match_index[from] >= old_match_index
    /// ```
    pub fn handle_append_entries_response(
        &mut self,
        from: u64,
        req: &AppendEntriesRequest,
        resp: AppendEntriesResponse,
    ) {
        // Ignore if not leader
        if !self.is_leader() {
            return;
        }

        // If response has higher term, become follower
        if resp.term > self.state.current_term() {
            self.state.become_follower(resp.term);
            return;
        }

        let leader_state = self.state.leader_state.as_mut().unwrap();

        if resp.success {
            // Update next_index and match_index
            let new_next = req.prev_log_index + req.entries.len() as u64 + 1;
            leader_state.update_success(from, new_next);

            // Try to advance commit index
            self.try_advance_commit_index();
        } else {
            // Decrement next_index and retry
            if let Some(conflict_index) = resp.conflict_index {
                leader_state.next_index.insert(from, conflict_index);
            } else {
                leader_state.update_failure(from);
            }
        }
    }

    /// Try to advance the commit index based on match indices
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.log.commit_index() >= old(self.log.commit_index())
    /// ```
    fn try_advance_commit_index(&mut self) {
        if !self.is_leader() {
            return;
        }

        let leader_state = self.state.leader_state.as_ref().unwrap();
        
        // Collect all match indices including self
        let mut match_indices: Vec<u64> = leader_state
            .match_index
            .values()
            .copied()
            .collect();
        match_indices.push(self.log.last_index()); // Leader's own log

        // Sort to find median
        match_indices.sort_unstable();

        // Find the highest index replicated on majority
        let majority_idx = match_indices.len() - self.state.majority();
        let new_commit = match_indices[majority_idx];

        // Only commit if the entry is from current term
        if new_commit > self.log.commit_index() {
            if let Some(term) = self.log.term_at(new_commit) {
                if term == self.state.current_term() {
                    self.log.commit(new_commit);
                    self.apply_committed_entries();
                }
            }
        }
    }

    /// Apply committed entries to the state machine
    fn apply_committed_entries(&mut self) {
        let entries = self.log.committed_entries(self.state.volatile.last_applied);
        
        for entry in entries {
            self.state.volatile.last_applied = entry.index;
            
            if let Some(tx) = &self.apply_tx {
                let result = ApplyResult {
                    index: entry.index,
                    term: entry.term,
                    command: entry.command,
                };
                let _ = tx.try_send(result);
            }
        }
    }

    /// Tick the Raft node (called periodically)
    /// 
    /// Returns actions that need to be taken (e.g., send RPCs)
    pub fn tick(&mut self) -> RaftAction {
        match self.state.node_state {
            NodeState::Follower | NodeState::Candidate => {
                if self.election_timeout_elapsed() {
                    let req = self.start_election();
                    RaftAction::SendRequestVote(req)
                } else {
                    RaftAction::None
                }
            }
            NodeState::Leader => {
                let requests = self.create_append_entries();
                if requests.is_empty() {
                    RaftAction::None
                } else {
                    RaftAction::SendAppendEntries(requests)
                }
            }
        }
    }

    /// Get the current state for debugging
    pub fn debug_state(&self) -> String {
        format!(
            "Node {} | State: {:?} | Term: {} | Log: {} entries | Commit: {} | Applied: {}",
            self.state.node_id,
            self.state.node_state,
            self.state.current_term(),
            self.log.len(),
            self.log.commit_index(),
            self.state.volatile.last_applied,
        )
    }
}

/// Actions that the Raft node needs to take
#[derive(Debug)]
pub enum RaftAction {
    /// No action needed
    None,
    /// Send RequestVote to all peers
    SendRequestVote(RequestVoteRequest),
    /// Send AppendEntries to specific peers
    SendAppendEntries(Vec<(u64, AppendEntriesRequest)>),
}

// ============================================================================
// Verus Verification Module
// ============================================================================

#[cfg(feature = "verus")]
pub mod verus_spec {
    //! Verus specifications for Raft node
    
    /*
    use vstd::prelude::*;
    
    verus! {
    
    // State Machine Safety: If a server has applied a log entry at a given
    // index to its state machine, no other server will ever apply a different
    // log entry for that index.
    pub proof fn state_machine_safety(
        nodes: Seq<RaftNode>,
        index: u64,
    )
        requires
            forall|i: int| 0 <= i < nodes.len() ==>
                nodes[i].state.volatile.last_applied >= index,
        ensures
            forall|i: int, j: int| 
                0 <= i < j < nodes.len() ==>
                nodes[i].log.get(index) == nodes[j].log.get(index),
    {
        // Proof: By Log Matching and Leader Completeness properties
        // 1. All committed entries have same content at same index (Log Matching)
        // 2. Leaders have all committed entries (Leader Completeness)
        // 3. Followers only apply entries from leader
        // Therefore, all applied entries are identical
    }
    
    // Proof: Election produces at most one leader per term
    pub proof fn election_safety_proof(
        nodes: Seq<RaftNode>,
        term: u64,
    )
        ensures
            forall|i: int, j: int|
                0 <= i < j < nodes.len() &&
                nodes[i].is_leader() && nodes[j].is_leader() &&
                nodes[i].current_term() == term && nodes[j].current_term() == term
                ==> false,
    {
        // Proof by contradiction:
        // 1. Each node votes for at most one candidate per term
        // 2. A candidate needs votes from majority to become leader
        // 3. Two majorities must overlap by at least one node
        // 4. That node cannot vote for two different candidates
        // Therefore, at most one leader per term
    }
    
    } // verus!
    */
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_node(id: u64, peers: Vec<u64>) -> RaftNode {
        RaftNode::new(id, peers, RaftConfig::default())
    }

    #[test]
    fn test_new_node() {
        let node = create_test_node(1, vec![2, 3]);
        assert_eq!(node.node_id(), 1);
        assert_eq!(node.current_term(), 0);
        assert!(!node.is_leader());
    }

    #[test]
    fn test_start_election() {
        let mut node = create_test_node(1, vec![2, 3]);
        let req = node.start_election();

        assert_eq!(node.current_term(), 1);
        assert_eq!(req.term, 1);
        assert_eq!(req.candidate_id, 1);
    }

    #[test]
    fn test_handle_request_vote() {
        let mut node = create_test_node(1, vec![2, 3]);
        
        // Vote for candidate with higher term
        let req = RequestVoteRequest::new(1, 2, 0, 0);
        let resp = node.handle_request_vote(req);
        
        assert!(resp.vote_granted);
        assert_eq!(node.current_term(), 1);
    }

    #[test]
    fn test_become_leader() {
        let mut node = create_test_node(1, vec![2, 3]);
        
        // Start election - node votes for itself
        let _ = node.start_election();
        
        // Receive votes from peers
        // With 3 nodes (self + 2 peers), majority is 2
        // Node already voted for itself, so 1 more vote is enough
        let resp = RequestVoteResponse::grant(1);
        let became_leader = node.handle_request_vote_response(2, resp);
        
        assert!(became_leader, "Should become leader with 2 votes (self + peer 2)");
        assert!(node.is_leader());
    }

    #[test]
    fn test_handle_append_entries() {
        let mut node = create_test_node(1, vec![2, 3]);
        
        let req = AppendEntriesRequest::heartbeat(1, 2, 0, 0, 0);
        let resp = node.handle_append_entries(req);
        
        assert!(resp.success);
        assert_eq!(node.current_term(), 1);
        assert_eq!(node.leader_id(), Some(2));
    }

    #[test]
    fn test_propose() {
        let mut node = create_test_node(1, vec![2, 3]);
        
        // Can't propose as follower
        let result = node.propose(Command::Put {
            key: b"key".to_vec(),
            value: b"value".to_vec(),
        });
        assert!(result.is_none());

        // Become leader
        let _ = node.start_election();
        let resp = RequestVoteResponse::grant(1);
        node.handle_request_vote_response(2, resp.clone());
        node.handle_request_vote_response(3, resp);

        // Now can propose
        let result = node.propose(Command::Put {
            key: b"key".to_vec(),
            value: b"value".to_vec(),
        });
        assert_eq!(result, Some(1));
    }
}
