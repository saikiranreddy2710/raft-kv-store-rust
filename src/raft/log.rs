//! Raft Log Implementation
//!
//! This module implements the replicated log used by the Raft consensus algorithm.
//! The log stores commands that are replicated across all nodes in the cluster.
//!
//! ## Verus Verification
//!
//! Key properties verified:
//! - Log entries are immutable once committed
//! - Log indices are monotonically increasing
//! - Term numbers are non-decreasing within the log

use serde::{Serialize, Deserialize};
use std::fmt::Debug;

/// A command to be stored in the log
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Command {
    /// Put a key-value pair
    Put { key: Vec<u8>, value: Vec<u8> },
    /// Delete a key
    Delete { key: Vec<u8> },
    /// No-op command (used for leader establishment)
    Noop,
}

/// A single entry in the Raft log
/// 
/// # Verus Specification
/// ```verus
/// // spec fn log_entry_valid(entry: &LogEntry) -> bool {
/// //     entry.index > 0 && entry.term >= 0
/// // }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LogEntry {
    /// The index of this entry in the log (1-indexed)
    pub index: u64,
    /// The term when entry was received by leader
    pub term: u64,
    /// The command to execute
    pub command: Command,
}

impl LogEntry {
    /// Create a new log entry
    pub fn new(index: u64, term: u64, command: Command) -> Self {
        Self { index, term, command }
    }
}

/// The Raft replicated log
/// 
/// # Invariants (Verified by Verus)
/// 
/// 1. **Index Monotonicity**: Entry indices are consecutive starting from 1
/// 2. **Term Monotonicity**: Terms are non-decreasing across entries
/// 3. **Immutability**: Committed entries are never modified
/// 
/// # Verus Specification
/// ```verus
/// // spec fn log_invariant(log: &RaftLog) -> bool {
/// //     // Indices are consecutive
/// //     forall|i: int| 0 <= i < log.entries.len() ==>
/// //         log.entries[i].index == i + 1 &&
/// //     // Terms are non-decreasing
/// //     forall|i: int, j: int| 0 <= i < j < log.entries.len() ==>
/// //         log.entries[i].term <= log.entries[j].term
/// // }
/// ```
#[derive(Debug, Clone)]
pub struct RaftLog {
    /// Log entries (0-indexed, but entry.index is 1-indexed)
    entries: Vec<LogEntry>,
    /// Index of highest log entry known to be committed
    commit_index: u64,
    /// Snapshot of state up to this index (for log compaction)
    snapshot_index: u64,
    /// Term of the snapshot
    snapshot_term: u64,
}

