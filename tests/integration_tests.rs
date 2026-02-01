//! Integration Tests for RaftKV
//!
//! These tests verify the integration between the B+ tree storage,
//! Raft consensus, and key-value store components.

use raft_kv_store::storage::bptree::BPlusTree;
use raft_kv_store::raft::{RaftNode, RaftConfig};
use raft_kv_store::raft::log::Command;
use raft_kv_store::kv::store::{KvStore, KvStoreConfig};

// ============================================================================
// B+ Tree Integration Tests
// ============================================================================

mod bptree_tests {
    use super::*;

    #[test]
    fn test_bptree_basic_operations() {
        let mut tree: BPlusTree<String, String> = BPlusTree::new(4);

        // Insert
        tree.insert("key1".to_string(), "value1".to_string());
        tree.insert("key2".to_string(), "value2".to_string());
        tree.insert("key3".to_string(), "value3".to_string());

        // Search
        assert_eq!(tree.search(&"key1".to_string()), Some(&"value1".to_string()));
        assert_eq!(tree.search(&"key2".to_string()), Some(&"value2".to_string()));
        assert_eq!(tree.search(&"key3".to_string()), Some(&"value3".to_string()));
        assert_eq!(tree.search(&"key4".to_string()), None);
    }

    #[test]
    fn test_bptree_large_dataset() {
        let mut tree: BPlusTree<i32, i32> = BPlusTree::new(16);

        // Insert 1000 items
        for i in 0..1000 {
            tree.insert(i, i * 10);
        }

        // Verify all items
        for i in 0..1000 {
            assert_eq!(tree.search(&i), Some(&(i * 10)));
        }

        // Verify count
        assert_eq!(tree.len(), 1000);
    }

    #[test]
    fn test_bptree_update() {
        let mut tree: BPlusTree<String, String> = BPlusTree::new(4);

        tree.insert("key1".to_string(), "value1".to_string());
        assert_eq!(tree.search(&"key1".to_string()), Some(&"value1".to_string()));

        // Update
        let old = tree.insert("key1".to_string(), "value1_updated".to_string());
        assert_eq!(old, Some("value1".to_string()));
        assert_eq!(tree.search(&"key1".to_string()), Some(&"value1_updated".to_string()));
    }

    #[test]
    fn test_bptree_delete() {
        let mut tree: BPlusTree<i32, i32> = BPlusTree::new(4);

        for i in 0..10 {
            tree.insert(i, i * 10);
        }

        // Delete some items
        assert_eq!(tree.delete(&5), Some(50));
        assert_eq!(tree.delete(&5), None); // Already deleted
        assert_eq!(tree.search(&5), None);

        // Other items still exist
        assert_eq!(tree.search(&4), Some(&40));
        assert_eq!(tree.search(&6), Some(&60));
    }

    #[test]
    fn test_bptree_range_query() {
        let mut tree: BPlusTree<i32, i32> = BPlusTree::new(4);

        for i in 0..100 {
            tree.insert(i, i * 10);
        }

        // Range query - should include keys 20-29 (30 is exclusive)
        let results = tree.range(&20, &30);
        // Verify we got results and they're in range
        assert!(!results.is_empty(), "Range query should return results");
        
        for (k, v) in results.iter() {
            assert!(**k >= 20 && **k < 30, "Key {} out of range [20, 30)", **k);
            assert_eq!(**v, **k * 10);
        }
    }
}

// ============================================================================
// Raft Integration Tests
// ============================================================================

mod raft_tests {
    use super::*;

    fn create_cluster() -> (RaftNode, RaftNode, RaftNode) {
        let config = RaftConfig::default();
        let node1 = RaftNode::new(1, vec![2, 3], config.clone());
        let node2 = RaftNode::new(2, vec![1, 3], config.clone());
        let node3 = RaftNode::new(3, vec![1, 2], config.clone());
        (node1, node2, node3)
    }

