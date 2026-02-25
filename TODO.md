# TODO

## Critical Bugs

### 1. `OrderList::add` loses orders after the first at any level
**File**: `src/matching_engine/level.rs:98`

When a price level already has one order (`len > 0`), the else branch:
- allocates a new `Link` node but never writes the incoming `order` into `Link.curr`
- never increments `self.len`

The result is silent data loss: every order placed at a price that already has an order is
dropped. The level's *quantity* is updated correctly (masking the bug), but the order itself
is unreachable and will never be matched. Only the very first order per level is safe.

**Fix**: in the else branch, set `new_link.curr = order`, `new_link.next = null_mut()`,
and `self.len += 1`.

---

### 2. `ArenaPool` free-list corrupted when slot-0 is freed while `self.pos == 0`
**File**: `src/alloc/arena_pool.rs:105`

`next_idx` uses the value `0` stored inside a freed slot as a sentinel meaning "no free-list
entry, fall back to sequential bump". But `dealloc` writes the current `self.pos` into the
freed slot. If `self.pos == 0` at that moment (which happens right after slot-0 is freed),
the value `0` is written into the next freed slot too, destroying the free-list chain.

Concretely, freeing slot-0 sets `self.pos = 0`. If *any other slot* is freed immediately
after, it stores `0` in its body, and the subsequent `alloc` interprets that as "sequential"
and hands out a slot that was never freed — a double-allocation.

**Fix**: use `usize::MAX` (or a dedicated `Option<usize>`) as the end-of-free-list sentinel
instead of `0`, since `0` is a valid offset into the buffer.

---

### 3. `Handle::PartialEq` compares by value, not by pointer identity
**File**: `src/alloc/mod.rs:59`

`reclaim_level` removes the target level from the `Vec` using `retain(|x| x != &level_ref)`.
This calls `Handle::PartialEq`, which dereferences both handles and compares `Level` by
`side + price + quantity`. Any other level that happens to share those three values would
also be removed.

In practice the book prevents duplicate price+side levels, but the correctness of `retain`
should not depend on that invariant. The intended comparison is pointer equality.

**Fix**: replace the `retain` call with a pointer-identity check using `Handle::ptr_eq`.

---

## Performance

### 4. Hot-path `Vec` allocation in `match_order`
**File**: `src/matching_engine/mod.rs:174`

Every call to `match_order` begins with `let mut events = vec![]` and pushes 2–4 events per
matched order before flushing them. At 30 ns average latency this heap round-trip is
measurable.

**What to do instead**

| Option | How | Trade-off |
|--------|-----|-----------|
| **A — publish inline** (recommended) | Call `self.out.publish(...)` directly inside the match loop; delete the `events` vec entirely. The Disruptor ring-buffer already sequences events. | Zero allocations, no new dependencies, simplest change. |
| **B — stack array** | `let mut events = arrayvec::ArrayVec::<Event, 8>::new();` Each matched order produces at most 4 events. | No heap, one new dev-dependency. |
| **C — reuse a field** | Move `events: Vec<Event>` into `MatchingEngine`, call `.clear()` at the top of `match_order`. | One allocation for the engine's lifetime; no new dependency. |

Option A is the right call: the batching buys nothing because the ring-buffer is the
batching layer. Publishing inline removes the abstraction entirely.

---

### 5. `match_level` is O(n) on a sorted array
**File**: `src/matching_engine/book.rs:55`

Levels are kept sorted, but `find` scans linearly. Worse, the sort order puts the *worst*
eligible price at the front for each side:

- Sells sorted **descending** (highest first) → best ask is at the back
- Buys sorted **ascending** (lowest first) → best bid is at the back

A buy aggressor scanning for `l.price <= aggressor_price` therefore walks the entire sell
vec before finding the best ask. A single price can be matched in O(1) if best-price is
always `levels[0]`.

**Fix**: invert the sort for buys (descending) so best bid is `buy[0]`, and keep sells
ascending so best ask is `sell[0]`. `match_level` becomes a single `levels.first()` check.

---

### 6. `reclaim_level` is O(n) — `Vec::retain` shifts all remaining elements
**File**: `src/matching_engine/book.rs:43`

Levels are reclaimed on the hot matching path (every time a level is fully consumed).
`retain` is O(n) and moves every element after the removed one.

**Fix**: since levels are sorted and reclaimed from the front after the sort-order fix
above, a `remove(0)` or `swap_remove` + re-sort is sufficient.

---

### 7. `get_level` calls `sort_by` after every new level insertion — O(n log n)
**File**: `src/matching_engine/book.rs:84`

**Fix**: use `binary_search` + `insert` to maintain sorted order at O(n).

---

### 8. `OrderList::add` walks to the tail on every insertion — O(n)
**File**: `src/matching_engine/level.rs:103`

**Fix**: add a `tail: *mut Link` field to `OrderList` for O(1) appends.

---

### 9. `assert!` in `ArenaPool::alloc` fires in release builds
**File**: `src/alloc/arena_pool.rs:68`

`assert!(self.remainder > 0)` panics rather than growing the pool (unlike `Arena`).
It also compiles into release. Either use `debug_assert!` or grow the pool on overflow.

---

## Dead Code / Cleanup

### 10. `Arena` bump allocator is unused
**File**: `src/alloc/arena.rs`

`ArenaPool` replaced it. Either remove the file or use it.

### 11. `Journaler::handle_event` has unreachable code after `return`
**File**: `src/main.rs:61`

The `return;` statement makes all `todo!()` match arms dead code.

### 12. `OrderList::init` does not zero `head.next`
**File**: `src/matching_engine/level.rs:90`

`init` only sets `self.len = 0`. `head.next` is left uninitialized (zeroed in practice
because the arena buffer is zero-initialized, but the code relies on that implicitly).

**Fix**: explicitly set `self.head.next = std::ptr::null_mut()` in `init`.
