//! RaftKV - A Verified Key-Value Store
//!
//! This binary provides a command-line interface for running a RaftKV node.

use std::env;
use raft_kv_store::{KvStore, Config};
use raft_kv_store::kv::store::KvStoreConfig;
use raft_kv_store::raft::log::Command;

fn print_usage() {
    println!("RaftKV - A Verified Key-Value Store");
    println!();
    println!("Usage:");
    println!("  raft-kv-store demo           Run a demo of the key-value store");
    println!("  raft-kv-store verify         Print verification status");
    println!("  raft-kv-store bench          Run benchmarks");
    println!("  raft-kv-store help           Show this help message");
    println!();
    println!("For more information, see the README.md file.");
}

fn run_demo() {
    println!("=== RaftKV Demo ===\n");
    
    // Create a single-node store for demo purposes
    let store = KvStore::new(1, vec![], KvStoreConfig::default());
    
    println!("Created key-value store (node_id: {})", store.node_id());
    println!();
    
    // Demonstrate direct storage operations (bypassing consensus for demo)
    println!("--- Direct Storage Operations (Demo Mode) ---\n");
    
    // Put operations
    println!("Putting key-value pairs...");
    store.apply_command(1, Command::Put {
        key: b"name".to_vec(),
        value: b"RaftKV".to_vec(),
    });
    store.apply_command(2, Command::Put {
        key: b"version".to_vec(),
        value: b"0.1.0".to_vec(),
    });
    store.apply_command(3, Command::Put {
        key: b"language".to_vec(),
        value: b"Rust".to_vec(),
    });
    
    // Get operations
    println!("\nReading values...");
    if let Ok(Some(value)) = store.get(b"name") {
        println!("  name = {}", String::from_utf8_lossy(&value));
    }
    if let Ok(Some(value)) = store.get(b"version") {
        println!("  version = {}", String::from_utf8_lossy(&value));
    }
    if let Ok(Some(value)) = store.get(b"language") {
        println!("  language = {}", String::from_utf8_lossy(&value));
    }
    
    // Non-existent key
    if let Ok(None) = store.get(b"nonexistent") {
        println!("  nonexistent = <not found>");
    }
    
    // Update operation
    println!("\nUpdating version...");
    store.apply_command(4, Command::Put {
        key: b"version".to_vec(),
        value: b"0.2.0".to_vec(),
    });
    if let Ok(Some(value)) = store.get(b"version") {
        println!("  version = {}", String::from_utf8_lossy(&value));
    }
    
    // Delete operation
    println!("\nDeleting language...");
    store.apply_command(5, Command::Delete {
        key: b"language".to_vec(),
    });
    if let Ok(None) = store.get(b"language") {
        println!("  language = <deleted>");
    }
    
    // Range scan
    println!("\nAdding more keys for range scan...");
    for i in 0..5 {
        store.apply_command(6 + i as u64, Command::Put {
            key: format!("key{:02}", i).into_bytes(),
            value: format!("value{}", i).into_bytes(),
        });
    }
    
    println!("\nRange scan (key01 to key04):");
    if let Ok(results) = store.scan(b"key01", b"key04") {
        for (k, v) in results {
            println!("  {} = {}", 
                String::from_utf8_lossy(&k),
                String::from_utf8_lossy(&v));
        }
    }
    
    println!("\n--- Store State ---");
    println!("{}", store.debug_state());
    
    println!("\n=== Demo Complete ===");
}

fn print_verification_status() {
    println!("=== RaftKV Verification Status ===\n");
    
    #[cfg(feature = "verus")]
    {
        println!("Verus verification is ENABLED");
        println!("Run `verus` to check proofs.");
    }
    
    #[cfg(not(feature = "verus"))]
    {
        println!("Verus verification is DISABLED");
        println!("To enable, compile with: cargo build --features verus");
        println!();
        raft_kv_store::verus_proofs::print_verification_summary();
    }
}

fn run_benchmarks() {
    println!("=== RaftKV Benchmarks ===\n");
    
    use std::time::Instant;
    
    let store = KvStore::new(1, vec![], KvStoreConfig::default());
    
    // Benchmark insertions
    let n = 10000;
    println!("Benchmarking {} insertions...", n);
    let start = Instant::now();
    for i in 0..n {
        store.apply_command(i as u64 + 1, Command::Put {
            key: format!("bench_key_{:08}", i).into_bytes(),
            value: format!("bench_value_{}", i).into_bytes(),
        });
    }
    let insert_duration = start.elapsed();
    println!("  Total time: {:?}", insert_duration);
    println!("  Ops/sec: {:.0}", n as f64 / insert_duration.as_secs_f64());
    
    // Benchmark lookups
    println!("\nBenchmarking {} lookups...", n);
    let start = Instant::now();
    for i in 0..n {
        let _ = store.get(format!("bench_key_{:08}", i).as_bytes());
    }
    let lookup_duration = start.elapsed();
    println!("  Total time: {:?}", lookup_duration);
    println!("  Ops/sec: {:.0}", n as f64 / lookup_duration.as_secs_f64());
    
    // Benchmark range queries
    println!("\nBenchmarking 100 range queries (100 keys each)...");
    let start = Instant::now();
    for i in 0..100 {
        let start_key = format!("bench_key_{:08}", i * 100);
        let end_key = format!("bench_key_{:08}", (i + 1) * 100);
        let _ = store.scan(start_key.as_bytes(), end_key.as_bytes());
    }
    let range_duration = start.elapsed();
    println!("  Total time: {:?}", range_duration);
    println!("  Queries/sec: {:.0}", 100.0 / range_duration.as_secs_f64());
    
    println!("\n=== Benchmarks Complete ===");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    
    if args.len() < 2 {
        print_usage();
        return;
    }
    
    match args[1].as_str() {
        "demo" => run_demo(),
        "verify" => print_verification_status(),
        "bench" => run_benchmarks(),
        "help" | "--help" | "-h" => print_usage(),
        _ => {
            eprintln!("Unknown command: {}", args[1]);
            print_usage();
            std::process::exit(1);
        }
    }
}