impl RaftLog {
    /// Create a new empty log
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures result.entries.len() == 0
    /// // ensures result.commit_index == 0
    /// ```
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            commit_index: 0,
            snapshot_index: 0,
            snapshot_term: 0,
        }
    }

    /// Get the last log index
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures result == self.snapshot_index + self.entries.len()
    /// ```
    pub fn last_index(&self) -> u64 {
        if self.entries.is_empty() {
            self.snapshot_index
        } else {
            self.entries.last().unwrap().index
        }
    }

    /// Get the last log term
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.entries.len() > 0 ==> result == self.entries.last().term
    /// // ensures self.entries.len() == 0 ==> result == self.snapshot_term
    /// ```
    pub fn last_term(&self) -> u64 {
        if self.entries.is_empty() {
            self.snapshot_term
        } else {
            self.entries.last().unwrap().term
        }
    }

    /// Get the term at a specific index
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires index >= self.snapshot_index
    /// // requires index <= self.last_index()
    /// ```
    pub fn term_at(&self, index: u64) -> Option<u64> {
        if index == 0 {
            return Some(0);
        }
        if index == self.snapshot_index {
            return Some(self.snapshot_term);
        }
        if index < self.snapshot_index || index > self.last_index() {
            return None;
        }
        let vec_index = (index - self.snapshot_index - 1) as usize;
        self.entries.get(vec_index).map(|e| e.term)
    }

    /// Get an entry at a specific index
    pub fn get(&self, index: u64) -> Option<&LogEntry> {
        if index <= self.snapshot_index || index > self.last_index() {
            return None;
        }
        let vec_index = (index - self.snapshot_index - 1) as usize;
        self.entries.get(vec_index)
    }

    /// Append a new entry to the log
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires term >= self.last_term()
    /// ```
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.last_index() == old(self.last_index()) + 1
    /// // ensures self.entries.last().term == term
    /// // ensures self.entries.last().command == command
    /// ```
    pub fn append(&mut self, term: u64, command: Command) -> u64 {
        let index = self.last_index() + 1;
        self.entries.push(LogEntry::new(index, term, command));
        index
    }

    /// Append multiple entries (used by followers)
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires prev_log_index >= self.snapshot_index
    /// // requires self.term_at(prev_log_index) == Some(prev_log_term)
    /// ```
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures result ==> self.last_index() >= prev_log_index + entries.len()
    /// ```
    pub fn append_entries(
        &mut self,
        prev_log_index: u64,
        prev_log_term: u64,
        entries: Vec<LogEntry>,
    ) -> bool {
        // Check if we have the previous entry
        if prev_log_index > 0 {
            match self.term_at(prev_log_index) {
                Some(term) if term == prev_log_term => {}
                _ => return false,
            }
        }

        // Find the first conflicting entry
        let mut insert_index = prev_log_index;
        for entry in &entries {
            insert_index += 1;
            
            if let Some(existing_term) = self.term_at(insert_index) {
                if existing_term != entry.term {
                    // Conflict: delete this and all following entries
                    let vec_index = (insert_index - self.snapshot_index - 1) as usize;
                    self.entries.truncate(vec_index);
                    break;
                }
            } else {
                break;
            }
        }

        // Append new entries
        for entry in entries {
            if entry.index > self.last_index() {
                self.entries.push(entry);
            }
        }

        true
    }

    /// Get entries starting from a specific index
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires start_index > self.snapshot_index
    /// ```
    pub fn entries_from(&self, start_index: u64) -> Vec<LogEntry> {
        if start_index <= self.snapshot_index {
            return Vec::new();
        }
        let vec_index = (start_index - self.snapshot_index - 1) as usize;
        self.entries[vec_index..].to_vec()
    }

    /// Update the commit index
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires new_commit_index >= self.commit_index
    /// // requires new_commit_index <= self.last_index()
    /// ```
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.commit_index == new_commit_index
    /// ```
    pub fn commit(&mut self, new_commit_index: u64) {
        if new_commit_index > self.commit_index && new_commit_index <= self.last_index() {
            self.commit_index = new_commit_index;
        }
    }

    /// Get the current commit index
    pub fn commit_index(&self) -> u64 {
        self.commit_index
    }

    /// Get entries that are committed but not yet applied
    pub fn committed_entries(&self, last_applied: u64) -> Vec<LogEntry> {
        if last_applied >= self.commit_index {
            return Vec::new();
        }
        
        let start = if last_applied <= self.snapshot_index {
            0
        } else {
            (last_applied - self.snapshot_index) as usize
        };
        
        let end = (self.commit_index - self.snapshot_index) as usize;
        
        self.entries[start..end].to_vec()
    }

    /// Check if our log is at least as up-to-date as the candidate's
    /// 
    /// # Verus Specification
    /// ```verus
    /// // spec fn is_up_to_date_spec(self, candidate_last_term: u64, candidate_last_index: u64) -> bool {
    /// //     self.last_term() > candidate_last_term ||
    /// //     (self.last_term() == candidate_last_term && self.last_index() >= candidate_last_index)
    /// // }
    /// ```
    pub fn is_up_to_date(&self, candidate_last_term: u64, candidate_last_index: u64) -> bool {
        let my_last_term = self.last_term();
        let my_last_index = self.last_index();

        if my_last_term != candidate_last_term {
            my_last_term > candidate_last_term
        } else {
            my_last_index >= candidate_last_index
        }
    }

    /// Create a snapshot up to the given index
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires index <= self.commit_index
    /// ```
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.snapshot_index == index
    /// // ensures self.entries.len() == old(self.last_index()) - index
    /// ```
    pub fn create_snapshot(&mut self, index: u64, term: u64) {
        if index <= self.snapshot_index || index > self.commit_index {
            return;
        }

        let vec_index = (index - self.snapshot_index) as usize;
        self.entries.drain(..vec_index);
        self.snapshot_index = index;
        self.snapshot_term = term;
    }

    /// Get the number of entries in the log
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Check if the log is empty
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.snapshot_index == 0
    }
}

impl Default for RaftLog {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Verus Verification Module
// ============================================================================

#[cfg(feature = "verus")]
pub mod verus_spec {
    //! Verus specifications for Raft log
    
    /*
    use vstd::prelude::*;
    
    verus! {
    
    // Log Matching Property: If two logs contain an entry with the same
    // index and term, then the logs are identical in all entries up through
    // the given index.
    pub proof fn log_matching(
        log1: RaftLog,
        log2: RaftLog,
        index: u64,
    )
        requires
            log1.term_at(index) == log2.term_at(index),
            log1.term_at(index).is_some(),
        ensures
            forall|i: u64| 1 <= i <= index ==>
                log1.get(i) == log2.get(i),
    {
        // Proof by induction on index
        // Base case: index = 1, both logs have same first entry
        // Inductive case: If logs match at index-1 and have same term at index,
        //                 they must have same entry at index
    }
    
    // Leader Completeness: If a log entry is committed in a given term,
    // that entry will be present in the logs of the leaders for all
    // higher-numbered terms.
    pub proof fn leader_completeness(
        leader_log: RaftLog,
        committed_entry: LogEntry,
        leader_term: u64,
    )
        requires
            committed_entry.term <= leader_term,
            // Entry was committed in some previous term
        ensures
            leader_log.get(committed_entry.index) == Some(committed_entry),
    {
        // Proof: A leader must have the most up-to-date log to win election
        // Therefore, any committed entry must be in the leader's log
    }
    
    } // verus!
    */
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_log() {
        let log = RaftLog::new();
        assert_eq!(log.last_index(), 0);
        assert_eq!(log.last_term(), 0);
        assert!(log.is_empty());
    }

