//! Bounded scan-local sorted `VirtualQueryEx` + 4 KiB page cache (zero `unsafe`).
//!
//! Used solely during the initial read-only `roster::scan()` pass (which is bracketed
//! before/after by uncached incarnation, date, career-marker, and sentinel anchor checks).
//! Live projection (`project()`), `Ctrl+S` preflight, and CAS writes always call
//! uncached `read()` directly.

use super::{OwnedHandle, query_region, read_in_region};
use std::collections::HashMap;
use windows_sys::Win32::System::Memory::MEMORY_BASIC_INFORMATION;

const REGION_CACHE_LIMIT: usize = 4_096;
const PAGE_SIZE: usize = 4_096;
/// Bounded scan-local 4 KiB page cache (2,048 pages = 8 MiB max, dropped when `scan()` returns).
const PAGE_CACHE_LIMIT: usize = 2_048;

pub(super) struct RegionCache {
    entries: Vec<MEMORY_BASIC_INFORMATION>,
    pages: HashMap<usize, Box<[u8; PAGE_SIZE]>>,
}

impl RegionCache {
    pub(super) fn new() -> Self {
        Self {
            entries: Vec::with_capacity(512),
            pages: HashMap::new(),
        }
    }

    fn insert_sorted(&mut self, region: MEMORY_BASIC_INFORMATION) {
        let start = region.BaseAddress as usize;
        let idx = self
            .entries
            .partition_point(|r| (r.BaseAddress as usize) < start);
        if idx < self.entries.len() && (self.entries[idx].BaseAddress as usize) == start {
            self.entries[idx] = region;
        } else {
            if self.entries.len() >= REGION_CACHE_LIMIT {
                self.entries.clear();
                self.entries.push(region);
                return;
            }
            self.entries.insert(idx, region);
        }
    }

    fn resolve_region(
        &mut self,
        process: &OwnedHandle,
        address: usize,
        end: usize,
    ) -> Option<MEMORY_BASIC_INFORMATION> {
        let pos = self
            .entries
            .partition_point(|r| (r.BaseAddress as usize) <= address);
        if let Some(idx) = pos.checked_sub(1) {
            let region = self.entries[idx];
            let start = region.BaseAddress as usize;
            let limit = start.saturating_add(region.RegionSize);
            if address >= start && end <= limit {
                return Some(region);
            }
        }
        let region = query_region(process, address)?;
        self.insert_sorted(region);
        Some(region)
    }

    /// Uncached live `ReadProcessMemory` through the sorted `VirtualQueryEx` cache.
    /// Used by `project()` and fallback boundary reads.
    pub(super) fn read(&mut self, process: &OwnedHandle, address: usize, bytes: &mut [u8]) -> bool {
        let Some(end) = address.checked_add(bytes.len()) else {
            return false;
        };
        if let Some(region) = self.resolve_region(process, address, end)
            && read_in_region(process, address, bytes, &region)
        {
            return true;
        }
        let Some(region) = query_region(process, address) else {
            return false;
        };
        self.insert_sorted(region);
        read_in_region(process, address, bytes, &region)
    }

    /// Scan-only fast read: first serves hits inside the already-fetched chunk `window`,
    /// then checks the bounded 8 MiB 4 KiB page cache, falling back to `read()` on
    /// cross-page or partial-region accesses.
    pub(super) fn read_scan_cached(
        &mut self,
        process: &OwnedHandle,
        window_start: usize,
        window: &[u8],
        address: usize,
        bytes: &mut [u8],
    ) -> bool {
        if bytes.is_empty() {
            return true;
        }
        let Some(end) = address.checked_add(bytes.len()) else {
            return false;
        };
        if let Some(window_end) = window_start.checked_add(window.len())
            && address >= window_start
            && end <= window_end
        {
            let off = address - window_start;
            bytes.copy_from_slice(&window[off..off + bytes.len()]);
            return true;
        }
        let page_base = address & !(PAGE_SIZE - 1);
        let last_page_base = (end - 1) & !(PAGE_SIZE - 1);
        if page_base == last_page_base {
            let off = address - page_base;
            if let Some(page) = self.pages.get(&page_base) {
                bytes.copy_from_slice(&page[off..off + bytes.len()]);
                return true;
            }
            if let Some(page_end) = page_base.checked_add(PAGE_SIZE)
                && let Some(region) = self.resolve_region(process, page_base, page_end)
            {
                let start = region.BaseAddress as usize;
                let limit = start.saturating_add(region.RegionSize);
                if page_base >= start && page_end <= limit {
                    let mut page = Box::new([0u8; PAGE_SIZE]);
                    if read_in_region(process, page_base, &mut page[..], &region) {
                        bytes.copy_from_slice(&page[off..off + bytes.len()]);
                        if self.pages.len() >= PAGE_CACHE_LIMIT {
                            self.pages.clear();
                        }
                        self.pages.insert(page_base, page);
                        return true;
                    }
                }
            }
        }
        self.read(process, address, bytes)
    }
}
