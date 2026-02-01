//! Basic Usage Example
//!
//! This example demonstrates the basic operations of the RaftKV key-value store.

use raft_kv_store::kv::store::{KvStore, KvStoreConfig};
use raft_kv_store::raft::log::Command;

fn main() {
    println!("=== RaftKV Basic Usage Example ===\n");

    // Create a single-node store for demonstration
    // In production, you would have multiple nodes with peer IDs
    let config = KvStoreConfig::default();
    let store = KvStore::new(1, vec![], config);

    println!("Created key-value store (node_id: {})\n", store.node_id());

    // Note: In a real distributed setup, operations would go through Raft consensus.
    // For this demo, we directly apply commands to show the storage functionality.

    // === Put Operations ===
    println!("--- Put Operations ---");
    
    // Store some user data
    store.apply_command(1, Command::Put {
        key: b"user:1:name".to_vec(),
        value: b"Alice".to_vec(),
    });
    println!("Put user:1:name = Alice");

    store.apply_command(2, Command::Put {
        key: b"user:1:email".to_vec(),
        value: b"alice@example.com".to_vec(),
    });
    println!("Put user:1:email = alice@example.com");

    store.apply_command(3, Command::Put {
        key: b"user:2:name".to_vec(),
        value: b"Bob".to_vec(),
    });
    println!("Put user:2:name = Bob");

    store.apply_command(4, Command::Put {
        key: b"user:2:email".to_vec(),
        value: b"bob@example.com".to_vec(),
    });
    println!("Put user:2:email = bob@example.com");

    // === Get Operations ===
    println!("\n--- Get Operations ---");

    match store.get(b"user:1:name") {
        Ok(Some(value)) => {
            println!("Get user:1:name = {}", String::from_utf8_lossy(&value));
        }
        Ok(None) => println!("Get user:1:name = <not found>"),
        Err(e) => println!("Error: {:?}", e),
    }

    match store.get(b"user:1:email") {
        Ok(Some(value)) => {
            println!("Get user:1:email = {}", String::from_utf8_lossy(&value));
        }
        Ok(None) => println!("Get user:1:email = <not found>"),
        Err(e) => println!("Error: {:?}", e),
    }

    // Non-existent key
    match store.get(b"user:999:name") {
        Ok(Some(value)) => {
            println!("Get user:999:name = {}", String::from_utf8_lossy(&value));
        }
        Ok(None) => println!("Get user:999:name = <not found>"),
        Err(e) => println!("Error: {:?}", e),
    }

    // === Update Operations ===
    println!("\n--- Update Operations ---");

    // Update Alice's email
    let old_value = store.apply_command(5, Command::Put {
        key: b"user:1:email".to_vec(),
        value: b"alice.new@example.com".to_vec(),
    });
    
    if let Some(old) = old_value {
        println!(
            "Updated user:1:email: {} -> alice.new@example.com",
            String::from_utf8_lossy(&old)
        );
    }

    // Verify the update
    match store.get(b"user:1:email") {
        Ok(Some(value)) => {
            println!("Verified user:1:email = {}", String::from_utf8_lossy(&value));
        }
        _ => println!("Verification failed"),
    }

    // === Delete Operations ===
    println!("\n--- Delete Operations ---");

    let deleted = store.apply_command(6, Command::Delete {
        key: b"user:2:email".to_vec(),
    });

    if let Some(old) = deleted {
        println!("Deleted user:2:email (was: {})", String::from_utf8_lossy(&old));
    }

    // Verify deletion
    match store.get(b"user:2:email") {
        Ok(None) => println!("Verified user:2:email is deleted"),
        _ => println!("Deletion verification failed"),
    }

    // === Range Scan Operations ===
    println!("\n--- Range Scan Operations ---");

    // Add more data for scanning
    for i in 0..5 {
        store.apply_command(7 + i as u64, Command::Put {
            key: format!("product:{:03}", i).into_bytes(),
            value: format!("Product {}", i).into_bytes(),
        });
    }

    println!("Added products 0-4");

    // Scan all products
    println!("\nScanning products (product:001 to product:004):");
    match store.scan(b"product:001", b"product:004") {
        Ok(results) => {
            for (key, value) in results {
                println!(
                    "  {} = {}",
                    String::from_utf8_lossy(&key),
                    String::from_utf8_lossy(&value)
                );
            }
        }
        Err(e) => println!("Scan error: {:?}", e),
    }

    // Scan all user data
    println!("\nScanning all user data:");
    match store.scan(b"user:", b"user:~") {
        Ok(results) => {
            for (key, value) in results {
                println!(
                    "  {} = {}",
                    String::from_utf8_lossy(&key),
                    String::from_utf8_lossy(&value)
                );
            }
        }
        Err(e) => println!("Scan error: {:?}", e),
    }

    // === Store Statistics ===
    println!("\n--- Store Statistics ---");
    println!("{}", store.debug_state());

    println!("\n=== Example Complete ===");
}
