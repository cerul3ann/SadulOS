use super::Locked;
use alloc::alloc::{GlobalAlloc, Layout};
use core::{mem, ptr};

struct ListNode {
    size: usize,
    next: Option<&'static mut ListNode>,
}

const NODE_SIZE: usize = mem::size_of::<ListNode>();
const NODE_ALIGN: usize = mem::align_of::<ListNode>();

impl ListNode {
    const fn new(size: usize) -> Self {
        ListNode { size, next: None }
    }

    fn start_addr(&self) -> usize {
        self as *const Self as usize
    }

    fn end_addr(&self) -> Option<usize> {
        self.start_addr().checked_add(self.size)
    }
}

/// Rounding never wraps, including a valid layout with a huge alignment.
fn checked_align_up(addr: usize, align: usize) -> Option<usize> {
    if !align.is_power_of_two() { return None; }
    let mask = align - 1;
    let padding = (align - (addr & mask)) & mask;
    addr.checked_add(padding)
}

fn representable(size: usize) -> bool {
    size == 0 || size >= NODE_SIZE
}

struct Split {
    region_start: usize,
    region_end: usize,
    allocation_start: usize,
    allocation_end: usize,
}

pub struct LinkedListAllocator {
    head: ListNode,
    heap_start: usize,
    heap_end: usize,
}

impl LinkedListAllocator {
    /// Creates an empty LinkedListAllocator.
    pub const fn new() -> Self {
        Self {
            head: ListNode::new(0),
            heap_start: 0,
            heap_end: 0,
        }
    }

    /// Initialize the allocator with the given heap bounds.
    ///
    /// The caller must guarantee a valid, exclusively owned, unused region
    /// aligned for ListNode, large enough for a node, with a non-wrapping
    /// end address. Call only once, and keep the backing memory alive.
    pub unsafe fn init(&mut self, heap_start: usize, heap_size: usize) {
        assert_eq!(self.heap_end, 0);
        assert!(heap_start != 0 && heap_start % NODE_ALIGN == 0);
        assert!(heap_size >= NODE_SIZE);
        let heap_end = heap_start.checked_add(heap_size).expect("heap end overflow");
        self.heap_start = heap_start;
        self.heap_end = heap_end;
        // SAFETY: the initialized heap is one owned, disjoint, aligned extent.
        unsafe { self.insert_disjoint_region(heap_start, heap_end); }
    }

    /// Check bounds and overlap without altering the list or writing metadata.
    fn can_insert_region(&self, addr: usize, size: usize) -> bool {
        let Some(end) = addr.checked_add(size) else { return false; };
        if addr == 0 || addr % NODE_ALIGN != 0 || size < NODE_SIZE
            || addr < self.heap_start || end > self.heap_end {
            return false;
        }
        let mut next = self.head.next.as_deref();
        while let Some(node) = next {
            let start = node.start_addr();
            let Some(node_end) = node.end_addr() else { return false; };
            if addr < node_end && start < end { return false; }
            if start >= end { break; }
            next = node.next.as_deref();
        }
        true
    }

    /// Store one checked, disjoint region in address order, merging either
    /// or both adjacent free regions. The sentinel itself is never merged.
    ///
    /// SAFETY: start..end lies in the heap, is aligned and can hold a node,
    /// is disjoint from all existing free regions, and is no longer live.
    unsafe fn insert_disjoint_region(&mut self, start: usize, end: usize) {
        let mut previous = &mut self.head;
        while previous.next.as_ref().is_some_and(|node| node.start_addr() < start) {
            // The loop condition proves that a next node exists.
            previous = previous.next.as_deref_mut().unwrap();
        }

        let right_end = previous.next.as_ref()
            .filter(|node| node.start_addr() == end)
            .and_then(|node| node.end_addr())
            .unwrap_or(end);
        let merge_left = previous.size != 0 && previous.end_addr() == Some(start);

        if right_end != end {
            // Extract the successor before the removed node becomes part of
            // the larger extent; no reference to that node is retained.
            previous.next = previous.next.take().and_then(|node| node.next.take());
        }

        if merge_left {
            previous.size = right_end - previous.start_addr();
        } else {
            let node = ListNode { size: right_end - start, next: previous.next.take() };
            // SAFETY: the disjoint extent is aligned, large enough and
            // writable. Its bytes do not belong to a live allocation.
            let node_ptr = start as *mut ListNode;
            unsafe {
                node_ptr.write(node);
                previous.next = Some(&mut *node_ptr);
            }
        }
    }