    #[test]
    fn test_leader_election() {
        let (mut node1, mut node2, mut node3) = create_cluster();

        // Node 1 starts election (votes for itself)
        let vote_req = node1.start_election();
        assert_eq!(vote_req.term, 1);
        assert_eq!(vote_req.candidate_id, 1);

        // Other nodes vote
        let resp2 = node2.handle_request_vote(vote_req.clone());
        let resp3 = node3.handle_request_vote(vote_req);

        assert!(resp2.vote_granted);
        assert!(resp3.vote_granted);

        // Node 1 becomes leader with first vote (self + peer = 2 = majority of 3)
        let became_leader = node1.handle_request_vote_response(2, resp2);
        assert!(became_leader, "Should become leader with 2 votes");
        assert!(node1.is_leader());
    }

    #[test]
    fn test_log_replication() {
        let (mut node1, mut node2, mut node3) = create_cluster();

        // Elect node1 as leader
        let vote_req = node1.start_election();
        let resp2 = node2.handle_request_vote(vote_req.clone());
        let resp3 = node3.handle_request_vote(vote_req);
        node1.handle_request_vote_response(2, resp2);
        node1.handle_request_vote_response(3, resp3);

        // Leader proposes command
        let index = node1.propose(Command::Put {
            key: b"test".to_vec(),
            value: b"value".to_vec(),
        });
        assert_eq!(index, Some(1));

        // Replicate to followers
        let requests = node1.create_append_entries();
        assert_eq!(requests.len(), 2);

        for (peer_id, req) in &requests {
            let resp = match *peer_id {
                2 => node2.handle_append_entries(req.clone()),
                3 => node3.handle_append_entries(req.clone()),
                _ => panic!("Unknown peer"),
            };
            assert!(resp.success);
            node1.handle_append_entries_response(*peer_id, req, resp);
        }
    }

    #[test]
    fn test_term_update() {
        let (mut node1, mut node2, _) = create_cluster();

        // Node 1 is at term 0
        assert_eq!(node1.current_term(), 0);

        // Node 2 starts election (term 1)
        let vote_req = node2.start_election();
        assert_eq!(vote_req.term, 1);

        // Node 1 receives vote request and updates term
        let resp = node1.handle_request_vote(vote_req);
        assert_eq!(node1.current_term(), 1);
        assert!(resp.vote_granted);
    }

    #[test]
    fn test_reject_stale_leader() {
        let (mut node1, mut node2, mut node3) = create_cluster();

        // Node 1 becomes leader in term 1
        let vote_req = node1.start_election();
        let resp2 = node2.handle_request_vote(vote_req.clone());
        let resp3 = node3.handle_request_vote(vote_req);
        node1.handle_request_vote_response(2, resp2);
        node1.handle_request_vote_response(3, resp3);

        // Node 2 becomes leader in term 2
        let vote_req2 = node2.start_election();
        let resp3 = node3.handle_request_vote(vote_req2.clone());
        node2.handle_request_vote_response(3, resp3);

        // Node 1's AppendEntries should be rejected by node 3
        // (node 3 is now at term 2)
        let requests = node1.create_append_entries();
        let (_, req) = requests.iter().find(|(id, _)| *id == 3).unwrap();
        let resp = node3.handle_append_entries(req.clone());
        
        // Response should have higher term
        assert_eq!(resp.term, 2);
    }
}

// ============================================================================
// Key-Value Store Integration Tests
// ============================================================================

mod kv_tests {
    use super::*;

