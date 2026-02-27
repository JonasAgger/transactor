use rustc_hash::FxHashMap;

use crate::{matching_engine::order::OrderRef, types::OrderId};

const CAPACITY: usize = 16384;
const MASK: usize = CAPACITY - 1;

pub struct OrderLookup {
    len: usize,

    // Fast path: ring buffer — one array access + one integer compare
    ring: Box<[Option<OrderRef>; CAPACITY]>,

    // Slow path: only populated when a long-lived order's slot wraps around
    overflow: FxHashMap<OrderId, OrderRef>,
}

impl OrderLookup {
    pub fn new() -> Self {
        Self {
            len: 0,
            // SAFETY: Option<OrderRef> = Option<NonNull<_>> uses the null-pointer niche,
            // so all-zeros is a valid representation of None for every element.
            ring: unsafe { Box::<[Option<OrderRef>; CAPACITY]>::new_zeroed().assume_init() },
            overflow: FxHashMap::default(),
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn get(&self, id: OrderId) -> Option<OrderRef> {
        let slot = self.ring[id as usize & MASK];
        if let Some(r) = slot
            && r.id == id
        {
            return Some(r); // fast path: ~2 ns
        }
        self.overflow.get(&id).copied() // slow path: rare
    }

    pub fn insert(&mut self, id: OrderId, r: OrderRef) {
        self.len += 1;
        let slot = &mut self.ring[id as usize & MASK];
        if slot.is_none() {
            *slot = Some(r); // fast path
        } else {
            self.overflow.insert(id, r); // slow path
        }
    }

    pub fn remove(&mut self, id: OrderId) -> Option<OrderRef> {
        let slot = &mut self.ring[id as usize & MASK];
        if let Some(r) = *slot
            && r.id == id
        {
            self.len -= 1;
            return slot.take(); // fast path
        }
        let result = self.overflow.remove(&id);
        if result.is_some() {
            self.len -= 1;
        }
        result
    }
}
