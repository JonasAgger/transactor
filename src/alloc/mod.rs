use std::{
    fmt::{Debug, Display},
    ops::{Deref, DerefMut},
    ptr::NonNull,
};

pub mod arena;
pub mod arena_pool;

pub trait Allocator {
    fn alloc_in<T>(&mut self, value: T) -> NonNull<T>;
    fn alloc_uninit<T>(&mut self) -> NonNull<T>;
}

pub trait TypedAllocator<T: Sized> {
    fn new(capacity: usize) -> Self;

    fn alloc(&mut self) -> Handle<T>;
    fn dealloc(&mut self, ptr: Handle<T>);
}

pub struct Handle<T>(NonNull<T>);

impl<T> Handle<T> {
    pub fn ptr_eq(lhs: &Self, rhs: &Self) -> bool {
        lhs.0.as_ptr() == rhs.0.as_ptr()
    }

    pub fn into_raw(self) -> *mut T {
        self.0.as_ptr()
    }

    pub fn from_raw(ptr: *mut T) -> Self {
        Self(unsafe { NonNull::new_unchecked(ptr) })
    }
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Copy for Handle<T> {}

impl<T> Deref for Handle<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        unsafe { &*self.0.as_ptr() }
    }
}

impl<T> DerefMut for Handle<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { &mut *self.0.as_ptr() }
    }
}

impl<T: PartialEq> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        let rhs: &T = Deref::deref(self);
        let lhs: &T = Deref::deref(other);

        rhs == lhs
    }
}

impl<T: Eq> Eq for Handle<T> {}

impl<T: PartialOrd> PartialOrd for Handle<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        let rhs: &T = Deref::deref(self);
        let lhs: &T = Deref::deref(other);

        rhs.partial_cmp(lhs)
    }
}
impl<T: Ord> Ord for Handle<T> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let rhs: &T = Deref::deref(self);
        let lhs: &T = Deref::deref(other);

        rhs.cmp(lhs)
    }
}

impl<T: Debug> Debug for Handle<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner: &T = self;
        inner.fmt(f)
    }
}

impl<T: Display> Display for Handle<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner: &T = self;
        inner.fmt(f)
    }
}
