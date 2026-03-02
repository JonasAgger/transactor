use crate::{
    alloc::{Handle, arena_pool::ArenaPool},
    matching_engine::order::OrderRef,
};

pub struct OrderList {
    head: *mut Link,
    len: usize,
}

impl OrderList {
    pub fn init(&mut self) {
        self.len = 0;
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn head(&self) -> OrderRef {
        unsafe { (*self.head).order }
    }

    pub fn add(&mut self, order: OrderRef, alloc: &mut ArenaPool<Link>) {
        if self.len == 0 {
            // This needs to be zeroed to not act stupid here
            let mut link = alloc.zeroed();
            link.order = order;
            self.head = link.into_raw();

            self.len = 1;
        } else {
            let mut curr = Handle::from_raw(self.head);

            while curr.next != std::ptr::null_mut() {
                curr = Handle::from_raw(curr.next);
            }

            // This needs to be zeroed to not act stupid here
            let mut next = alloc.zeroed();
            next.order = order;
            curr.next = next.into_raw();
            self.len += 1;
        }
    }

    pub fn remove(&mut self, order: OrderRef, alloc: &mut ArenaPool<Link>) -> bool {
        let mut curr = Handle::from_raw(self.head);

        if self.len == 1 && Handle::ptr_eq(&curr.order, &order) {
            self.len = 0;
            self.head = std::ptr::null_mut();
            alloc.dealloc(curr);
            return true;
        } else if Handle::ptr_eq(&curr.order, &order) {
            let next = curr.next;
            self.head = next;

            alloc.dealloc(curr);
            self.len -= 1;
        } else {
            // we have checked current
            // curr = 0

            // curr = 1
            // next = 2 <- to remove
            // next_next = 3

            while curr.next != std::ptr::null_mut() {
                let next = Handle::from_raw(curr.next);

                // If next is the order we're looking for
                // We now need to swap curr.next with next.next
                if Handle::ptr_eq(&next.order, &order) {
                    curr.next = next.next;

                    alloc.dealloc(next);
                    self.len -= 1;

                    return true;
                }

                curr = next;
            }
        }

        false
    }
}

pub struct Link {
    order: OrderRef,
    next: *mut Link,
}

unsafe impl Sync for Link {}
unsafe impl Send for Link {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alloc::arena_pool::ArenaPool;

    #[test]
    fn order_list_len_correct_after_two_adds() {
        let mut list = OrderList {
            // head.curr is overwritten on the first add; only head.next matters here.
            head: std::ptr::null_mut(),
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
        assert_eq!(list.len(), 2, "len should be 2 after adding two orders");
    }
}
