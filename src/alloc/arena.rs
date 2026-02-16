use std::alloc::Layout;
use std::mem::{align_of, size_of};
use std::ptr::{self, NonNull};

/// A simple bump arena allocator.
/// - Fast allocation (pointer bump)
/// - No per-allocation free
/// - `reset()` frees everything at once (logically)
pub struct Arena {
    buf: Vec<u8>,
    pos: usize,
}

impl Arena {
    /// Create an arena with an initial capacity in bytes.
    pub fn new(capacity: usize) -> Self {
        Self {
            buf: vec![0u8; capacity],
            pos: 0,
        }
    }

    /// Current capacity in bytes.
    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    /// Bytes used so far.
    pub fn used(&self) -> usize {
        self.pos
    }

    /// Logically frees all allocations (does not shrink the backing buffer).
    pub fn reset(&mut self) {
        self.pos = 0;
    }

    /// Allocate raw bytes with a given `Layout`, returning a suitably aligned pointer.
    pub fn alloc_layout(&mut self, layout: Layout) -> NonNull<u8> {
        assert!(
            layout.size() > 0,
            "use alloc_layout for non-zero sizes only"
        );

        let align = layout.align();
        let size = layout.size();

        let start = align_up(self.pos, align);
        let end = start.checked_add(size).expect("allocation overflow");

        if end > self.buf.len() {
            self.grow_to_fit(end);
        }

        self.pos = end;

        // SAFETY: buf is a stable contiguous allocation; start is in-bounds and aligned.
        let ptr = unsafe { self.buf.as_mut_ptr().add(start) };
        NonNull::new(ptr).expect("Vec pointer should never be null")
    }

    /// Allocate a `T` in the arena and return `&mut T`.
    pub fn alloc<T>(&mut self, value: T) -> &mut T {
        let layout = Layout::new::<T>();
        let p = self.alloc_layout(layout).cast::<T>();

        // SAFETY: `p` is aligned for T and points to `size_of::<T>()` bytes.
        unsafe {
            p.as_ptr().write(value);
            &mut *p.as_ptr()
        }
    }

    /// Allocate an uninitialized `T` and return `&mut T`.
    /// (You must write to it before reading.)
    pub fn alloc_uninit<T>(&mut self) -> &mut T {
        let layout = Layout::new::<T>();
        let p = self.alloc_layout(layout).cast::<T>();

        // SAFETY: aligned + enough space for T; contents are uninitialized.
        unsafe { &mut *p.as_ptr() }
    }

    fn grow_to_fit(&mut self, min_len: usize) {
        // Grow exponentially, but ensure at least min_len.
        let mut new_len = self.buf.len().max(1);
        while new_len < min_len {
            new_len = new_len.saturating_mul(2);
        }
        self.buf.resize(new_len, 0u8);
    }
}

fn align_up(x: usize, align: usize) -> usize {
    debug_assert!(align.is_power_of_two());
    (x + (align - 1)) & !(align - 1)
}
