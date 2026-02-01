//! Page Management for B+ Tree Storage
//!
//! This module provides disk page management for persistent B+ tree storage.
//! Pages are fixed-size blocks that can be read from and written to disk.

use std::io::{self, Read, Write, Seek, SeekFrom};
use std::fs::File;
use std::path::Path;
use serde::{Serialize, Deserialize};

/// Default page size (4KB)
pub const DEFAULT_PAGE_SIZE: usize = 4096;

/// Page identifier
pub type PageId = u64;

/// Special page ID indicating no page
pub const INVALID_PAGE_ID: PageId = u64::MAX;

/// Page header stored at the beginning of each page
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageHeader {
    /// Unique identifier for this page
    pub page_id: PageId,
    /// Type of page (leaf, internal, overflow)
    pub page_type: PageType,
    /// Number of entries in this page
    pub entry_count: u16,
    /// Free space offset within the page
    pub free_space_offset: u16,
    /// Checksum for data integrity
    pub checksum: u32,
}

/// Types of pages in the B+ tree
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageType {
    /// Internal node page
    Internal = 1,
    /// Leaf node page
    Leaf = 2,
    /// Overflow page for large values
    Overflow = 3,
    /// Free page (available for allocation)
    Free = 4,
}

/// A page in the B+ tree storage
/// 
/// # Verus Specification
/// ```verus
/// // spec fn page_valid(page: &Page) -> bool {
/// //     page.header.page_id != INVALID_PAGE_ID &&
/// //     page.data.len() == page.size &&
/// //     page.header.free_space_offset <= page.size as u16
/// // }
/// ```
#[derive(Debug, Clone)]
pub struct Page {
    /// Page header
    pub header: PageHeader,
    /// Raw page data
    pub data: Vec<u8>,
    /// Page size
    pub size: usize,
    /// Whether the page has been modified
    pub dirty: bool,
}

impl Page {
    /// Create a new page with the given ID and type
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures result.header.page_id == page_id
    /// // ensures result.header.page_type == page_type
    /// // ensures result.data.len() == size
    /// ```
    pub fn new(page_id: PageId, page_type: PageType, size: usize) -> Self {
        let header = PageHeader {
            page_id,
            page_type,
            entry_count: 0,
            free_space_offset: std::mem::size_of::<PageHeader>() as u16,
            checksum: 0,
        };

        Self {
            header,
            data: vec![0u8; size],
            size,
            dirty: true,
        }
    }

    /// Calculate checksum for the page data
    pub fn calculate_checksum(&self) -> u32 {
        // Simple CRC-like checksum
        let mut checksum: u32 = 0;
        for (i, &byte) in self.data.iter().enumerate() {
            checksum = checksum.wrapping_add((byte as u32).wrapping_mul((i + 1) as u32));
        }
        checksum
    }

    /// Verify page checksum
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures result ==> page_data_intact(self)
    /// ```
    pub fn verify_checksum(&self) -> bool {
        self.header.checksum == self.calculate_checksum()
    }

    /// Update the checksum before writing
    pub fn update_checksum(&mut self) {
        self.header.checksum = self.calculate_checksum();
    }

    /// Get available free space in the page
    pub fn free_space(&self) -> usize {
        self.size - self.header.free_space_offset as usize
    }

    /// Mark the page as dirty (modified)
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Mark the page as clean (synced to disk)
    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }
}

/// Page manager for reading and writing pages to disk
/// 
/// # Verus Specification
/// ```verus
/// // spec fn page_manager_invariant(pm: &PageManager) -> bool {
/// //     pm.page_size > 0 &&
/// //     forall|id: PageId| pm.is_allocated(id) ==> id < pm.next_page_id
/// // }
/// ```
pub struct PageManager {
    /// File handle for the database file
    file: File,
    /// Page size in bytes
    page_size: usize,
    /// Next available page ID
    next_page_id: PageId,
    /// List of free page IDs for reuse
    free_pages: Vec<PageId>,
}