    /// Validate before touching the free list. Invalid unsafe deallocations
    /// remain outside GlobalAlloc's contract; reject overlap defensively.
    unsafe fn add_free_region(&mut self, addr: usize, size: usize) -> bool {
        if !self.can_insert_region(addr, size) { return false; }
        // SAFETY: preflight checked the complete extent and every overlap.
        unsafe { self.insert_disjoint_region(addr, addr + size); }
        true
    }

    /// Find a representable split before unlinking the suitable node. Return
    /// numerical bounds, not a reference into bytes that will be reused.
    fn find_region(&mut self, size: usize, align: usize) -> Option<Split> {
        let mut link = &mut self.head.next;
        loop {
            let region = link.as_deref()?;
            let start = region.start_addr();
            let end = region.end_addr()?;
            if let Some((allocation_start, allocation_end)) = Self::alloc_from_region(start, end, size, align) {
                let detached = link.take()?;
                *link = detached.next.take();
                return Some(Split {
                    region_start: start, region_end: end,
                    allocation_start, allocation_end,
                });
            }
            link = &mut link.as_deref_mut()?.next;
        }
    }

    /// Every retained prefix and suffix must be large enough for its own
    /// free-list node. Move past a too-small prefix instead of losing it.
    fn alloc_from_region(start: usize, end: usize, size: usize, align: usize) -> Option<(usize, usize)> {
        let mut allocation_start = checked_align_up(start, align)?;
        if !representable(allocation_start.checked_sub(start)?) {
            allocation_start = checked_align_up(start.checked_add(NODE_SIZE)?, align)?;
        }
        let allocation_end = allocation_start.checked_add(size)?;
        let suffix = end.checked_sub(allocation_end)?;
        if representable(suffix) {
            return Some((allocation_start, allocation_end));
        }

        // A tiny suffix cannot be stored and must not silently disappear.
        // An exactly end-aligned allocation is an alternative only if it
        // also leaves a representable prefix and retains required alignment.
        let exact_start = end.checked_sub(size)?;
        if exact_start >= allocation_start && exact_start % align == 0
            && representable(exact_start.checked_sub(start)?) {
            Some((exact_start, end))
        } else {
            None
        }
    }

    /// Adjust the layout so deallocation can always hold a ListNode.
    /// A valid but very large requested Layout may not survive increasing
    /// its alignment. Refuse it instead of panicking inside GlobalAlloc.
    fn size_align(layout: Layout) -> Option<(usize, usize)> {
        let layout = layout.align_to(NODE_ALIGN).ok()?.pad_to_align();
        Some((layout.size().max(NODE_SIZE), layout.align()))
    }
}

