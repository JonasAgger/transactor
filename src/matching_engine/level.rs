use std::{cell::UnsafeCell, fmt::Display, sync::OnceLock};

use crate::{
    alloc::{Handle, arena_pool::ArenaPool},
    event::Side,
    types::{Price, Quantity},
};

use super::order::OrderRef;

pub type LevelRef = Handle<Level>;

pub struct Level {
    pub side: Side,
    pub price: Price,
    pub quantity: Quantity,
    pub orders: OrderList,
}

impl Level {
    pub fn init(&mut self, price: Price, side: Side) {
        self.price = price;
        self.side = side;
        self.quantity = Quantity::ZERO;
        self.orders.init();
    }

    pub fn non_order_remove_fill(&mut self, fill: Quantity) {
        self.quantity = self.quantity - fill;
    }

    pub fn add(&mut self, order: OrderRef, alloc: &mut ArenaPool<Link>) {
        self.orders.add(order, alloc);
    }

    pub fn remove(&mut self, order: OrderRef, alloc: &mut ArenaPool<Link>) {
        if self.orders.remove(order, alloc) {
            self.quantity = self.quantity - order.quantity;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.orders.len() == 0
    }

    pub fn len(&self) -> usize {
        self.orders.len()
    }

    pub fn front(&self) -> OrderRef {
        self.orders.head.curr
    }
}

impl Display for Level {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.price.0, self.orders.len())
    }
}

impl Ord for Level {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match self.side {
            Side::Buy => self.price.cmp(&other.price),
            Side::Sell => other.price.cmp(&self.price),
        }
    }
}

impl PartialOrd for Level {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Level {
    fn eq(&self, other: &Self) -> bool {
        self.side == other.side && self.price == other.price && self.quantity == other.quantity
    }
}

impl Eq for Level {}

pub struct OrderList {
    head: Link,
    len: usize,
}

impl OrderList {
    fn init(&mut self) {
        self.len = 0;
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn add(&mut self, order: OrderRef, alloc: &mut ArenaPool<Link>) {
        if self.len == 0 {
            self.head.curr = order;
            self.len = 1;
        } else {
            let mut curr = &mut self.head;

            while curr.next != std::ptr::null_mut() {
                curr = unsafe { &mut *curr.next };
            }

            curr.next = alloc.alloc().into_raw();
        }
    }

    pub fn remove(&mut self, order: OrderRef, alloc: &mut ArenaPool<Link>) -> bool {
        if self.len == 1 && Handle::ptr_eq(&self.head.curr, &order) {
            self.len = 0;
            return true;
        } else {
            let mut curr = &mut self.head;

            while curr.next != std::ptr::null_mut() {
                let next = unsafe { &mut *curr.next };

                if Handle::ptr_eq(&next.curr, &order) {
                    let handle = Handle::from_raw(curr.next);
                    curr.next = next.next;

                    alloc.dealloc(handle);
                    return true;
                }

                curr = next;
            }
        }

        false
    }
}

pub struct Link {
    curr: OrderRef,
    next: *mut Link,
}

unsafe impl Sync for Link {}
unsafe impl Send for Link {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alloc::arena_pool::ArenaPool;

    // BUG 1: OrderList::add never increments self.len in the else branch and never
    // sets the new Link's curr field. This test FAILS — len stays at 1.
    #[test]
    fn order_list_len_correct_after_two_adds() {
        let mut list = OrderList {
            // head.curr is overwritten on the first add; only head.next matters here.
            head: Link {
                curr: unsafe {
                    // A non-null, non-dereferenceable sentinel. We never read through it
                    // in add() — it is only copied/overwritten.
                    crate::alloc::Handle::from_raw(0x1 as *mut _)
                },
                next: std::ptr::null_mut(),
            },
            len: 0,
        };

        let mut link_pool: ArenaPool<Link> = ArenaPool::new(8);

        // Two distinct fake-but-non-null order pointers backed by stack memory.
        let mut storage = [0u8; 128];
        let o1: OrderRef =
            unsafe { crate::alloc::Handle::from_raw(storage.as_mut_ptr() as *mut _) };
        let o2: OrderRef =
            unsafe { crate::alloc::Handle::from_raw(storage.as_mut_ptr().add(64) as *mut _) };

        list.add(o1, &mut link_pool);
        assert_eq!(list.len(), 1);

        list.add(o2, &mut link_pool);
        // BUG: else branch does not increment len → still 1.
        assert_eq!(list.len(), 2, "len should be 2 after adding two orders");
    }
}
