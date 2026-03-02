use std::alloc::Layout;
use std::marker::PhantomData;
use std::ptr::NonNull;

use crate::alloc::{Handle, TypedAllocator};

// BUF:
// Item0, Item1, Item2...

// dealloc(ptr)
// ptr -> next;
// self.pos = ptr;

// alloc()
// ptr = self.pos;
// self.pos = ptr.read();

const MASK: usize = 1usize.reverse_bits();
const INVERSE_MASK: usize = !MASK;

pub struct ArenaPool<T> {
    buf: Vec<u8>,
    pos: usize,
    remainder: usize,
    _marker: PhantomData<T>,
    allocations: usize,
    deallocations: usize,
}

impl<T: Sized> ArenaPool<T> {
    /// Create an arena with an initial capacity in bytes.
    pub fn new(capacity: usize) -> Self {
        const { assert!(size_of::<T>() >= size_of::<usize>()) }

        let layout = Layout::new::<T>();
        let size = layout.pad_to_align().size(); // Force alignment since we know size upfront.

        let total = capacity * size;

        assert!(
            layout.size() > 0,
            "Only use ArenaPool for non Zero-Sized items"
        );

        Self {
            buf: vec![0u8; total],
            pos: 0,
            remainder: capacity,
            _marker: PhantomData,
            allocations: 0,
            deallocations: 0,
        }
    }

    /// Current capacity in bytes.
    pub fn capacity(&self) -> usize {
        self.buf.len() / self.layout_size()
    }

    /// Bytes used so far.
    pub fn used(&self) -> usize {
        self.capacity() - self.remainder
    }

    /// Logically frees all allocations (does not shrink the backing buffer).
    pub fn reset(&mut self) {
        self.pos = 0;
        self.remainder = 0;
    }

    /// Allocate raw bytes with a given `Layout`, returning a suitably aligned pointer.
    pub fn alloc(&mut self) -> Handle<T> {
        assert!(
            self.remainder > 0,
            "Allocated outside of buffer size: {}\nAllocs: {}, Deallocs: {}",
            std::any::type_name::<T>(),
            self.allocations,
            self.deallocations
        );
        self.remainder -= 1;
        self.allocations += 1;

        // SAFETY: buf is a stable contiguous allocation; start is in-bounds and aligned.

        let ptr = unsafe { self.buf.as_mut_ptr().add(self.pos) };
        self.pos = self.next_idx(ptr);
        Handle(
            NonNull::new(ptr)
                .expect("Vec pointer should never be null")
                .cast(),
        )
    }

    pub fn zeroed(&mut self) -> Handle<T> {
        let handle = self.alloc();
        unsafe {
            handle.0.write_bytes(0, 1);
        }

        handle
    }

    pub fn dealloc(&mut self, ptr: Handle<T>) {
        self.remainder += 1;
        self.deallocations += 1;

        let ptr = ptr.0;
        let ptr = ptr.cast::<u8>().as_ptr();

        let base_addr = self.buf.as_ptr() as usize;
        let ptr_addr = ptr as usize;

        let offset = ptr_addr - base_addr;

        let pos = if offset == 0 { 0 } else { offset };

        // Write NEXT
        unsafe {
            ptr.cast::<usize>().write(self.pos | MASK);
        }

        self.pos = pos;
    }

    fn next_idx(&self, ptr: *mut u8) -> usize {
        let pos: usize = unsafe { ptr.cast::<usize>().read() };
        if (pos & MASK) != MASK {
            self.buf.len() - self.remainder * self.layout_size()
        } else {
            pos & INVERSE_MASK
        }
    }

    #[inline]
    const fn layout_size(&self) -> usize {
        Layout::new::<T>().pad_to_align().size()
    }
}

impl<T: Sized> TypedAllocator<T> for ArenaPool<T> {
    fn alloc(&mut self) -> Handle<T> {
        self.alloc()
    }

    fn dealloc(&mut self, ptr: Handle<T>) {
        self.dealloc(ptr);
    }

    fn new(capacity: usize) -> Self {
        Self::new(capacity)
    }
}

// #[cfg(debug_assertions)]
// impl<T> Drop for ArenaPool<T> {
//     fn drop(&mut self) {
//         println!("Arena: {}", std::any::type_name::<T>());
//         println!(" - Space Left:    {}", self.remainder);
//         println!(" - Allocations:   {}", self.allocations);
//         println!(" - Deallocations: {}", self.deallocations);
//     }
// }

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyOrder {
        price: u64,
        quantity: u64,
        wat: [u8; 16],
        yay: usize,
    }

    #[test]
    fn can_alloc() {
        let mut arena = ArenaPool::<DummyOrder>::new(4);

        let order = arena.alloc();
        let order2 = arena.alloc();
        let order3 = arena.alloc();
        let order4 = arena.alloc();

        std::hint::black_box(order);
        std::hint::black_box(order2);
        std::hint::black_box(order3);
        std::hint::black_box(order4);
    }

    #[test]
    fn free_list_not_corrupted_after_slot0_dealloc_with_pos_zero() {
        type Item = [usize; 4]; // 32 bytes — wide enough to store the free-list usize

        let mut pool: ArenaPool<Item> = ArenaPool::new(4);

        let s0 = pool.alloc();
        let _s1 = pool.alloc();
        let s2 = pool.alloc();
        let s3 = pool.alloc();

        pool.dealloc(s3);
        pool.dealloc(s0); // sets self.pos = 0
        pool.dealloc(s2); // self.pos == 0 → writes 0 into s2 → chain broken

        let a = pool.alloc(); // should return s2
        let b = pool.alloc(); // should return s0, but returns s2 again

        assert!(
            !Handle::ptr_eq(&a, &b),
            "double allocation: a and b both alias s2 (same slot returned twice)"
        );
    }

    #[test]
    fn can_return() {
        let mut arena = ArenaPool::<DummyOrder>::new(4);

        let order = arena.alloc();
        let mut order2 = arena.alloc();
        let order3 = arena.alloc();
        let mut order4 = arena.alloc();

        order4.price = 5;

        arena.dealloc(order4);

        let order5 = arena.alloc();

        order2.price = 10;
        arena.dealloc(order2);

        let order6 = arena.alloc();

        std::hint::black_box(order);
        std::hint::black_box(order3);
        std::hint::black_box(order5);
        std::hint::black_box(order6);

        assert_eq!(order5.price, 5);
        assert_eq!(order6.price, 10);
    }
}
