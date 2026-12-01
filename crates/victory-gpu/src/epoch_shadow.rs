//! Diagnostic shadow comparison of page epochs against fingerprinting.
//!
//! `VICTORY_TEXTURE_EPOCH=shadow` looks, alongside every fingerprint a
//! texture pass takes, at the same memory through the existing page-epoch
//! table ([`crate::watch::WRITTEN_EPOCHS`]) and classifies the two verdicts.
//! It is observational only: with the switch off (the default) nothing here
//! runs, and with it on no upload is decided by the epoch verdict, no
//! command list or upload order changes, and `recheck_soon`, `PAINTED_AT`
//! and `RECHECK_FRAMES` keep doing exactly what they do. Fingerprinting
//! remains the only mechanism making production decisions in this stage.
//!
//! The snapshot protocol (observation of a slot's pages):
//!
//! 1. the range is normalized to whole 64 KiB pages, half-open
//!    `[first, last)`; a range that cannot be normalized is `Uncertain`,
//!    never `Clean`;
//! 2. every covered block must be *settled* (no guard being opened for
//!    writing): a write to a block opened for writing is not noted again,
//!    so an unsettled range cannot be snapshotted;
//! 3. a per-page epoch snapshot is read (`Acquire`) before the observed
//!    operation (the fingerprint sample);
//! 4. after the operation, every covered page's epoch is read again: any
//!    page that moved means a write was noted while the sample was taken
//!    and the sample is not comparable (`NotComparable`);
//! 5. the epoch verdict against a slot's upload snapshot (the asking
//!    number taken when the upload was recorded, used as `all_within`'s
//!    `ranged` floor) is compared with the fingerprint verdict.
//!
//! The epoch values are asking numbers, published with a `Release` store
//! at noting time (before the faulting store they belong to completes), and
//! read with `Acquire`. `ASKED` is used only as the version number a
//! snapshot stands at, never as a synchronization barrier: a `Relaxed`
//! counter load does not order against the stores that publish epochs.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;

use crate::watch;

/// 64 KiB, the epoch table's pages.
const PAGE: u64 = watch::PAGE as u64;

/// Pages one snapshot may cover; a range beyond it is `Uncertain` rather
/// than guessed at (the disturbance check reads every covered page).
const MAX_SNAPSHOT_PAGES: u64 = 64;

/// Shadow entries kept before the oldest are dropped (a slot the heap
/// forgets leaves its entry behind otherwise).
const MAX_ENTRIES: usize = 1 << 16;

/// Frames an entry may go un-observed before it is droppable.
const ENTRY_AGE: u64 = 400;

/// Frames between two reports of the counters.
const REPORT_EVERY: u64 = 300;

/// Divergences of one class logged in full before only counting them.
const DIVERGENCE_LOG_MOST: u64 = 200;

/// Why a slot is not on the fast epoch path (diagnostic).
pub(crate) const R_NONE: u8 = 0;
pub(crate) const R_BAD_RANGE: u8 = 1;
pub(crate) const R_OPEN_GUARD: u8 = 2;
pub(crate) const R_OVERFLOW: u8 = 3;
pub(crate) const R_SHADER_WRITES: u8 = 4;
pub(crate) const R_TOO_LARGE: u8 = 5;
pub(crate) const R_REMAP: u8 = 6;
pub(crate) const R_UNGUARDED: u8 = 7;
pub(crate) const R_NO_BASELINE: u8 = 8;
pub(crate) const R_BASELINE_UNCERTAIN: u8 = 9;
pub(crate) const R_DISTURBED: u8 = 10;

/// A slot's tracking class, re-evaluated at every observation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EpochState {
    /// Every covered page is fully tracked and settled; the epoch verdict
    /// is meaningful.
    Tracked,
    /// Known partial coverage (shader writes landed in the range in the
    /// window); the epoch verdict may miss those.
    Partial,
    /// Known partial coverage (blocks with no guard: their writes are found
    /// only by asking); the epoch verdict may miss those.
    Fallback,
    /// A remap consumed the slot's range: coverage must be re-registered.
    Invalidated,
    /// Cannot be determined or cannot be trusted.
    Uncertain,
}

impl EpochState {
    const fn ix(self) -> usize {
        match self {
            EpochState::Tracked => 0,
            EpochState::Partial => 1,
            EpochState::Fallback => 2,
            EpochState::Invalidated => 3,
            EpochState::Uncertain => 4,
        }
    }
}

/// The outcome of one shadow comparison.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ShadowClass {
    /// Both mechanisms agree (both clean, or both dirty).
    Agreement,
    /// The epoch found a change the fingerprint's sample did not: the change
    /// may lie outside the sampled 16 KiB windows, or the epoch noted a
    /// write that did not change the sampled bytes. Not an error by itself.
    EpochOnly,
    /// The fingerprint found a change the epoch did not: a potential missed
    /// write. The critical class; the slot falls back and is diagnosed.
    PotentialMiss,
    /// The two cannot be compared (unqualified slot, no snapshot, a
    /// disturbed observation window, an overflow). Counted separately: it
    /// proves neither correctness nor an epoch error.
    NotComparable,
}

impl ShadowClass {
    const fn ix(self) -> usize {
        match self {
            ShadowClass::Agreement => 0,
            ShadowClass::EpochOnly => 1,
            ShadowClass::PotentialMiss => 2,
            ShadowClass::NotComparable => 3,
        }
    }
}

