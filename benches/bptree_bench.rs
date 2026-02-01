//! B+ Tree Benchmarks

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use raft_kv_store::storage::bptree::BPlusTree;

fn bench_insert(c: &mut Criterion) {
    let mut group = c.benchmark_group("bptree_insert");
    
    for size in [100, 1000, 10000].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            b.iter(|| {
                let mut tree: BPlusTree<i32, i32> = BPlusTree::new(128);
                for i in 0..size {
                    tree.insert(black_box(i), black_box(i * 10));
                }
            });
        });
    }
    
    group.finish();
}

fn bench_search(c: &mut Criterion) {
    let mut group = c.benchmark_group("bptree_search");
    
    for size in [100, 1000, 10000].iter() {
        // Pre-populate tree
        let mut tree: BPlusTree<i32, i32> = BPlusTree::new(128);
        for i in 0..*size {
            tree.insert(i, i * 10);
        }
        
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            b.iter(|| {
                for i in 0..size {
                    black_box(tree.search(&i));
                }
            });
        });
    }
    
    group.finish();
}

fn bench_range(c: &mut Criterion) {
    let mut group = c.benchmark_group("bptree_range");
    
    // Pre-populate tree
    let mut tree: BPlusTree<i32, i32> = BPlusTree::new(128);
    for i in 0..10000 {
        tree.insert(i, i * 10);
    }
    
    for range_size in [10, 100, 1000].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(range_size), range_size, |b, &range_size| {
            b.iter(|| {
                black_box(tree.range(&0, &range_size));
            });
        });
    }
    
    group.finish();
}

fn bench_delete(c: &mut Criterion) {
    let mut group = c.benchmark_group("bptree_delete");
    
    for size in [100, 1000, 10000].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            b.iter_batched(
                || {
                    let mut tree: BPlusTree<i32, i32> = BPlusTree::new(128);
                    for i in 0..size {
                        tree.insert(i, i * 10);
                    }
                    tree
                },
                |mut tree| {
                    for i in 0..size {
                        black_box(tree.delete(&i));
                    }
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }
    
    group.finish();
}

criterion_group!(benches, bench_insert, bench_search, bench_range, bench_delete);
criterion_main!(benches);