impl PageManager {
    /// Open or create a page manager for the given file
    pub fn open<P: AsRef<Path>>(path: P, page_size: usize) -> io::Result<Self> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open(path)?;

        let metadata = file.metadata()?;
        let file_size = metadata.len();
        let next_page_id = if file_size == 0 {
            0
        } else {
            file_size / page_size as u64
        };

        Ok(Self {
            file,
            page_size,
            next_page_id,
            free_pages: Vec::new(),
        })
    }

    /// Allocate a new page
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures result.header.page_id == old(self.next_page_id) || 
    /// //         old(self.free_pages).contains(result.header.page_id)
    /// // ensures self.is_allocated(result.header.page_id)
    /// ```
    pub fn allocate(&mut self, page_type: PageType) -> Page {
        let page_id = if let Some(id) = self.free_pages.pop() {
            id
        } else {
            let id = self.next_page_id;
            self.next_page_id += 1;
            id
        };

        Page::new(page_id, page_type, self.page_size)
    }

    /// Free a page for reuse
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires self.is_allocated(page_id)
    /// ```
    /// 
    /// # Verus Ensures
    /// ```verus
    /// // ensures self.free_pages.contains(page_id)
    /// ```
    pub fn free(&mut self, page_id: PageId) {
        self.free_pages.push(page_id);
    }

    /// Read a page from disk
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires page_id < self.next_page_id
    /// ```
    pub fn read(&mut self, page_id: PageId) -> io::Result<Page> {
        let offset = page_id * self.page_size as u64;
        self.file.seek(SeekFrom::Start(offset))?;

        let mut data = vec![0u8; self.page_size];
        self.file.read_exact(&mut data)?;

        // Deserialize header from the beginning of the page
        let header: PageHeader = bincode::deserialize(&data[..std::mem::size_of::<PageHeader>()])
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

        Ok(Page {
            header,
            data,
            size: self.page_size,
            dirty: false,
        })
    }

    /// Write a page to disk
    /// 
    /// # Verus Requires
    /// ```verus
    /// // requires page.header.page_id < self.next_page_id
    /// ```
    pub fn write(&mut self, page: &mut Page) -> io::Result<()> {
        page.update_checksum();

        // Serialize header to the beginning of the page
        let header_bytes = bincode::serialize(&page.header)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        page.data[..header_bytes.len()].copy_from_slice(&header_bytes);

        let offset = page.header.page_id * self.page_size as u64;
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.write_all(&page.data)?;
        
        page.mark_clean();
        Ok(())
    }

    /// Sync all changes to disk
    pub fn sync(&mut self) -> io::Result<()> {
        self.file.sync_all()
    }

    /// Get the page size
    pub fn page_size(&self) -> usize {
        self.page_size
    }

    /// Get the total number of pages
    pub fn page_count(&self) -> u64 {
        self.next_page_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_page_creation() {
        let page = Page::new(0, PageType::Leaf, DEFAULT_PAGE_SIZE);
        assert_eq!(page.header.page_id, 0);
        assert_eq!(page.header.page_type, PageType::Leaf);
        assert_eq!(page.data.len(), DEFAULT_PAGE_SIZE);
    }

    #[test]
    fn test_page_checksum() {
        let mut page = Page::new(0, PageType::Leaf, DEFAULT_PAGE_SIZE);
        page.data[100] = 42;
        page.update_checksum();
        assert!(page.verify_checksum());

        // Modify data and verify checksum fails
        page.data[100] = 43;
        assert!(!page.verify_checksum());
    }

    #[test]
    fn test_page_manager() -> io::Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("test.db");

        let mut pm = PageManager::open(&path, DEFAULT_PAGE_SIZE)?;
        
        // Allocate and write a page
        let mut page = pm.allocate(PageType::Leaf);
        page.data[100] = 42;
        pm.write(&mut page)?;

        // Read it back
        let read_page = pm.read(page.header.page_id)?;
        assert_eq!(read_page.data[100], 42);

        Ok(())
    }
}
