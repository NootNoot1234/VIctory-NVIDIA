//! The one hardware target this build is tuned for, and nothing else.
//!
//! This tree is built for a single rig and the paths that do not serve it
//! are switched off (see the README's *State*). The facts below are the
//! ones every part of the layer reads from here rather than asking the
//! system about, so that the tuning is explicit and reviewable:
//!
//! - **CPU**: Intel Xeon E5-2696 v3 (Haswell-EP), 14 physical cores,
//!   Hyper-Threading off, AVX2 / FMA3 / BMI2, no AVX-512. The compiler is
//!   pinned to `-C target-cpu=haswell` (`.cargo/config.toml`). There is no
//!   second class of core and no SMT sibling, so the core-placement code in
//!   [`crate::cores`] (V-Cache halves, fast/slow classes, a core carved out
//!   for the submitting thread) finds nothing to do here — which is the
//!   point: [`worker_threads`] caps every pool at the 14 physical cores so
//!   nothing oversubscribes them.
//! - **RAM**: 32 GB DDR4-2133, quad-channel: high bandwidth, high latency,
//!   a low clock. Cache misses and per-frame allocations are what this
//!   costs, so host memory is pooled and the CPU-visible staging offsets
//!   are aligned to [`CACHE_LINE`] ([`cache_align`]).
//! - **GPU**: AMD Radeon RX 6800 XT (RDNA 2 / Navi 21), 16 GB GDDR6. RDNA 2
//!   runs console waves of 64 lanes natively, so the translator is told
//!   [`WAVE_LANES`] and that the host is RDNA ([`apply_host_facts`]), which
//!   turns on the RDNA float rewrites and the native wave64 path instead of
//!   the 32-lane emulation. Its upscaler is AMD FSR 3.1 and nothing else
//!   ([`rdna2_only`]); DLSS, Streamline, MFG and FSR 4 are off.

/// The CPU's physical cores (Xeon E5-2696 v3, Hyper-Threading off).
pub const PHYSICAL_CORES: usize = 14;

/// The cache line the CPU's memory is aligned to (Haswell: 64 bytes).
pub const CACHE_LINE: usize = 64;

/// The GPU's wave lane count (RDNA 2: 64, natively).
pub const WAVE_LANES: u32 = 64;

/// Whether this build serves the RDNA 2 target only: FSR 3.1 is the sole
/// upscaler, and the NVIDIA (DLSS / Streamline / MFG) and FSR 4 paths are
/// switched off at every entry point (the F1 menu, `victory play`, the
/// launcher's settings, the PC upscaler).
pub fn rdna2_only() -> bool {
    true
}

/// How many worker threads the layer may run at once: the physical cores,
/// with no room for an SMT sibling (there is none) and no oversubscription.
/// Threads a frame waits for, the translating pools and the landing pool all
/// take this, so the 14 cores are never asked to run more than 14 of ours.
pub fn worker_threads() -> usize {
    PHYSICAL_CORES
}

/// `n` rounded up to a multiple of the target's cache line. Host memory the
/// CPU walks (the texture staging pool's offsets, the arena's directory) is
/// placed at a multiple of this, so a hot structure does not share a cache
/// line with an unrelated one and a miss brings only what is asked for.
pub fn cache_align(n: usize) -> usize {
    n.next_multiple_of(CACHE_LINE)
}

/// Tells the shader translator what this host's GPU is, from the target's
/// facts rather than from the device's feature query. RDNA 2 runs 64-lane
/// waves natively, so the translator is given [`WAVE_LANES`] and the RDNA
/// float rewrites are on; the device's own `WaveLaneCountMax` agrees, but
/// this makes the target's choice explicit and independent of the driver's
/// reported numbers. Call once, where the host device is made
/// ([`crate::host`]).
pub fn apply_host_facts() {
    victory_shader::emit::set_host_max_wave(WAVE_LANES);
    victory_shader::emit::set_host_rdna(true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_is_fourteen_cores_and_a_sixty_four_byte_line() {
        assert_eq!(PHYSICAL_CORES, 14);
        assert_eq!(CACHE_LINE, 64);
        assert_eq!(WAVE_LANES, 64);
        assert!(rdna2_only());
    }

    #[test]
    fn workers_are_the_physical_cores_without_oversubscription() {
        assert_eq!(worker_threads(), PHYSICAL_CORES);
    }

    #[test]
    fn alignment_rounds_up_to_the_cache_line() {
        assert_eq!(cache_align(1), CACHE_LINE);
        assert_eq!(cache_align(CACHE_LINE), CACHE_LINE);
        assert_eq!(cache_align(CACHE_LINE + 1), 2 * CACHE_LINE);
        assert_eq!(cache_align(512), 512);
    }
}