/// The epoch verdict for one observation.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Clean,
    Dirty,
    Uncertain,
}

/// What is kept per slot (diagnostic state only).
struct SlotShadow {
    /// The range of pages the baseline was taken of.
    first: u64,
    last: u64,
    /// The asking number the last upload snapshot stands at (0: none).
    taken: u64,
    /// The slot's write generation the state belongs to. Slot indices are
    /// recycled (a freed slot's index is handed to the next texture), so
    /// the index alone cannot tell one texture from another: a reused index
    /// with the same page range would otherwise inherit the old texture's
    /// baseline. A mismatch means a new identity and resets the state.
    write: u64,
    state: EpochState,
    reason: u8,
    /// The [`crate::descriptor::host::page_written_gen`] seen last.
    seen_gen: u64,
    /// Frame of the last observation (0: never).
    frame: u64,
    /// The baseline was captured and has not been validated yet (the upload's
    /// copy runs at submission, after the pass; the next look is the first
    /// point the epochs can say whether it was disturbed).
    baseline_pending: bool,
    baseline_valid: bool,
    /// A remap invalidated the range since the last observation (logged,
    /// then cleared).
    remap: bool,
}

impl SlotShadow {
    fn new(first: u64, last: u64) -> Self {
        Self {
            first,
            last,
            taken: 0,
            write: 0,
            state: EpochState::Tracked,
            reason: R_NONE,
            seen_gen: 0,
            frame: 0,
            baseline_pending: false,
            baseline_valid: false,
            remap: false,
        }
    }

    /// Resets the tracking state for a new texture at this index (the write
    /// generation differs from the one the state belongs to).
    fn reidentify(&mut self, write: u64, frame: u64) {
        self.taken = 0;
        self.write = write;
        self.baseline_pending = false;
        self.baseline_valid = false;
        self.remap = false;
        self.seen_gen = crate::descriptor::host::page_written_gen();
        self.frame = frame;
    }
}

fn table() -> &'static Mutex<HashMap<u32, SlotShadow>> {
    static TABLE: std::sync::OnceLock<Mutex<HashMap<u32, SlotShadow>>> =
        std::sync::OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

thread_local! {
    /// Per-page epochs read before an observed operation (disturbance check).
    static PRE: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    /// Zeroed slice for `epochs_all_within`'s `taken` (the version floor
    /// travels in `ranged`); reused, never written.
    static ZERO: RefCell<Vec<std::sync::atomic::AtomicU64>> =
        const { RefCell::new(Vec::new()) };
}

