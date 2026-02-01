//! Buffer Pool for Page Caching
//!
//! This module provides a buffer pool that caches frequently accessed pages
//! in memory to reduce disk I/O operations.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, RwLock};
use super::page::{Page, PageId, PageManager, PageType, INVALID_PAGE_ID};
use std::io;

/// Buffer pool configuration
#[derive(Debug, Clone)]
pub struct BufferPoolConfig {
    /// Maximum number of pages to keep in memory
    pub pool_size: usize,
    /// Whether to use LRU eviction policy
    pub use_lru: bool,
}

impl Default for BufferPoolConfig {
    fn default() -> Self {
        Self {
            pool_size: 1024,  // 4MB with 4KB pages
            use_lru: true,
        }
    }
}

/// Frame in the buffer pool containing a page
struct BufferFrame {
    /// The cached page
    page: Page,
    /// Pin count (number of active users)
    pin_count: usize,
    /// Reference bit for clock algorithm
    reference_bit: bool,
}

/// Buffer pool manager
/// 
/// # Verus Specification
/// ```verus
/// // spec fn buffer_pool_invariant(bp: &BufferPool) -> bool {
/// //     bp.frames.len() <= bp.config.pool_size &&
/// //     forall|id: PageId| bp.page_table.contains_key(id) ==> 
/// //         bp.frames[bp.page_table[id]].page.header.page_id == id
/// // }
/// ```
pub struct BufferPool {
    /// Configuration
    config: BufferPoolConfig,
    /// Page manager for disk I/O
    page_manager: Arc<RwLock<PageManager>>,
    /// Mapping from page ID to frame index
    page_table: HashMap<PageId, usize>,
    /// Buffer frames
    frames: Vec<BufferFrame>,
    /// Free frame list
    free_list: VecDeque<usize>,
    /// Clock hand for eviction
    clock_hand: usize,
}

impl BufferPool {
    /// Create a new buffer pool
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures result.frames.len() == 0
    /// // ensures result.page_table.is_empty()
    /// ```
    pub fn new(page_manager: Arc<RwLock<PageManager>>, config: BufferPoolConfig) -> Self {
        let free_list: VecDeque<usize> = (0..config.pool_size).collect();
        
        Self {
            config,
            page_manager,
            page_table: HashMap::new(),
            frames: Vec::new(),
            free_list,
            clock_hand: 0,
        }
    }

    /// Fetch a page from the buffer pool
    /// 
    /// If the page is not in the pool, it will be read from disk.
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures result.is_ok() ==> 
    /// //     self.page_table.contains_key(page_id) &&
    /// //     self.frames[self.page_table[page_id]].pin_count > 0
    /// ```
    pub fn fetch_page(&mut self, page_id: PageId) -> io::Result<&Page> {
        // Check if page is already in buffer
        if let Some(&frame_idx) = self.page_table.get(&page_id) {
            self.frames[frame_idx].pin_count += 1;
            self.frames[frame_idx].reference_bit = true;
            return Ok(&self.frames[frame_idx].page);
        }

        // Need to load from disk
        let frame_idx = self.get_free_frame()?;
        
        let page = {
            let mut pm = self.page_manager.write().unwrap();
            pm.read(page_id)?
        };

        if frame_idx >= self.frames.len() {
            self.frames.push(BufferFrame {
                page,
                pin_count: 1,
                reference_bit: true,
            });
        } else {
            self.frames[frame_idx] = BufferFrame {
                page,
                pin_count: 1,
                reference_bit: true,
            };
        }

        self.page_table.insert(page_id, frame_idx);
        Ok(&self.frames[frame_idx].page)
    }

    /// Get a mutable reference to a page
    pub fn fetch_page_mut(&mut self, page_id: PageId) -> io::Result<&mut Page> {
        // Check if page is already in buffer
        if let Some(&frame_idx) = self.page_table.get(&page_id) {
            self.frames[frame_idx].pin_count += 1;
            self.frames[frame_idx].reference_bit = true;
            self.frames[frame_idx].page.mark_dirty();
            return Ok(&mut self.frames[frame_idx].page);
        }

        // Need to load from disk
        let frame_idx = self.get_free_frame()?;
        
        let page = {
            let mut pm = self.page_manager.write().unwrap();
            pm.read(page_id)?
        };

        if frame_idx >= self.frames.len() {
            self.frames.push(BufferFrame {
                page,
                pin_count: 1,
                reference_bit: true,
            });
        } else {
            self.frames[frame_idx] = BufferFrame {
                page,
                pin_count: 1,
                reference_bit: true,
            };
        }

        self.page_table.insert(page_id, frame_idx);
        self.frames[frame_idx].page.mark_dirty();
        Ok(&mut self.frames[frame_idx].page)
    }

    /// Allocate a new page
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures result.is_ok() ==> 
    /// //     self.page_table.contains_key(result.unwrap().header.page_id)
    /// ```
    pub fn new_page(&mut self, page_type: PageType) -> io::Result<&mut Page> {
        let frame_idx = self.get_free_frame()?;
        
        let page = {
            let mut pm = self.page_manager.write().unwrap();
            pm.allocate(page_type)
        };

        let page_id = page.header.page_id;

        if frame_idx >= self.frames.len() {
            self.frames.push(BufferFrame {
                page,
                pin_count: 1,
                reference_bit: true,
            });
        } else {
            self.frames[frame_idx] = BufferFrame {
                page,
                pin_count: 1,
                reference_bit: true,
            };
        }

        self.page_table.insert(page_id, frame_idx);
        Ok(&mut self.frames[frame_idx].page)
    }

