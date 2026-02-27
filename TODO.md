# TODO

## Critical Bugs

### ~~1. `OrderList::add` loses orders after the first at any level~~ ✅ FIXED
Refactored into `src/matching_engine/level/order_list.rs`. `Link` now carries an `order`
field, the head is a raw `*mut Link` (not an embedded struct), and the else branch correctly
sets `next.order`, `next.next = null_mut()`, and `self.len += 1`.

---

### ~~2. `ArenaPool` free-list corrupted when slot-0 is freed while `self.pos == 0`~~ ✅ FIXED
Fixed with a high-bit sentinel (`MASK = 1usize.reverse_bits()`). `dealloc` now writes
`self.pos | MASK` into the freed slot; `next_idx` checks for the MASK bit to distinguish
free-list entries from zero-initialised fresh slots.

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

**Why the buffer can't simply be removed — FOK and execution constraints**

The `Vec` acts as a transaction boundary: all events for a match are collected first, then
published atomically. This is semantically necessary for order types where the execution
must fully succeed or produce nothing at all:

- **FOK** (Fill or Kill): must fill 100% of quantity immediately, or cancel entirely.
  If the book cannot fill the full size, *no* events should be published.
- **Min-fill / AON**: partial fills must not be emitted if a minimum threshold isn't met.
- **Pre-trade risk checks**: any gate that needs to see the complete fill before committing.

Inlining `publish` directly removes this boundary — a FOK that can't be fully filled would
emit partial execution reports that cannot be retracted from the ring buffer.

**Options**

| Option | Allocation | FOK-safe | Notes |
|--------|------------|----------|-------|
| **A — pre-scan then inline** | Zero | ✓ | Add `available_qty(price, side)` that sums `level.quantity` across crossing levels without mutation. For FOK: if `available < qty`, publish one cancel and return early. Otherwise execute inline — the full fill is now guaranteed. |
| **B — reuse a Vec field** | One (engine lifetime) | ✓ | Move `events: Vec<Event>` into `MatchingEngine`, call `.clear()` at the top of `match_order`. Lowest-risk change. |
| **C — stack array** | Zero | ✓ | `arrayvec::ArrayVec::<Event, 8>::new()` — at most 4 events per matched order. New dev-dependency. |

**Recommendation**: Option A for the long term, Option B as the immediate safe refactor.
Option A's pre-scan is O(n levels) but crossing orders typically touch 1–3 levels, keeping
the constant small. Option B is a two-line change and unblocks FOK support without
redesigning the execution path.

---

### ~~5. `match_level` wrong sort order — worst price at front~~ ✅ FIXED
`Level::Ord` corrected: sells now sort ascending (lowest ask first), buys descending
(highest bid first). Best price is always at `levels[0]`, so `find` hits on the first
element for all crossing matches, making it effectively O(1).

Remaining micro-cleanup: replace `iter().find(...)` with a `first()` check + explicit
eligibility test — no performance impact, just clarity.

---

### 6. `order_id` is a `HashMap` — current profiling bottleneck
**File**: `src/matching_engine/book.rs:17`

`order_id: HashMap<OrderId, OrderRef>` is the dominant cost in the profiler (insert,
remove, and get all show up as hot). The problem is not the HashMap's O(1) complexity
— it's **SipHash**, a cryptographic hasher designed for DoS resistance that you don't
need for internal engine state. SipHash on an `i64` costs ~10–15 ns; a trivial integer
hasher costs ~1–2 ns.

**Option A — FxHashMap (recommended)**: replace the hasher, keep all semantics.

```toml
# Cargo.toml
rustc-hash = "2"
```
```rust
use rustc_hash::FxHashMap;
pub(super) order_id: FxHashMap<OrderId, OrderRef>,
```

One type alias change, no logic changes, correct for orders of any lifetime.

**Option B — `Vec<Option<OrderRef>>`**: index directly by order ID for zero hashing.

```
insert(id, r)  →  vec.resize(id+1, None); vec[id] = Some(r);
get(id)        →  vec[id]
remove(id)     →  vec[id].take()
```

Faster than any hash map but the Vec grows with the highest ever-seen ID and slots are
never reclaimed. A ring buffer (`vec[id % CAPACITY]`) does *not* fix this — a resting
limit order sitting in the book while CAPACITY new orders are processed aliases its slot.
Only viable if order IDs are bounded (e.g. daily reset) or with explicit compaction.

---

### 7. `reclaim_level` is O(n) — `Vec::retain` shifts all remaining elements
**File**: `src/matching_engine/book.rs:43`

Levels are reclaimed on the hot matching path (every time a level is fully consumed).
`retain` is O(n) and moves every element after the removed one. With the sort-order fix
in place, a consumed level is always at `levels[0]`, so this should be `remove(0)` (O(n)
shift) or, better, a `VecDeque` with `pop_front()` (O(1)).

---

### 8. `get_level` calls `sort_by` after every new level insertion — O(n log n)
**File**: `src/matching_engine/book.rs:84`

**Fix**: use `binary_search` + `insert` to maintain sorted order at O(n).

---

### 9. `OrderList::add` walks to the tail on every insertion — O(n)
**File**: `src/matching_engine/level/order_list.rs:31`

**Fix**: add a `tail: *mut Link` field to `OrderList` for O(1) appends.

---

### 10. `assert!` in `ArenaPool::alloc` fires in release builds
**File**: `src/alloc/arena_pool.rs:73`

`assert!(self.remainder > 0)` panics rather than growing the pool (unlike `Arena`).
It also compiles into release. Either use `debug_assert!` or grow the pool on overflow.

---

## Dead Code / Cleanup

### 11. `Arena` bump allocator is unused
**File**: `src/alloc/arena.rs`

`ArenaPool` replaced it. Either remove the file or use it.

### 12. `Journaler::handle_event` has unreachable code after `return`
**File**: `src/main.rs:61`

The `return;` statement makes all `todo!()` match arms dead code.