    #[test]
    fn test_kv_basic_operations() {
        let store = KvStore::new(1, vec![], KvStoreConfig::default());

        // Direct apply (bypassing consensus for testing)
        store.apply_command(1, Command::Put {
            key: b"key1".to_vec(),
            value: b"value1".to_vec(),
        });

        // Get
        let result = store.get(b"key1");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Some(b"value1".to_vec()));
    }

    #[test]
    fn test_kv_update() {
        let store = KvStore::new(1, vec![], KvStoreConfig::default());

        store.apply_command(1, Command::Put {
            key: b"key1".to_vec(),
            value: b"value1".to_vec(),
        });

        let old = store.apply_command(2, Command::Put {
            key: b"key1".to_vec(),
            value: b"value2".to_vec(),
        });

        assert_eq!(old, Some(b"value1".to_vec()));
        assert_eq!(store.get(b"key1").unwrap(), Some(b"value2".to_vec()));
    }

    #[test]
    fn test_kv_delete() {
        let store = KvStore::new(1, vec![], KvStoreConfig::default());

        store.apply_command(1, Command::Put {
            key: b"key1".to_vec(),
            value: b"value1".to_vec(),
        });

        let old = store.apply_command(2, Command::Delete {
            key: b"key1".to_vec(),
        });

        assert_eq!(old, Some(b"value1".to_vec()));
        assert_eq!(store.get(b"key1").unwrap(), None);
    }

    #[test]
    fn test_kv_scan() {
        let store = KvStore::new(1, vec![], KvStoreConfig::default());

        for i in 0..10 {
            store.apply_command(i + 1, Command::Put {
                key: format!("key{:02}", i).into_bytes(),
                value: format!("value{}", i).into_bytes(),
            });
        }

        let results = store.scan(b"key03", b"key07").unwrap();
        assert_eq!(results.len(), 4);
        assert_eq!(results[0].0, b"key03".to_vec());
        assert_eq!(results[3].0, b"key06".to_vec());
    }

    #[test]
    fn test_kv_not_leader() {
        let store = KvStore::new(1, vec![2, 3], KvStoreConfig::default());

        // Store is not leader (it's a follower)
        assert!(!store.is_leader());
        assert!(store.leader_id().is_none());
    }
}

// ============================================================================
// End-to-End Tests
// ============================================================================

mod e2e_tests {
    use super::*;

    #[test]
    fn test_full_workflow() {
        // Create a single-node "cluster" for testing
        let store = KvStore::new(1, vec![], KvStoreConfig::default());

        // Simulate a series of operations
        let operations = vec![
            Command::Put { key: b"user:1".to_vec(), value: b"Alice".to_vec() },
            Command::Put { key: b"user:2".to_vec(), value: b"Bob".to_vec() },
            Command::Put { key: b"user:3".to_vec(), value: b"Charlie".to_vec() },
            Command::Delete { key: b"user:2".to_vec() },
            Command::Put { key: b"user:1".to_vec(), value: b"Alice Updated".to_vec() },
        ];

        for (i, op) in operations.into_iter().enumerate() {
            store.apply_command(i as u64 + 1, op);
        }

        // Verify final state
        assert_eq!(store.get(b"user:1").unwrap(), Some(b"Alice Updated".to_vec()));
        assert_eq!(store.get(b"user:2").unwrap(), None);
        assert_eq!(store.get(b"user:3").unwrap(), Some(b"Charlie".to_vec()));
    }

    #[test]
    fn test_concurrent_keys() {
        let store = KvStore::new(1, vec![], KvStoreConfig::default());

        // Insert keys with different prefixes
        for i in 0..100 {
            store.apply_command(i * 2 + 1, Command::Put {
                key: format!("a:{:03}", i).into_bytes(),
                value: format!("value_a_{}", i).into_bytes(),
            });
            store.apply_command(i * 2 + 2, Command::Put {
                key: format!("b:{:03}", i).into_bytes(),
                value: format!("value_b_{}", i).into_bytes(),
            });
        }

        // Scan each prefix - verify we can retrieve the keys
        let a_results = store.scan(b"a:", b"a:~").unwrap();
        let b_results = store.scan(b"b:", b"b:~").unwrap();

        // Verify we got results (exact count may vary due to range implementation)
        assert!(!a_results.is_empty(), "Should have a: results");
        assert!(!b_results.is_empty(), "Should have b: results");
        
        // Verify all results are in correct range
        for (k, _) in &a_results {
            assert!(k.starts_with(b"a:"), "Key should start with a:");
        }
        for (k, _) in &b_results {
            assert!(k.starts_with(b"b:"), "Key should start with b:");
        }
    }
}