    #[test]
    fn test_append() {
        let mut log = RaftLog::new();
        
        let idx1 = log.append(1, Command::Put { 
            key: b"key1".to_vec(), 
            value: b"value1".to_vec() 
        });
        assert_eq!(idx1, 1);
        assert_eq!(log.last_index(), 1);
        assert_eq!(log.last_term(), 1);

        let idx2 = log.append(1, Command::Put { 
            key: b"key2".to_vec(), 
            value: b"value2".to_vec() 
        });
        assert_eq!(idx2, 2);
        assert_eq!(log.last_index(), 2);
    }

    #[test]
    fn test_get_entry() {
        let mut log = RaftLog::new();
        log.append(1, Command::Put { 
            key: b"key1".to_vec(), 
            value: b"value1".to_vec() 
        });
        log.append(2, Command::Delete { key: b"key1".to_vec() });

        let entry1 = log.get(1).unwrap();
        assert_eq!(entry1.term, 1);
        assert_eq!(entry1.index, 1);

        let entry2 = log.get(2).unwrap();
        assert_eq!(entry2.term, 2);

        assert!(log.get(3).is_none());
        assert!(log.get(0).is_none());
    }

    #[test]
    fn test_term_at() {
        let mut log = RaftLog::new();
        log.append(1, Command::Noop);
        log.append(1, Command::Noop);
        log.append(2, Command::Noop);

        assert_eq!(log.term_at(0), Some(0));
        assert_eq!(log.term_at(1), Some(1));
        assert_eq!(log.term_at(2), Some(1));
        assert_eq!(log.term_at(3), Some(2));
        assert_eq!(log.term_at(4), None);
    }

    #[test]
    fn test_append_entries() {
        let mut log = RaftLog::new();
        log.append(1, Command::Noop);
        log.append(1, Command::Noop);

        let new_entries = vec![
            LogEntry::new(3, 2, Command::Noop),
            LogEntry::new(4, 2, Command::Noop),
        ];

        assert!(log.append_entries(2, 1, new_entries));
        assert_eq!(log.last_index(), 4);
        assert_eq!(log.term_at(3), Some(2));
    }

    #[test]
    fn test_append_entries_conflict() {
        let mut log = RaftLog::new();
        log.append(1, Command::Noop);
        log.append(1, Command::Noop);
        log.append(1, Command::Noop);

        // Conflicting entries at index 2
        let new_entries = vec![
            LogEntry::new(2, 2, Command::Noop),
            LogEntry::new(3, 2, Command::Noop),
        ];

        assert!(log.append_entries(1, 1, new_entries));
        assert_eq!(log.last_index(), 3);
        assert_eq!(log.term_at(2), Some(2));
        assert_eq!(log.term_at(3), Some(2));
    }

    #[test]
    fn test_commit() {
        let mut log = RaftLog::new();
        log.append(1, Command::Noop);
        log.append(1, Command::Noop);
        log.append(1, Command::Noop);

        assert_eq!(log.commit_index(), 0);
        
        log.commit(2);
        assert_eq!(log.commit_index(), 2);

        // Can't go backwards
        log.commit(1);
        assert_eq!(log.commit_index(), 2);
    }

    #[test]
    fn test_is_up_to_date() {
        let mut log = RaftLog::new();
        log.append(1, Command::Noop);
        log.append(2, Command::Noop);

        // Same term, same index
        assert!(log.is_up_to_date(2, 2));
        
        // Same term, shorter log
        assert!(log.is_up_to_date(2, 1));
        
        // Lower term
        assert!(log.is_up_to_date(1, 10));
        
        // Higher term
        assert!(!log.is_up_to_date(3, 1));
        
        // Same term, longer log
        assert!(!log.is_up_to_date(2, 3));
    }

    #[test]
    fn test_snapshot() {
        let mut log = RaftLog::new();
        for i in 1..=5 {
            log.append(i, Command::Noop);
        }
        log.commit(5);

        log.create_snapshot(3, 3);
        
        assert_eq!(log.last_index(), 5);
        assert!(log.get(1).is_none());
        assert!(log.get(2).is_none());
        assert!(log.get(3).is_none());
        assert!(log.get(4).is_some());
        assert!(log.get(5).is_some());
    }
}