static OBSERVED: AtomicU64 = AtomicU64::new(0);
static BY_STATE: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
static BY_CLASS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static EPOCH_CHECKS: AtomicU64 = AtomicU64::new(0);
static EPOCH_NANOS: AtomicU64 = AtomicU64::new(0);
static SHADOW_NANOS: AtomicU64 = AtomicU64::new(0);
static DISTURBED: AtomicU64 = AtomicU64::new(0);
static BASELINES: AtomicU64 = AtomicU64::new(0);
static BASELINE_CONFIRMED: AtomicU64 = AtomicU64::new(0);
static BASELINE_UNCERTAIN: AtomicU64 = AtomicU64::new(0);
static DIVERGENCE_LOGGED: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Whether the diagnostic shadow comparison runs (`VICTORY_TEXTURE_EPOCH`).
pub(crate) fn on() -> bool {
    #[cfg(test)]
    {
        if FORCED.load(Relaxed) {
            return true;
        }
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_TEXTURE_EPOCH").is_some_and(|v| v == "shadow"))
}

/// Tests: turns the shadow comparison on regardless of the switch.
#[cfg(test)]
pub(crate) fn force_on() {
    FORCED.store(true, Relaxed);
}

#[cfg(test)]
static FORCED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `[at, at + len)` as whole 64 KiB pages, half-open `[first, last)`.
/// `None`: empty, an address overflow, or past the epoch table's pages —
/// such a range is `Uncertain`, never `Clean`.
pub(crate) fn range(at: u64, len: u64) -> Option<(u64, u64)> {
    if len == 0 {
        return None;
    }
    let end = at.checked_add(len)?;
    let first = at / PAGE;
    let last = end.div_ceil(PAGE);
    if last > watch::EPOCH_MAX_PAGES as u64 {
        return None;
    }
    Some((first, last))
}

fn qualify(
    settled: bool,
    unguarded: bool,
    landed: bool,
    overflow_changed: bool,
    too_large: bool,
) -> (EpochState, u8) {
    if !settled {
        return (EpochState::Uncertain, R_OPEN_GUARD);
    }
    if overflow_changed {
        return (EpochState::Uncertain, R_OVERFLOW);
    }
    if too_large {
        return (EpochState::Uncertain, R_TOO_LARGE);
    }
    if landed {
        return (EpochState::Partial, R_SHADER_WRITES);
    }
    if unguarded {
        return (EpochState::Fallback, R_UNGUARDED);
    }
    (EpochState::Tracked, R_NONE)
}

fn classify(verdict: Verdict, fingerprint_dirty: bool) -> ShadowClass {
    match (verdict, fingerprint_dirty) {
        (Verdict::Clean, false) | (Verdict::Dirty, true) => ShadowClass::Agreement,
        (Verdict::Dirty, false) => ShadowClass::EpochOnly,
        (Verdict::Clean, true) => ShadowClass::PotentialMiss,
        (Verdict::Uncertain, _) => ShadowClass::NotComparable,
    }
}

/// What [`watch::epochs_all_within`] says of `[first, last)` against the
/// version floor `taken`: `false` is a write since the snapshot. The `taken`
/// slice is a reused zeroed buffer; the floor travels in `ranged`.
fn epochs_check(first: u64, last: u64, taken: u64) -> bool {
    let pages = (last - first) as usize;
    ZERO.with(|zero| {
        let mut zero = zero.borrow_mut();
        zero.resize_with(pages, || std::sync::atomic::AtomicU64::new(0));
        watch::epochs_all_within(first as usize, last as usize, &zero, taken)
    })
}

fn evict(map: &mut HashMap<u32, SlotShadow>, frame: u64) {
    if map.len() < MAX_ENTRIES {
        return;
    }
    map.retain(|_, e| frame.saturating_sub(e.frame) < ENTRY_AGE);
}

/// A snapshot taken when the pass records an upload: the asking number the
/// copied state stands at. The copy itself runs at submission (after the
/// pass), so the snapshot is validated at the slot's next look: if any
/// covered page's epoch has moved since, the snapshot was disturbed and is
/// `Uncertain` — never trusted as clean. An unsettled range, an
/// un-normalizable range, or one beyond the snapshot cap is not snapshotted
/// at all.
pub(crate) fn capture_baseline(index: u32, at: u64, len: u64, write: u64, frame: u64) {
    if !on() {
        return;
    }
    let mut map = table().lock().unwrap_or_else(|e| e.into_inner());
    evict(&mut map, frame);
    let e = map.entry(index).or_insert_with(|| SlotShadow::new(0, 0));
    // A recycled index is a new texture: its state is not the old one's.
    if e.write != write {
        e.reidentify(write, frame);
    }
    let (first, last, state, reason, taken) = match range(at, len) {
        Some((first, last)) if last - first > MAX_SNAPSHOT_PAGES => {
            (0, 0, EpochState::Uncertain, R_TOO_LARGE, 0)
        }
        Some((first, last))
            if !watch::range_settled(first as usize, last as usize) =>
        {
            (first, last, EpochState::Uncertain, R_OPEN_GUARD, 0)
        }
        // The floor is the committed watermark, not the asking counter: the
        // counter is bumped before the epoch is published, so flooring at
        // it could stand at a number a write published just after the
        // snapshot also holds, and that write would go unnoticed.
        Some((first, last)) => {
            (first, last, EpochState::Tracked, R_NONE, watch::epoch_published())
        }
        None => (0, 0, EpochState::Uncertain, R_BAD_RANGE, 0),
    };
    e.first = first;
    e.last = last;
    e.taken = taken;
    e.baseline_pending = taken != 0;
    e.baseline_valid = false;
    e.state = state;
    e.reason = reason;
    e.frame = frame;
    e.seen_gen = crate::descriptor::host::page_written_gen();
    e.remap = false;
    if taken != 0 {
        BASELINES.fetch_add(1, Relaxed);
    }
}

/// A slot's range was remapped: its epoch coverage is stale until it is
/// re-registered at its next look.
pub(crate) fn mark_invalidated(slots: &[u32]) {
    if !on() {
        return;
    }
    let mut map = table().lock().unwrap_or_else(|e| e.into_inner());
    for &index in slots {
        if let Some(e) = map.get_mut(&index) {
            e.state = EpochState::Invalidated;
            e.reason = R_REMAP;
            e.remap = true;
            e.taken = 0;
            e.baseline_pending = false;
            e.baseline_valid = false;
        }
    }
}

/// What one observation starts with: the range, its qualification, and the
/// per-page epoch snapshot taken before the fingerprint sample.
pub(crate) struct Observe {
    pub(crate) index: u32,
    pub(crate) first: u64,
    pub(crate) last: u64,
    /// The slot's write generation (identity: a recycled index is a new
    /// texture).
    pub(crate) write: u64,
    pub(crate) state: EpochState,
    pub(crate) reason: u8,
    /// Pages in the pre-snapshot (0: none, so stability cannot be proven).
    pub(crate) pre: usize,
    pub(crate) settled: bool,
    pub(crate) epoch_before: u64,
}

/// Prepares the observation of slot `index`'s `[at, at + len)` before the
/// fingerprint is sampled. `None`: shadow off.
pub(crate) fn observe_begin(index: u32, at: u64, len: u64, write: u64, frame: u64) -> Option<Observe> {
    if !on() {
        return None;
    }
    let began = Instant::now();
    let epoch_before = watch::asking_now();
    let obs = match range(at, len) {
        None => Observe {
            index,
            first: 0,
            last: 0,
            write,
            state: EpochState::Uncertain,
            reason: R_BAD_RANGE,
            pre: 0,
            settled: false,
            epoch_before,
        },
        Some((first, last)) => {
            let pages = last - first;
            let settled = watch::range_settled(first as usize, last as usize);
            let too_large = pages > MAX_SNAPSHOT_PAGES;
            let (overflow_changed, entry_frame) = {
                let map = table().lock().unwrap_or_else(|e| e.into_inner());
                map.get(&index).map_or(
                    (false, 0),
                    |e| {
                        if e.write != write {
                            // A recycled index: no prior state to compare.
                            (false, 0)
                        } else {
                            (crate::descriptor::host::page_written_gen() != e.seen_gen, e.frame)
                        }
                    },
                )
            };
            let landed = if too_large {
                false
            } else {
                let window = if entry_frame == 0 {
                    120
                } else {
                    frame.saturating_sub(entry_frame)
                };
                window > 0 && window <= 400 && watch::landed_lately(at as usize, len as usize, window)
            };
            let unguarded = !too_large && watch::any_unguarded(first as usize, last as usize);
            let (state, reason) = qualify(settled, unguarded, landed, overflow_changed, too_large);
            let pre = if pages <= MAX_SNAPSHOT_PAGES {
                PRE.with(|pre| {
                    let mut pre = pre.borrow_mut();
                    pre.clear();
                    pre.resize(pages as usize, 0);
                    for page in first..last {
                        pre[(page - first) as usize] = watch::epoch_now(page as usize);
                    }
                    pre.len()
                })
            } else {
                0
            };
            Observe {
                index,
                first,
                last,
                write,
                state,
                reason,
                pre,
                settled,
                epoch_before,
            }
        }
    };
    SHADOW_NANOS.fetch_add(began.elapsed().as_nanos() as u64, Relaxed);
    Some(obs)
}

/// Finishes the observation started by [`observe_begin`] with the
/// fingerprint's verdict (`looked` against the last sample `print`), and
/// classifies the comparison. Returns the class (for tests and callers).
pub(crate) fn observe_end(obs: Observe, looked: u64, print: u64, frame: u64) -> ShadowClass {
    if !on() {
        return ShadowClass::NotComparable;
    }
    let began = Instant::now();
    let fingerprint_dirty = looked != print;
    OBSERVED.fetch_add(1, Relaxed);
    BY_STATE[obs.state.ix()].fetch_add(1, Relaxed);

    // A page's epoch that moved during the sample is a write noted while the
    // fingerprint was taken: the sample is not comparable. No snapshot (a
    // range beyond the cap) cannot prove stability either.
    let disturbed = match obs.pre {
        0 => true,
        pages => PRE.with(|pre| {
            let pre = pre.borrow();
            let mut moved = false;
            for page in obs.first..obs.first + pages as u64 {
                if watch::epoch_now(page as usize) != pre[(page - obs.first) as usize] {
                    moved = true;
                    break;
                }
            }
            moved
        }),
    };
    if disturbed {
        DISTURBED.fetch_add(1, Relaxed);
    }

    let (class, reason, remap) = {
        let mut map = table().lock().unwrap_or_else(|e| e.into_inner());
        evict(&mut map, frame);
        let e = map.entry(obs.index).or_insert_with(|| SlotShadow::new(obs.first, obs.last));
        // A recycled index is a new texture: its state is not the old one's.
        if e.write != obs.write {
            e.reidentify(obs.write, frame);
        }
        if (e.first, e.last) != (obs.first, obs.last) {
            // Not the range the baseline was taken of.
            e.taken = 0;
            e.baseline_pending = false;
            e.baseline_valid = false;
            e.first = obs.first;
            e.last = obs.last;
        }
        let remap = e.remap;
        e.remap = false;
        e.frame = frame;
        e.seen_gen = crate::descriptor::host::page_written_gen();
        e.state = obs.state;
        e.reason = obs.reason;

        let (verdict, reason) = if obs.state != EpochState::Tracked {
            (Verdict::Uncertain, obs.reason)
        } else if e.baseline_pending {
            // The upload's copy runs at submission, after the snapshot: the
            // next look is the first point the epochs can say whether it was
            // disturbed. Clean: the snapshot stands. Dirty: it may have been
            // taken across a write, and is not trusted.
            if epochs_check(obs.first, obs.last, e.taken) {
                e.baseline_pending = false;
                e.baseline_valid = true;
                BASELINE_CONFIRMED.fetch_add(1, Relaxed);
                (Verdict::Clean, R_NONE)
            } else {
                e.baseline_pending = false;
                e.baseline_valid = false;
                BASELINE_UNCERTAIN.fetch_add(1, Relaxed);
                (Verdict::Uncertain, R_BASELINE_UNCERTAIN)
            }
        } else if disturbed {
            (Verdict::Uncertain, R_DISTURBED)
        } else if e.taken != 0 && e.baseline_valid {
            let began = Instant::now();
            let dirty = !epochs_check(obs.first, obs.last, e.taken);
            EPOCH_NANOS.fetch_add(began.elapsed().as_nanos() as u64, Relaxed);
            EPOCH_CHECKS.fetch_add(1, Relaxed);
            if dirty {
                (Verdict::Dirty, R_NONE)
            } else {
                (Verdict::Clean, R_NONE)
            }
        } else {
            (Verdict::Uncertain, R_NO_BASELINE)
        };
        (classify(verdict, fingerprint_dirty), reason, remap)
    };

    BY_CLASS[class.ix()].fetch_add(1, Relaxed);
    if class != ShadowClass::Agreement {
        log_divergence(&obs, class, reason, fingerprint_dirty, disturbed, remap, frame);
    }
    SHADOW_NANOS.fetch_add(began.elapsed().as_nanos() as u64, Relaxed);
    class
}

fn log_divergence(
    obs: &Observe,
    class: ShadowClass,
    reason: u8,
    fingerprint_dirty: bool,
    disturbed: bool,
    remap: bool,
    frame: u64,
) {
    let logged = DIVERGENCE_LOGGED[class.ix()].fetch_add(1, Relaxed);
    if logged < DIVERGENCE_LOG_MOST {
        tracing::warn!(
            slot = obs.index,
            first = obs.first,
            last = obs.last,
            state = format!("{:?}", obs.state),
            reason,
            epoch_before = obs.epoch_before,
            epoch_after = watch::asking_now(),
            settled = obs.settled,
            remap,
            open_write = !obs.settled,
            class = format!("{:?}", class),
            fallback_reason = reason,
            fingerprint_dirty,
            disturbed,
            frame,
            "epoch shadow divergence",
        );
    }
}

/// The counters, on the shadow pass's own cadence. Cheap: one atomic load
/// per counter, no per-slot work.
pub(crate) fn report(frame: u64) {
    if !on() {
        return;
    }
    static LAST: AtomicU64 = AtomicU64::new(0);
    let last = LAST.load(Relaxed);
    if frame.saturating_sub(last) < REPORT_EVERY {
        return;
    }
    if LAST.compare_exchange(last, frame, Relaxed, Relaxed).is_err() {
        return;
    }
    let (entries, taken_pages) = {
        let map = table().lock().unwrap_or_else(|e| e.into_inner());
        (
            map.len() as u64,
            map.values()
                .filter(|e| e.taken != 0)
                .map(|e| e.last - e.first)
                .sum::<u64>(),
        )
    };
    tracing::info!(
        observed = OBSERVED.load(Relaxed),
        tracked = BY_STATE[0].load(Relaxed),
        partial = BY_STATE[1].load(Relaxed),
        fallback = BY_STATE[2].load(Relaxed),
        invalidated = BY_STATE[3].load(Relaxed),
        uncertain = BY_STATE[4].load(Relaxed),
        agreement = BY_CLASS[0].load(Relaxed),
        epoch_only = BY_CLASS[1].load(Relaxed),
        potential_miss = BY_CLASS[2].load(Relaxed),
        not_comparable = BY_CLASS[3].load(Relaxed),
        epoch_checks = EPOCH_CHECKS.load(Relaxed),
        epoch_nanos = EPOCH_NANOS.load(Relaxed),
        shadow_nanos = SHADOW_NANOS.load(Relaxed),
        disturbed = DISTURBED.load(Relaxed),
        baselines = BASELINES.load(Relaxed),
        baseline_confirmed = BASELINE_CONFIRMED.load(Relaxed),
        baseline_uncertain = BASELINE_UNCERTAIN.load(Relaxed),
        entries,
        taken_pages,
        overflows = crate::descriptor::host::page_written_overflows(),
        "epoch shadow",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shadow switch is an environment variable read once; the tests
    /// force it on directly.
    ///
    /// The shadow's diagnostics share process-global state with the runtime's
    /// watch bookkeeping — the `EPOCH_PUBLISHED` watermark, the
    /// `PAGE_WRITTEN_GEN` generation, the guards, the journal and the
    /// per-page epoch table. A test that publishes or bumps those counters
    /// would race a concurrent test's snapshot, so every test that reads or
    /// mutates them takes this lock first; the suite is then deterministic
    /// under the default parallel harness.
    fn shadow() -> std::sync::MutexGuard<'static, ()> {
        static SERIALIZE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        force_on();
        SERIALIZE.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn rng(at: u64, len: u64) -> (u64, u64) {
        range(at, len).expect("a range")
    }

    #[test]
    fn range_is_half_open_whole_pages() {
        // One whole page.
        assert_eq!(rng(0, PAGE), (0, 1));
        // Ends in the middle of a page: the last page is covered.
        assert_eq!(rng(PAGE, 0x1000), (1, 2));
        assert_eq!(rng(0x1234, 0x100), (0, 1));
        // Partial start, partial end, several pages.
        assert_eq!(rng(0x1000, 0x20000), (0, 3));
        assert_eq!(rng(0x10000 + 0x8000, 0x10000), (1, 3));
    }

    #[test]
    fn range_rejects_the_bad_ones() {
        assert_eq!(range(0, 0), None);
        // Address overflow: no wrapping arithmetic.
        assert_eq!(range(u64::MAX - 1, 2), None);
        // Past the epoch table's pages.
        assert_eq!(range((watch::EPOCH_MAX_PAGES as u64 + 1) * PAGE, PAGE), None);
    }

    #[test]
    fn classify_matches_the_table() {
        assert_eq!(classify(Verdict::Clean, false), ShadowClass::Agreement);
        assert_eq!(classify(Verdict::Dirty, true), ShadowClass::Agreement);
        assert_eq!(classify(Verdict::Dirty, false), ShadowClass::EpochOnly);
        assert_eq!(classify(Verdict::Clean, true), ShadowClass::PotentialMiss);
        assert_eq!(classify(Verdict::Uncertain, false), ShadowClass::NotComparable);
        assert_eq!(classify(Verdict::Uncertain, true), ShadowClass::NotComparable);
    }

    #[test]
    fn qualify_prefers_uncertain_then_partial_then_fallback() {
        // An open guard outranks everything.
        assert_eq!(qualify(false, false, false, false, false), (EpochState::Uncertain, R_OPEN_GUARD));
        // An overflow makes the epoch check untrustworthy.
        assert_eq!(qualify(true, false, false, true, false), (EpochState::Uncertain, R_OVERFLOW));
        assert_eq!(qualify(true, false, false, false, true), (EpochState::Uncertain, R_TOO_LARGE));
        // Shader writes: known partial.
        assert_eq!(qualify(true, false, true, false, false), (EpochState::Partial, R_SHADER_WRITES));
        // No guard: writes found only by asking.
        assert_eq!(qualify(true, true, false, false, false), (EpochState::Fallback, R_UNGUARDED));
        assert_eq!(qualify(true, false, false, false, false), (EpochState::Tracked, R_NONE));
    }

    /// A guarded, owned range of one page, noted once so the asking counter
    /// stands above 0.
    fn tracked_range(slot: u32, at: u64) {
        watch::test_guard(at as usize, (at + PAGE) as usize);
        assert!(watch::own(at as usize, PAGE as usize));
        watch::owner_wrote(at as usize, PAGE as usize);
        capture_baseline(slot, at, PAGE, 1, 1);
    }

    #[test]
    fn clean_slot_agrees() {
        let _guard = shadow();
        let at = 0x1_0000_0000;
        tracked_range(1, at);
        let obs = observe_begin(1, at, PAGE, 1, 2).expect("observed");
        assert_eq!(obs.state, EpochState::Tracked);
        // The baseline is pending: validated clean, and with an unchanged
        // fingerprint the comparison agrees.
        let class = observe_end(obs, 0x1234, 0x1234, 2);
        assert_eq!(class, ShadowClass::Agreement);
    }

    #[test]
    fn write_after_the_snapshot_is_epoch_only() {
        let _guard = shadow();
        let at = 0x2_0000_0000;
        tracked_range(2, at);
        // The baseline is validated at the first look (clean).
        let obs = observe_begin(2, at, PAGE, 1, 2).expect("observed");
        let class = observe_end(obs, 0x1234, 0x1234, 2);
        assert_eq!(class, ShadowClass::Agreement);
        // A write after that: the epoch finds it, the fingerprint's sample
        // does not.
        watch::owner_wrote(at as usize, PAGE as usize);
        let obs = observe_begin(2, at, PAGE, 1, 3).expect("observed");
        let class = observe_end(obs, 0x1234, 0x1234, 3);
        assert_eq!(class, ShadowClass::EpochOnly);
    }

    #[test]
    fn write_the_fingerprint_sees_but_the_epoch_misses_is_a_potential_miss() {
        let _guard = shadow();
        let at = 0x3_0000_0000;
        tracked_range(3, at);
        let obs = observe_begin(3, at, PAGE, 1, 2).expect("observed");
        let class = observe_end(obs, 0x1234, 0x1234, 2);
        assert_eq!(class, ShadowClass::Agreement);
        // The epoch table's page for this range is cleared behind the
        // slot's back (as an untracked write path would): the fingerprint
        // sample changes, the epoch verdict stays clean.
        crate::watch::clear_epoch_for_test(at as usize / watch::PAGE);
        let obs = observe_begin(3, at, PAGE, 1, 3).expect("observed");
        let class = observe_end(obs, 0x9999, 0x1234, 3);
        assert_eq!(class, ShadowClass::PotentialMiss);
    }

    #[test]
    fn write_during_the_sample_is_not_comparable() {
        let _guard = shadow();
        let at = 0x4_0000_0000;
        tracked_range(4, at);
        let obs = observe_begin(4, at, PAGE, 1, 2).expect("observed");
        // The write is noted between the snapshot and the verdict: the
        // sample window was disturbed.
        watch::owner_wrote(at as usize, PAGE as usize);
        let class = observe_end(obs, 0x1234, 0x1234, 2);
        assert_eq!(class, ShadowClass::NotComparable);
    }

    #[test]
    fn unsettled_range_is_uncertain() {
        let _guard = shadow();
        let at = 0x5_0000_0000;
        watch::test_guard(at as usize, (at + PAGE) as usize);
        // A write in mid-fault: the block is being opened, its notes are not
        // settled, and the range cannot be snapshotted.
        watch::test_unsettled_at(at as usize);
        let obs = observe_begin(5, at, PAGE, 1, 2).expect("observed");
        assert_eq!(obs.state, EpochState::Uncertain);
        assert_eq!(obs.reason, R_OPEN_GUARD);
        let class = observe_end(obs, 0x1234, 0x1234, 2);
        assert_eq!(class, ShadowClass::NotComparable);
        // ...and such a range is not snapshotted either.
        capture_baseline(5, at, PAGE, 1, 3);
        {
            let map = table().lock().unwrap_or_else(|e| e.into_inner());
            let e = map.get(&5).expect("entry");
            assert_eq!(e.state, EpochState::Uncertain);
            assert_eq!(e.reason, R_OPEN_GUARD);
            assert_eq!(e.taken, 0);
        }
    }

    #[test]
    fn overflow_generation_makes_the_slot_uncertain() {
        let _guard = shadow();
        let at = 0x6_0000_0000;
        tracked_range(6, at);
        let obs = observe_begin(6, at, PAGE, 1, 2).expect("observed");
        let class = observe_end(obs, 0x1234, 0x1234, 2);
        assert_eq!(class, ShadowClass::Agreement);
        // The PAGE_WRITTEN queue is cleared for overflow: a slot that has
        // not looked since cannot trust its epoch check alone.
        crate::descriptor::host::PAGE_WRITTEN_GEN.fetch_add(1, std::sync::atomic::Ordering::Release);
        let obs = observe_begin(6, at, PAGE, 1, 3).expect("observed");
        assert_eq!(obs.state, EpochState::Uncertain);
        assert_eq!(obs.reason, R_OVERFLOW);
        let class = observe_end(obs, 0x1234, 0x1234, 3);
        assert_eq!(class, ShadowClass::NotComparable);
    }

    #[test]
    fn remap_invalidates_until_re_registered() {
        let _guard = shadow();
        let at = 0x7_0000_0000;
        tracked_range(7, at);
        mark_invalidated(&[7]);
        {
            let map = table().lock().unwrap_or_else(|e| e.into_inner());
            let e = map.get(&7).expect("entry");
            assert_eq!(e.state, EpochState::Invalidated);
            assert_eq!(e.reason, R_REMAP);
            assert_eq!(e.taken, 0);
        }
        // The next look re-qualifies the range but has no baseline yet.
        let obs = observe_begin(7, at, PAGE, 1, 2).expect("observed");
        let class = observe_end(obs, 0x1234, 0x1234, 2);
        assert_eq!(class, ShadowClass::NotComparable);
    }

    #[test]
    fn no_baseline_is_not_comparable() {
        let _guard = shadow();
        let at = 0x8_0000_0000;
        watch::test_guard(at as usize, (at + PAGE) as usize);
        let obs = observe_begin(8, at, PAGE, 1, 2).expect("observed");
        assert_eq!(obs.state, EpochState::Tracked);
        let class = observe_end(obs, 0x1234, 0x1234, 2);
        assert_eq!(class, ShadowClass::NotComparable);
    }

    #[test]
    fn bad_range_is_uncertain_never_clean() {
        let _guard = shadow();
        let obs = observe_begin(9, 0, 0, 1, 2).expect("observed");
        assert_eq!(obs.state, EpochState::Uncertain);
        assert_eq!(obs.reason, R_BAD_RANGE);
        let class = observe_end(obs, 0x1234, 0x1234, 2);
        assert_eq!(class, ShadowClass::NotComparable);
    }

    #[test]
    fn multi_page_range_and_many_slots_share_the_pages() {
        let _guard = shadow();
        let at = 0x9_0000_0000;
        // Two pages, two slots over the same pages.
        watch::test_guard(at as usize, (at + 2 * PAGE) as usize);
        assert!(watch::own(at as usize, 2 * PAGE as usize));
        watch::owner_wrote(at as usize, 2 * PAGE as usize);
        capture_baseline(10, at, 2 * PAGE, 1, 1);
        capture_baseline(11, at, 2 * PAGE, 1, 1);
        for slot in [10, 11] {
            let obs = observe_begin(slot, at, 2 * PAGE, 1, 2).expect("observed");
            let class = observe_end(obs, 0x1234, 0x1234, 2);
            assert_eq!(class, ShadowClass::Agreement, "slot {slot}");
        }
        // A write to the last page of the range: both slots see it dirty.
        watch::owner_wrote(at as usize + PAGE as usize, PAGE as usize);
        for slot in [10, 11] {
            let obs = observe_begin(slot, at, 2 * PAGE, 1, 3).expect("observed");
            let class = observe_end(obs, 0x1234, 0x1234, 3);
            assert_eq!(class, ShadowClass::EpochOnly, "slot {slot}");
        }
    }

    #[test]
    fn disturbed_baseline_is_not_trusted() {
        let _guard = shadow();
        let at = 0xa_0000_0000;
        tracked_range(12, at);
        // The write lands between the snapshot and the validation look: the
        // baseline may have been taken across it and is not trusted.
        watch::owner_wrote(at as usize, PAGE as usize);
        let obs = observe_begin(12, at, PAGE, 1, 2).expect("observed");
        let class = observe_end(obs, 0x1234, 0x1234, 2);
        assert_eq!(class, ShadowClass::NotComparable);
        {
            let map = table().lock().unwrap_or_else(|e| e.into_inner());
            let e = map.get(&12).expect("entry");
            assert!(!e.baseline_valid);
            assert!(!e.baseline_pending);
        }
        // The next upload takes a fresh baseline, and the epoch finds the
        // write the fingerprint's sample also finds: agreement.
        capture_baseline(12, at, PAGE, 1, 3);
        let obs = observe_begin(12, at, PAGE, 1, 4).expect("observed");
        let class = observe_end(obs, 0x9999, 0x9999, 4);
        assert_eq!(class, ShadowClass::Agreement);
    }

    #[test]
    fn publication_race_does_not_floor_at_an_unpublished_asking() {
        let _guard = shadow();
        let at = 0xb_0000_0000;
        watch::test_guard(at as usize, (at + PAGE) as usize);
        assert!(watch::own(at as usize, PAGE as usize));
        // The writer bumps the asking counter but has not published the
        // epoch yet: the counter stands ahead of the committed watermark.
        let n = watch::test_ask_bump_only();
        assert!(watch::asking_now() >= n);
        // The snapshot floors at the committed watermark, not the counter,
        // so the unpublished asking number cannot become the floor.
        capture_baseline(13, at, PAGE, 1, 1);
        let taken = {
            let map = table().lock().unwrap_or_else(|e| e.into_inner());
            let e = map.get(&13).expect("entry");
            assert!(e.taken <= watch::epoch_published());
            assert!(e.baseline_pending);
            e.taken
        };
        // The writer publishes the epoch at a number above the floor, after
        // the snapshot: the epoch check must find it — never clean.
        watch::owner_wrote(at as usize, PAGE as usize);
        let (first, last) = rng(at, PAGE);
        let mut floor = [std::sync::atomic::AtomicU64::new(taken)];
        assert!(
            !watch::epochs_all_within(first as usize, last as usize, &mut floor, 0),
            "a write published after the snapshot must not read as clean"
        );
        // And the shadow's own deferred validation refuses to confirm it.
        let obs = observe_begin(13, at, PAGE, 1, 2).expect("observed");
        let class = observe_end(obs, 0x1234, 0x1234, 2);
        assert_eq!(class, ShadowClass::NotComparable);
        {
            let map = table().lock().unwrap_or_else(|e| e.into_inner());
            let e = map.get(&13).expect("entry");
            assert!(!e.baseline_valid);
            assert!(!e.baseline_pending);
        }
    }

    #[test]
    fn reused_slot_index_with_the_same_range_is_a_new_identity() {
        let _guard = shadow();
        let at = 0xc_0000_0000;
        watch::test_guard(at as usize, (at + PAGE) as usize);
        assert!(watch::own(at as usize, PAGE as usize));
        watch::owner_wrote(at as usize, PAGE as usize);
        // Texture A at slot 14: baseline taken and validated clean.
        capture_baseline(14, at, PAGE, 7, 1);
        let obs = observe_begin(14, at, PAGE, 7, 2).expect("observed");
        assert_eq!(observe_end(obs, 0x1234, 0x1234, 2), ShadowClass::Agreement);
        // The index is recycled for texture B, staged at the same range. B
        // has no baseline of its own: the old one must not be inherited,
        // even though the page range is unchanged.
        let obs = observe_begin(14, at, PAGE, 9, 3).expect("observed");
        assert_eq!(
            observe_end(obs, 0x1234, 0x1234, 3),
            ShadowClass::NotComparable
        );
        {
            let map = table().lock().unwrap_or_else(|e| e.into_inner());
            let e = map.get(&14).expect("entry");
            assert_eq!(e.write, 9);
            assert_eq!(e.taken, 0);
            assert!(!e.baseline_valid);
        }
    }

    #[test]
    fn watermark_excludes_unpublished_numbers_and_detects_later_publish() {
        let _guard = shadow();
        let at = 0xd_0000_0000;
        watch::test_guard(at as usize, (at + PAGE) as usize);
        assert!(watch::own(at as usize, PAGE as usize));
        // A number is consumed with no epoch published for it (as the
        // read-only asking paths do): the asking counter stands ahead of the
        // watermark, and the watermark does not stand at the consumed number.
        let consumed = watch::test_ask_bump_only();
        assert!(watch::asking_now() >= consumed);
        // The snapshot floors at the committed watermark, never at the
        // consumed (unpublished) number — so a later publish of a higher
        // number can never be read as already covered by the snapshot.
        capture_baseline(15, at, PAGE, 1, 1);
        let floor = {
            let map = table().lock().unwrap_or_else(|e| e.into_inner());
            let e = map.get(&15).expect("entry");
            assert!(e.taken <= watch::epoch_published());
            e.taken
        };
        // A writer publishes a higher epoch (the "Writer B" of the scenario):
        // the baseline floor, below it, must find the write — the snapshot
        // can never read it as clean, whatever the counter's head is.
        watch::owner_wrote(at as usize, PAGE as usize);
        assert!(watch::epoch_published() > floor);
        let (first, last) = rng(at, PAGE);
        let mut f = [std::sync::atomic::AtomicU64::new(floor)];
        assert!(
            !watch::epochs_all_within(first as usize, last as usize, &f, 0),
            "a publish after the snapshot must not read as clean"
        );
        // The deferred validation refuses to confirm the baseline as clean.
        let obs = observe_begin(15, at, PAGE, 1, 2).expect("observed");
        assert_eq!(observe_end(obs, 0x1234, 0x1234, 2), ShadowClass::NotComparable);
    }

    #[test]
    fn page_epoch_only_increases_never_coalesces() {
        let _guard = shadow();
        let at = 0xe_0000_0000;
        let page = at as usize / watch::PAGE;
        watch::test_guard(at as usize, (at + PAGE) as usize);
        assert!(watch::own(at as usize, PAGE as usize));
        // Two writes: the page's epoch stands at the later (higher) number.
        // Publication is serialized (no out-of-order publish can occur), and
        // a page's epoch never coalesces back down to an earlier number.
        watch::owner_wrote(at as usize, PAGE as usize);
        let e1 = watch::epoch_now(page);
        assert!(e1 > 0);
        watch::owner_wrote(at as usize, PAGE as usize);
        let e2 = watch::epoch_now(page);
        assert!(e2 > e1, "a page's epoch must not coalesce downward");
    }
}