unsafe impl GlobalAlloc for Locked<LinkedListAllocator> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some((size, align)) = LinkedListAllocator::size_align(layout) else { return ptr::null_mut(); };
        let mut allocator = self.lock();
        let Some(split) = allocator.find_region(size, align) else { return ptr::null_mut(); };

        // SAFETY: find_region checked the full allocation, both fragments,
        // and detached the original node; only numeric bounds remain here.
        // Each nonempty fragment is disjoint from the allocation and all
        // other nodes; never discard an alignment prefix or a tiny suffix.
        unsafe {
            if split.region_start < split.allocation_start {
                allocator.insert_disjoint_region(split.region_start, split.allocation_start);
            }
            if split.allocation_end < split.region_end {
                allocator.insert_disjoint_region(split.allocation_end, split.region_end);
            }
        }
        split.allocation_start as *mut u8
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let Some((size, _)) = LinkedListAllocator::size_align(layout) else { return; };
        // SAFETY: GlobalAlloc's caller must supply a live allocation returned
        // by this allocator with the original layout. Preflight additionally
        // rejects invalid extents before touching free-list metadata.
        let _ = unsafe { self.lock().add_free_region(ptr as usize, size) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::boxed::Box;

    // The test arena comes from the actual active allocator but is owned
    // independently. Only the local LinkedListAllocator manages its range.
    #[repr(align(64))]
    struct ArenaStorage([u8; 384]);

    struct Arena(*mut ArenaStorage);
    impl Arena {
        fn new() -> Self {
            Self(Box::into_raw(Box::new(ArenaStorage([0x5a; 384]))))
        }
        fn base(&self) -> usize {
            // SAFETY: the Box is still owned by this fixture.
            unsafe { core::ptr::addr_of_mut!((*self.0).0).cast::<u8>() as usize }
        }
        fn assert_guards(&self, start: usize, end: usize) {
            // SAFETY: after the local allocator has been dropped, both
            // unowned guard ranges are accessible in the still-live Box.
            unsafe {
                for i in (0..start).chain(end..384) {
                    assert_eq!(*(self.base() as *const u8).add(i), 0x5a);
                }
            }
        }
    }
    impl Drop for Arena {
        fn drop(&mut self) {
            // SAFETY: owned exactly once, local allocator dropped first.
            unsafe { drop(Box::from_raw(self.0)); }
        }
    }

    fn layout(size: usize, align: usize) -> Layout {
        Layout::from_size_align(size, align).unwrap()
    }

    unsafe fn assert_live(ptr: *mut u8, size: usize, value: u8) {
        assert!(!ptr.is_null());
        // SAFETY: caller provides an actual valid allocation for size bytes.
        unsafe {
            ptr.write_bytes(value, size);
            for i in 0..size { assert_eq!(*ptr.add(i), value); }
        }
    }

    #[test_case]
    fn linked_list_preserves_alignment_prefix_and_coalesces_adjacent_frees() {
        let arena = Arena::new();
        let base = arena.base();
        let allocator = Locked::new(LinkedListAllocator::new());
        let aligned64 = layout(64, 64);
        let bytes128 = layout(128, 8);
        let bytes64 = layout(64, 8);
        let bytes16 = layout(16, 8);
        let (small_ok, small_off);
        unsafe {
            allocator.lock().init(base + 8, 248);
            let aligned = allocator.alloc(aligned64);
            assert_eq!(aligned as usize, base + 64);
            allocator.dealloc(aligned, aligned64);
            let q = allocator.alloc(bytes128);
            let r = allocator.alloc(bytes64);
            assert!(!q.is_null() && !r.is_null());
            assert!(q as usize >= base + 8 && q as usize + 128 <= base + 256);
            assert!(r as usize >= base + 8 && r as usize + 64 <= base + 256);
            assert!((q as usize + 128 <= r as usize) || (r as usize + 64 <= q as usize));
            assert_live(q, 128, 0x11);
            assert_live(r, 64, 0x22);
            let small = allocator.alloc(bytes16);
            small_ok = !small.is_null();
            small_off = if small_ok { small as usize - base } else { 0 };
            if small_ok {
                assert!(small as usize >= base + 8 && small as usize + 16 <= base + 256);
                assert!((small as usize + 16 <= q as usize) || (q as usize + 128 <= small as usize));
                assert!((small as usize + 16 <= r as usize) || (r as usize + 64 <= small as usize));
                assert_live(small, 16, 0x33);
                allocator.dealloc(small, bytes16);
            }
            for i in 0..128 { assert_eq!(*q.add(i), 0x11); }
            for i in 0..64 { assert_eq!(*r.add(i), 0x22); }
            allocator.dealloc(q, bytes128);
            allocator.dealloc(r, bytes64);
        }

        let arena2 = Arena::new();
        let base2 = arena2.base();
        let allocator2 = Locked::new(LinkedListAllocator::new());
        let whole_ok;
        unsafe {
            allocator2.lock().init(base2, 256);
            let p = allocator2.alloc(bytes128);
            let q = allocator2.alloc(bytes128);
            assert!(!p.is_null() && !q.is_null());
            assert!((p as usize + 128 <= q as usize) || (q as usize + 128 <= p as usize));
            assert_live(p, 128, 0x44);
            assert_live(q, 128, 0x55);
            allocator2.dealloc(p, bytes128);
            allocator2.dealloc(q, bytes128);
            let whole_layout = layout(256, 8);
            let whole = allocator2.alloc(whole_layout);
            whole_ok = !whole.is_null();
            if whole_ok {
                assert_eq!(whole as usize, base2);
                assert_live(whole, 256, 0x66);
                allocator2.dealloc(whole, whole_layout);
            }
        }
        // Both actual allocation results are observed before the failure.
        crate::serial_print!("ALLOC_PREFIX_248 free56 alloc16={} offset={} ; ALLOC_COALESCE_256 alloc256={} ", small_ok, small_off, whole_ok);
        drop(allocator2);
        arena2.assert_guards(0, 256);
        drop(allocator);
        arena.assert_guards(8, 256);
        assert!(small_ok && whole_ok, "alignment prefix or adjacent freed space was lost");
    }


    #[test_case]
    fn linked_list_all_free_orders_preserve_live_bytes_and_recover_full_arena() {
        let mut permutations = 0;
        for a in 0..4 {
            for b in 0..4 {
                if b == a { continue; }
                for c in 0..4 {
                    if c == a || c == b { continue; }
                    let d = 6 - a - b - c;
                    let arena = Arena::new();
                    let base = arena.base();
                    let allocator = Locked::new(LinkedListAllocator::new());
                    let layouts = [layout(64, 64), layout(64, 16), layout(64, 32), layout(64, 8)];
                    let mut ptrs = [ptr::null_mut(); 4];
                    let mut live = [true; 4];
                    unsafe {
                        allocator.lock().init(base + 64, 256);
                        for i in 0..4 {
                            ptrs[i] = allocator.alloc(layouts[i]);
                            assert_eq!(ptrs[i] as usize, base + 64 + i * 64);
                            assert_eq!((ptrs[i] as usize) % layouts[i].align(), 0);
                            assert_live(ptrs[i], 64, 0x10 + i as u8);
                        }
                        assert!(allocator.alloc(layout(16, 8)).is_null());
                        for i in [a, b, c, d] {
                            for (j, is_live) in live.iter().enumerate() {
                                if *is_live {
                                    for k in 0..64 {
                                        assert_eq!(*ptrs[j].add(k), 0x10 + j as u8);
                                    }
                                }
                            }
                            allocator.dealloc(ptrs[i], layouts[i]);
                            live[i] = false;
                        }
                        let whole_layout = layout(256, 64);
                        let whole = allocator.alloc(whole_layout);
                        assert_eq!(whole as usize, base + 64);
                        assert_live(whole, 256, 0x77);
                        allocator.dealloc(whole, whole_layout);
                    }
                    drop(allocator);
                    arena.assert_guards(64, 320);
                    permutations += 1;
                }
            }
        }
        assert_eq!(permutations, 24);
    }

    #[test_case]
    fn linked_list_tiny_fragments_and_layout_overflow_refuse_without_loss() {
        let arena = Arena::new();
        let base = arena.base();
        let allocator = Locked::new(LinkedListAllocator::new());
        unsafe {
            allocator.lock().init(base + 8, 120);
            // base+16 would leave an eight-byte prefix, insufficient for a ListNode.
            let l = layout(16, 16);
            let p = allocator.alloc(l);
            assert_eq!(p as usize, base + 32);
            assert_live(p, 16, 0x41);
            // A valid Layout near isize::MAX cannot be realigned to hold a node.
            let huge = layout(isize::MAX as usize, 1);
            assert!(allocator.alloc(huge).is_null());
            for i in 0..16 { assert_eq!(*p.add(i), 0x41); }
            allocator.dealloc(p, l);
            let whole_layout = layout(120, 8);
            let whole = allocator.alloc(whole_layout);
            assert_eq!(whole as usize, base + 8);
            allocator.dealloc(whole, whole_layout);
        }
        drop(allocator);
        arena.assert_guards(8, 128);

        let arena = Arena::new();
        let base = arena.base();
        let allocator = Locked::new(LinkedListAllocator::new());
        unsafe {
            allocator.lock().init(base + 64, 72);
            // Splitting 64 of 72 leaves eight bytes at either edge.
            assert!(allocator.alloc(layout(64, 8)).is_null());
            let tiny = layout(1, 1);
            let p = allocator.alloc(tiny);
            assert_eq!(p as usize, base + 64);
            assert_live(p, 1, 0x19);
            allocator.dealloc(p, tiny);
            let all = layout(72, 8);
            let whole = allocator.alloc(all);
            assert_eq!(whole as usize, base + 64);
            assert_live(whole, 72, 0x31);
            allocator.dealloc(whole, all);
        }
        assert_eq!(checked_align_up(usize::MAX, 8), None);
        assert_eq!(checked_align_up(usize::MAX - 7, 8), Some(usize::MAX - 7));
        drop(allocator);
        arena.assert_guards(64, 136);
    }

    #[test_case]
    fn linked_list_region_preflight_rejects_overlap_and_outside_without_mutation() {
        let arena = Arena::new();
        let base = arena.base();
        let allocator = Locked::new(LinkedListAllocator::new());
        unsafe { allocator.lock().init(base + 64, 256); }
        {
            let guard = allocator.lock();
            assert!(!guard.can_insert_region(base + 64, 256)); // already free
            assert!(!guard.can_insert_region(base + 72, 16)); // inside free node
            assert!(!guard.can_insert_region(base + 48, 16)); // below heap
            assert!(!guard.can_insert_region(base + 304, 32)); // above heap
            assert!(!guard.can_insert_region(base + 65, 16)); // misaligned
            assert!(!guard.can_insert_region(base + 64, 8)); // too small
            assert!(!guard.can_insert_region(usize::MAX - 7, 32)); // overflow
            let node = guard.head.next.as_deref().unwrap();
            assert_eq!((node.start_addr(), node.size), (base + 64, 256));
            assert!(node.next.is_none());
        }
        let l = layout(64, 16);
        unsafe {
            let p = allocator.alloc(l);
            assert_eq!(p as usize, base + 64);
            assert_live(p, 64, 0x12);
            {
                let guard = allocator.lock();
                assert!(guard.can_insert_region(p as usize, 64));
                assert!(!guard.can_insert_region(p as usize, 72)); // overlaps suffix
                let node = guard.head.next.as_deref().unwrap();
                assert_eq!((node.start_addr(), node.size), (base + 128, 192));
                assert!(node.next.is_none());
            }
            for i in 0..64 { assert_eq!(*p.add(i), 0x12); }
            // Only a valid GlobalAlloc deallocation, never an invalid unsafe free.
            allocator.dealloc(p, l);
            let whole_layout = layout(256, 64);
            let whole = allocator.alloc(whole_layout);
            assert_eq!(whole as usize, base + 64);
            allocator.dealloc(whole, whole_layout);
        }
        drop(allocator);
        arena.assert_guards(64, 320);
    }
}
