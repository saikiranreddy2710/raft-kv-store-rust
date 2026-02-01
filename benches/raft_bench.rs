//! Raft Benchmarks

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use raft_kv_store::raft::{RaftNode, RaftConfig};
use raft_kv_store::raft::log::Command;

fn bench_propose(c: &mut Criterion) {
    let mut group = c.benchmark_group("raft_propose");
    
    for batch_size in [10, 100, 1000].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(batch_size), batch_size, |b, &batch_size| {
            b.iter_batched(
                || {
                    let config = RaftConfig::default();
                    let mut node = RaftNode::new(1, vec![2, 3], config);
                    
                    // Make node leader
                    let vote_req = node.start_election();
                    let mut node2 = RaftNode::new(2, vec![1, 3], RaftConfig::default());
                    let mut node3 = RaftNode::new(3, vec![1, 2], RaftConfig::default());
                    let resp2 = node2.handle_request_vote(vote_req.clone());
                    let resp3 = node3.handle_request_vote(vote_req);
                    node.handle_request_vote_response(2, resp2);
                    node.handle_request_vote_response(3, resp3);
                    
                    node
                },
                |mut node| {
                    for i in 0..batch_size {
                        black_box(node.propose(Command::Put {
                            key: format!("key{}", i).into_bytes(),
                            value: format!("value{}", i).into_bytes(),
                        }));
                    }
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }
    
    group.finish();
}

fn bench_append_entries(c: &mut Criterion) {
    let mut group = c.benchmark_group("raft_append_entries");
    
    for entry_count in [1, 10, 100].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(entry_count), entry_count, |b, &entry_count| {
            b.iter_batched(
                || {
                    let config = RaftConfig::default();
                    let mut leader = RaftNode::new(1, vec![2, 3], config.clone());
                    let follower = RaftNode::new(2, vec![1, 3], config);
                    
                    // Make leader
                    let vote_req = leader.start_election();
                    let mut node2 = RaftNode::new(2, vec![1, 3], RaftConfig::default());
                    let mut node3 = RaftNode::new(3, vec![1, 2], RaftConfig::default());
                    let resp2 = node2.handle_request_vote(vote_req.clone());
                    let resp3 = node3.handle_request_vote(vote_req);
                    leader.handle_request_vote_response(2, resp2);
                    leader.handle_request_vote_response(3, resp3);
                    
                    // Add entries
                    for i in 0..entry_count {
                        leader.propose(Command::Put {
                            key: format!("key{}", i).into_bytes(),
                            value: format!("value{}", i).into_bytes(),
                        });
                    }
                    
                    let requests = leader.create_append_entries();
                    let (_, req) = requests.into_iter().find(|(id, _)| *id == 2).unwrap();
                    
                    (follower, req)
                },
                |(mut follower, req)| {
                    black_box(follower.handle_append_entries(req));
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }
    
    group.finish();
}

fn bench_election(c: &mut Criterion) {
    c.bench_function("raft_election", |b| {
        b.iter_batched(
            || {
                let config = RaftConfig::default();
                let node1 = RaftNode::new(1, vec![2, 3], config.clone());
                let node2 = RaftNode::new(2, vec![1, 3], config.clone());
                let node3 = RaftNode::new(3, vec![1, 2], config);
                (node1, node2, node3)
            },
            |(mut node1, mut node2, mut node3)| {
                let vote_req = node1.start_election();
                let resp2 = node2.handle_request_vote(vote_req.clone());
                let resp3 = node3.handle_request_vote(vote_req);
                node1.handle_request_vote_response(2, resp2);
                black_box(node1.handle_request_vote_response(3, resp3));
            },
            criterion::BatchSize::SmallInput,
        );
    });
}

criterion_group!(benches, bench_propose, bench_append_entries, bench_election);
criterion_main!(benches);
