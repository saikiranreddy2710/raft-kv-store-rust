//! Cluster Demo Example
//!
//! This example demonstrates a simulated 3-node Raft cluster.
//! It shows leader election, log replication, and consensus.

use raft_kv_store::raft::{RaftNode, RaftConfig};
use raft_kv_store::raft::node::RaftAction;
use raft_kv_store::raft::log::Command;
use raft_kv_store::raft::rpc::*;

fn main() {
    println!("=== RaftKV Cluster Demo ===\n");

    // Create a 3-node cluster
    let config = RaftConfig {
        election_timeout_min: 150,
        election_timeout_max: 300,
        heartbeat_interval: 50,
        max_entries_per_request: 100,
    };

    let mut node1 = RaftNode::new(1, vec![2, 3], config.clone());
    let mut node2 = RaftNode::new(2, vec![1, 3], config.clone());
    let mut node3 = RaftNode::new(3, vec![1, 2], config.clone());

    println!("Created 3-node cluster");
    println!("  Node 1: {}", node1.debug_state());
    println!("  Node 2: {}", node2.debug_state());
    println!("  Node 3: {}", node3.debug_state());

    // === Leader Election ===
    println!("\n--- Leader Election ---\n");

    // Node 1 starts an election
    println!("Node 1 starts election...");
    let vote_request = node1.start_election();
    println!("  RequestVote: term={}, candidate={}", 
        vote_request.term, vote_request.candidate_id);

    // Node 2 and Node 3 vote
    let vote_response2 = node2.handle_request_vote(vote_request.clone());
    println!("  Node 2 response: vote_granted={}", vote_response2.vote_granted);

    let vote_response3 = node3.handle_request_vote(vote_request.clone());
    println!("  Node 3 response: vote_granted={}", vote_response3.vote_granted);

    // Node 1 processes votes
    node1.handle_request_vote_response(2, vote_response2);
    let became_leader = node1.handle_request_vote_response(3, vote_response3);

    if became_leader {
        println!("\nNode 1 became leader!");
    }

    println!("\nCluster state after election:");
    println!("  Node 1: {}", node1.debug_state());
    println!("  Node 2: {}", node2.debug_state());
    println!("  Node 3: {}", node3.debug_state());

    // === Log Replication ===
    println!("\n--- Log Replication ---\n");

    // Leader proposes commands
    println!("Leader proposes commands...");
    
    let idx1 = node1.propose(Command::Put {
        key: b"key1".to_vec(),
        value: b"value1".to_vec(),
    }).unwrap();
    println!("  Proposed Put(key1, value1) at index {}", idx1);

    let idx2 = node1.propose(Command::Put {
        key: b"key2".to_vec(),
        value: b"value2".to_vec(),
    }).unwrap();
    println!("  Proposed Put(key2, value2) at index {}", idx2);

    // Leader sends AppendEntries to followers
    println!("\nLeader sends AppendEntries...");
    let append_requests = node1.create_append_entries();
    
    for (peer_id, req) in &append_requests {
        println!("  To Node {}: {} entries, prev_log_index={}", 
            peer_id, req.entries.len(), req.prev_log_index);
    }

    // Followers process AppendEntries
    println!("\nFollowers process AppendEntries...");
    
    let (_, req_to_2) = append_requests.iter().find(|(id, _)| *id == 2).unwrap();
    let response2 = node2.handle_append_entries(req_to_2.clone());
    println!("  Node 2 response: success={}, match_index={}", 
        response2.success, response2.match_index);

    let (_, req_to_3) = append_requests.iter().find(|(id, _)| *id == 3).unwrap();
    let response3 = node3.handle_append_entries(req_to_3.clone());
    println!("  Node 3 response: success={}, match_index={}", 
        response3.success, response3.match_index);

    // Leader processes responses
    node1.handle_append_entries_response(2, req_to_2, response2);
    node1.handle_append_entries_response(3, req_to_3, response3);

    println!("\nCluster state after replication:");
    println!("  Node 1: {}", node1.debug_state());
    println!("  Node 2: {}", node2.debug_state());
    println!("  Node 3: {}", node3.debug_state());

    // === Heartbeats ===
    println!("\n--- Heartbeats ---\n");

    // Leader sends heartbeat
    println!("Leader sends heartbeat...");
    let heartbeat_requests = node1.create_append_entries();
    
    for (peer_id, req) in &heartbeat_requests {
        if req.is_heartbeat() {
            println!("  Heartbeat to Node {}: leader_commit={}", 
                peer_id, req.leader_commit);
        }
    }

    // === Simulating Failure ===
    println!("\n--- Simulating Node Failure ---\n");

    // Simulate Node 1 (leader) failing
    println!("Node 1 (leader) fails...");
    println!("Node 2 election timeout elapses...");

    // Node 2 starts election
    let vote_request2 = node2.start_election();
    println!("Node 2 starts election: term={}", vote_request2.term);

    // Node 3 votes for Node 2
    let vote_response3 = node3.handle_request_vote(vote_request2.clone());
    println!("  Node 3 votes: {}", vote_response3.vote_granted);

    // Node 2 becomes leader with just Node 3's vote (2 out of 3 = majority)
    let became_leader = node2.handle_request_vote_response(3, vote_response3);
    
    if became_leader {
        println!("\nNode 2 became new leader!");
    }

    println!("\nCluster state after failover:");
    println!("  Node 2: {}", node2.debug_state());
    println!("  Node 3: {}", node3.debug_state());

    // === New Leader Continues ===
    println!("\n--- New Leader Continues Operations ---\n");

    // New leader proposes command
    let idx3 = node2.propose(Command::Put {
        key: b"key3".to_vec(),
        value: b"value3".to_vec(),
    }).unwrap();
    println!("New leader proposes Put(key3, value3) at index {}", idx3);

    // Replicate to Node 3
    let append_requests = node2.create_append_entries();
    let (_, req_to_3) = append_requests.iter().find(|(id, _)| *id == 3).unwrap();
    let response3 = node3.handle_append_entries(req_to_3.clone());
    node2.handle_append_entries_response(3, req_to_3, response3);

    println!("\nFinal cluster state:");
    println!("  Node 2: {}", node2.debug_state());
    println!("  Node 3: {}", node3.debug_state());

    // === Summary ===
    println!("\n--- Summary ---");
    println!("✓ Leader election completed successfully");
    println!("✓ Log replication to followers");
    println!("✓ Heartbeat mechanism");
    println!("✓ Leader failover and re-election");
    println!("✓ New leader continues operations");

    println!("\n=== Cluster Demo Complete ===");
}