    /// Unpin a page (decrease reference count)
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires self.page_table.contains_key(page_id)
    /// // requires self.frames[self.page_table[page_id]].pin_count > 0
    /// ```
    pub fn unpin_page(&mut self, page_id: PageId, is_dirty: bool) {
        if let Some(&frame_idx) = self.page_table.get(&page_id) {
            if self.frames[frame_idx].pin_count > 0 {
                self.frames[frame_idx].pin_count -= 1;
            }
            if is_dirty {
                self.frames[frame_idx].page.mark_dirty();
            }
        }
    }

    /// Flush a specific page to disk
    pub fn flush_page(&mut self, page_id: PageId) -> io::Result<()> {
        if let Some(&frame_idx) = self.page_table.get(&page_id) {
            if self.frames[frame_idx].page.dirty {
                let mut pm = self.page_manager.write().unwrap();
                pm.write(&mut self.frames[frame_idx].page)?;
            }
        }
        Ok(())
    }

    /// Flush all dirty pages to disk
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures forall|i: int| 0 <= i < self.frames.len() ==> 
    /// //     !self.frames[i].page.dirty
    /// ```
    pub fn flush_all(&mut self) -> io::Result<()> {
        let mut pm = self.page_manager.write().unwrap();
        for frame in &mut self.frames {
            if frame.page.dirty {
                pm.write(&mut frame.page)?;
            }
        }
        pm.sync()?;
        Ok(())
    }

    /// Delete a page
    pub fn delete_page(&mut self, page_id: PageId) -> io::Result<()> {
        if let Some(frame_idx) = self.page_table.remove(&page_id) {
            if self.frames[frame_idx].pin_count > 0 {
                // Put it back, can't delete pinned page
                self.page_table.insert(page_id, frame_idx);
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    "Cannot delete pinned page",
                ));
            }
            self.free_list.push_back(frame_idx);
            
            let mut pm = self.page_manager.write().unwrap();
            pm.free(page_id);
        }
        Ok(())
    }

    /// Get a free frame using clock algorithm
    fn get_free_frame(&mut self) -> io::Result<usize> {
        // First check free list
        if let Some(frame_idx) = self.free_list.pop_front() {
            return Ok(frame_idx);
        }

        // Need to evict a page using clock algorithm
        let num_frames = self.frames.len();
        if num_frames == 0 {
            return Ok(0);
        }

        let mut iterations = 0;
        loop {
            let frame = &mut self.frames[self.clock_hand];
            
            if frame.pin_count == 0 {
                if frame.reference_bit {
                    frame.reference_bit = false;
                } else {
                    // Found victim
                    let victim_page_id = frame.page.header.page_id;
                    
                    // Flush if dirty
                    if frame.page.dirty {
                        let mut pm = self.page_manager.write().unwrap();
                        pm.write(&mut frame.page)?;
                    }
                    
                    self.page_table.remove(&victim_page_id);
                    let frame_idx = self.clock_hand;
                    self.clock_hand = (self.clock_hand + 1) % num_frames;
                    return Ok(frame_idx);
                }
            }

            self.clock_hand = (self.clock_hand + 1) % num_frames;
            iterations += 1;

            if iterations > num_frames * 2 {
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    "All pages are pinned, cannot evict",
                ));
            }
        }
    }

    /// Get buffer pool statistics
    pub fn stats(&self) -> BufferPoolStats {
        let mut pinned_count = 0;
        let mut dirty_count = 0;
        
        for frame in &self.frames {
            if frame.pin_count > 0 {
                pinned_count += 1;
            }
            if frame.page.dirty {
                dirty_count += 1;
            }
        }

        BufferPoolStats {
            total_frames: self.frames.len(),
            used_frames: self.frames.len() - self.free_list.len(),
            pinned_frames: pinned_count,
            dirty_frames: dirty_count,
        }
    }
}

/// Statistics about the buffer pool
#[derive(Debug, Clone)]
pub struct BufferPoolStats {
    pub total_frames: usize,
    pub used_frames: usize,
    pub pinned_frames: usize,
    pub dirty_frames: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use super::super::page::DEFAULT_PAGE_SIZE;

    #[test]
    fn test_buffer_pool_basic() -> io::Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("test.db");
        
        let pm = Arc::new(RwLock::new(PageManager::open(&path, DEFAULT_PAGE_SIZE)?));
        let config = BufferPoolConfig {
            pool_size: 10,
            use_lru: true,
        };
        let mut bp = BufferPool::new(pm, config);

        // Allocate a new page
        let page = bp.new_page(PageType::Leaf)?;
        let page_id = page.header.page_id;

        // Unpin and flush
        bp.unpin_page(page_id, true);
        bp.flush_page(page_id)?;

        // Fetch it back
        let page = bp.fetch_page(page_id)?;
        assert_eq!(page.header.page_id, page_id);

        Ok(())
    }

    #[test]
    fn test_buffer_pool_eviction() -> io::Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("test.db");
        
        let pm = Arc::new(RwLock::new(PageManager::open(&path, DEFAULT_PAGE_SIZE)?));
        let config = BufferPoolConfig {
            pool_size: 3,
            use_lru: true,
        };
        let mut bp = BufferPool::new(pm, config);

        // Allocate more pages than pool size
        let mut page_ids = Vec::new();
        for _ in 0..5 {
            let page = bp.new_page(PageType::Leaf)?;
            let page_id = page.header.page_id;
            page_ids.push(page_id);
            bp.unpin_page(page_id, false);
        }

        // All pages should still be accessible
        for &page_id in &page_ids {
            let page = bp.fetch_page(page_id)?;
            assert_eq!(page.header.page_id, page_id);
            bp.unpin_page(page_id, false);
        }

        Ok(())
    }
}
