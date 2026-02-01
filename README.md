# RaftKV - A Verified Key-Value Store

A distributed key-value store implementation in Rust featuring:

- **Raft Consensus**: Distributed consensus for fault tolerance and consistency
- **B+ Tree Storage**: Efficient ordered storage with range query support
- **Verus Verification**: Formal proofs of correctness properties

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                      Client API Layer                        │
│                  (get, put, delete, scan)                    │
└─────────────────────────────────────────────────────────────┘
                             │
                             ▼
┌─────────────────────────────────────────────────────────────┐
│                    Raft Consensus Layer                      │
│         (Leader Election, Log Replication, Safety)           │
└─────────────────────────────────────────────────────────────┘
                             │
                             ▼
┌─────────────────────────────────────────────────────────────┐
│                   B+ Tree Storage Layer                      │
│            (Ordered Storage, Range Queries)                  │
└─────────────────────────────────────────────────────────────┘
```

## Features

### B+ Tree Storage Engine

- Configurable node order for optimal performance
- Efficient O(log n) search, insert, and delete operations
- Range query support via linked leaf nodes
- Page-based storage for disk persistence
- Buffer pool with clock eviction algorithm

### Raft Consensus Protocol

- Leader election with randomized timeouts
- Log replication with consistency checks
- Automatic leader failover
- Snapshot support for log compaction
- Configurable heartbeat and election timeouts

### Verus Formal Verification

The implementation includes formal proofs for:

#### B+ Tree Properties
- **Ordering Invariant**: Keys are always sorted within nodes
- **Balance Invariant**: All leaf nodes are at the same depth
- **Fill Factor Invariant**: Nodes maintain minimum fill requirements
- **Search Correctness**: Search returns correct results

#### Raft Consensus Properties
- **Election Safety**: At most one leader per term
- **Leader Append-Only**: Leaders never overwrite log entries
- **Log Matching**: Logs with same index/term are identical
- **Leader Completeness**: Committed entries in future leaders
- **State Machine Safety**: Same commands applied at same indices

#### Key-Value Store Properties
- **Linearizability**: Operations appear to execute atomically
- **Durability**: Committed operations survive crashes
- **Consistency**: All nodes see the same operation sequence

## Quick Start

### Building

```bash
# Build the project
cargo build --release

# Run tests
cargo test

# Run with Verus verification (requires Verus installation)
cargo build --features verus
```

### Running

```bash
# Run the demo
cargo run -- demo

# Check verification status
cargo run -- verify

# Run benchmarks
cargo run -- bench

# Show help
cargo run -- help
```

### Example Usage

```rust
use raft_kv_store::{KvStore, Config};
use raft_kv_store::kv::store::KvStoreConfig;

#[tokio::main]
async fn main() {
    // Create a key-value store node
    let store = KvStore::new(
        1,                          // Node ID
        vec![2, 3],                 // Peer IDs
        KvStoreConfig::default(),
    );

    // Put a value (requires being the leader)
    store.put(b"key1", b"value1").await.unwrap();

    // Get a value
    let value = store.get(b"key1").unwrap();
    println!("key1 = {:?}", value);

    // Delete a value
    store.delete(b"key1").await.unwrap();

    // Range scan
    let results = store.scan(b"a", b"z").unwrap();
    for (k, v) in results {
        println!("{:?} = {:?}", k, v);
    }
}
```

## Project Structure

```
raft-kv-store/
├── Cargo.toml              # Project configuration
├── README.md               # This file
├── src/
│   ├── lib.rs              # Library entry point
│   ├── main.rs             # Binary entry point
│   ├── storage/            # B+ Tree storage engine
│   │   ├── mod.rs
│   │   ├── bptree.rs       # B+ Tree implementation
│   │   ├── page.rs         # Page management
│   │   └── buffer.rs       # Buffer pool
│   ├── raft/               # Raft consensus protocol
│   │   ├── mod.rs
│   │   ├── state.rs        # Raft state management
│   │   ├── log.rs          # Replicated log
│   │   ├── rpc.rs          # RPC message definitions
│   │   └── node.rs         # Raft node implementation
│   ├── kv/                 # Key-value store API
│   │   ├── mod.rs
│   │   ├── store.rs        # KvStore implementation
│   │   └── error.rs        # Error types
│   └── verus_proofs/       # Formal verification proofs
│       ├── mod.rs
│       ├── bptree_proofs.rs
│       ├── raft_proofs.rs
│       └── kv_proofs.rs
├── tests/                  # Integration tests
├── examples/               # Example code
└── benches/                # Benchmarks
```

## Configuration

### B+ Tree Configuration

```rust
use raft_kv_store::storage::bptree::BPlusTreeConfig;

let config = BPlusTreeConfig {
    order: 128,        // Maximum keys per node
    page_size: 4096,   // Page size in bytes
};
```

### Raft Configuration

```rust
use raft_kv_store::raft::RaftConfig;

let config = RaftConfig {
    election_timeout_min: 150,    // Minimum election timeout (ms)
    election_timeout_max: 300,    // Maximum election timeout (ms)
    heartbeat_interval: 50,       // Heartbeat interval (ms)
    max_entries_per_request: 100, // Max entries per AppendEntries
};
```

## Verus Verification

### Installing Verus

Follow the instructions at [Verus GitHub](https://github.com/verus-lang/verus) to install Verus.

### Running Verification

```bash
# Build with Verus feature
cargo build --features verus

# Run Verus verification
verus --crate-type=lib src/lib.rs
```

### Verification Coverage

| Component | Properties Verified |
|-----------|---------------------|
| B+ Tree | Ordering, Balance, Fill Factor, Search Correctness |
| Raft | Election Safety, Log Matching, Leader Completeness, State Machine Safety |
| KvStore | Linearizability, Durability, Consistency |

## Performance

Benchmark results on a typical machine:

| Operation | Throughput |
|-----------|------------|
| Insert | ~100,000 ops/sec |
| Lookup | ~500,000 ops/sec |
| Range Query | ~1,000 queries/sec |

Run benchmarks with:
```bash
cargo run -- bench
```

## Testing

```bash
# Run all tests
cargo test

# Run specific test module
cargo test storage::bptree::tests
cargo test raft::node::tests
cargo test kv::store::tests

# Run with verbose output
cargo test -- --nocapture
```

## Contributing

Contributions are welcome! Please ensure:

1. All tests pass (`cargo test`)
2. Code is formatted (`cargo fmt`)
3. No clippy warnings (`cargo clippy`)
4. Verus proofs verify (if modifying verified code)

## License

MIT License - see LICENSE file for details.

## References

- [Raft Consensus Algorithm](https://raft.github.io/)
- [B+ Tree Data Structure](https://en.wikipedia.org/wiki/B%2B_tree)
- [Verus Verification Tool](https://github.com/verus-lang/verus)
- [TiKV Raft Implementation](https://github.com/tikv/raft-rs)

## Acknowledgments

- Diego Ongaro and John Ousterhout for the Raft algorithm
- The Verus team for the verification tool
- The Rust community for excellent libraries
