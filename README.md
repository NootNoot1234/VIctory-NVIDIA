# VIctory on RDNA 2 (FSR 3.1)

> **Reporting a problem?** Please attach **both** logs from the run that went
> wrong. Without them we can only guess. Paste `%LOCALAPPDATA%` into the address
> bar of File Explorer for the default paths below. With `VICTORY_HOME` set,
> look for `logs` there. `victory.exe config` shows the active `data_dir` for crash logs.
>
> 1. **The play log**, in `%LOCALAPPDATA%\victory\logs\`: the newest
>    `victory-nvidia-play-<date>-<time>-<number>.log` (from `victory.exe`) or
>    `victory-nvidia-<date>-<time>.log` (from the script launcher). The window
>    shows its path at the start, on the line `Log: ...`.
> 2. **The crash log**: `%LOCALAPPDATA%\VIctory\data\7952987A\crashes.log`, and,
>    if there is one from that run, the newest `victory-<date>-<time>-<number>.crash.log`
>    in `%LOCALAPPDATA%\VIctory\data\7952987A\temp\`.
>
> Also say which GPU, Windows version (10 or 11) and release you used.
>
> Many errors already have an answer in
> [docs/troubleshooting.md](docs/troubleshooting.md): look there first.

## Frame generation and the upscaler: what this build has

This build is tuned for **one RDNA 2 rig** (see
[State of this work](#state-of-this-work)). **DLSS, Streamline, MFG Unlocker and
FSR 4 are not in it.** The upscaler is the **title's own FidelityFX — FSR 3.1** —
and the only frame generation is **AMD FSR 3**.

| What you have | Upscaler | Frame generation | Limits |
| --- | --- | --- | --- |
| Any supported card (this build's target: RDNA 2) | **The title's own FSR 3.1** (its `ffxDispatch`, served by `victory_hle::modules::fidelityfx`) | **AMD FSR 3** | **2x at most** |
| No AMD FidelityFX files | The title's own FSR 3.1 | None | FSR 3 frame generation needs AMD's `amd_fidelityfx_framegeneration_dx12.dll` |

- **At every start the game tells you** what runs, and why not if it can't, at
  the top of the picture for the first 30 seconds (and in the console window).
- **F1 menu, FRAME GEN TYPE**: AUTO or FSR — both are AMD FSR 3 here. FRAME
  GENERATION switches it off or on.
- FSR 3 needs AMD's FidelityFX DLLs (`amd_fidelityfx_loader_dx12.dll` and
  `amd_fidelityfx_framegeneration_dx12.dll`, about 30 MB). They are AMD's and
  not part of this program. The first start of `victory.exe` with frame
  generation asked asks once whether to download them from AMD's own GitHub
  (the FidelityFX SDK); `victory.exe get-fsr` does it later, and
  `Get-AMD-FSR.cmd` does it for the script launcher. Each file is checked
  against the copy this fork was tested with, and only loaded with AMD's valid
  signature. A `fidelityfx` folder next to `victory.exe`, or
  `VICTORY_FIDELITYFX_DIR`, works too.
- The FSR 3.1 upscaler is the title's own FidelityFX path; it needs no NVIDIA
  files and no DLSS.

## State of this work (handoff)

This branch finishes the move to a **no-DLSS, FSR-3.1-only** build on a single
**RDNA 2** target. DLSS/Streamline/MFG/FSR 4 are out of every entry point; the
upscaler is the title's own FidelityFX (FSR 3.1) and frame generation is AMD
FSR 3.

**Active work is on the `beta` branch, carried by PR #9 (`beta` → `main`).**
That is where the gfx10 shader-translation batches (see
[Shader translation: batches on the `beta` branch](#shader-translation-batches-on-the-beta-branch-pr-9))
are committed and where they are tested: the build is made and run on this same
**RDNA 2 rig** (RX 6800 XT, Xeon E5-2696 v3, 32 GB DDR4-2133), and every batch is
checked in play against the picture before it is folded into `main`.

### Hardware assumptions (the one rig this is tuned for)

| Part | Value |
| --- | --- |
| GPU | **AMD Radeon RX 6800 XT** (RDNA 2, 256-bit, 16 GB) |
| CPU | **Xeon E5-2696 v3** — 14 physical cores, **no Hyper-Threading** (14 threads) |
| RAM | **32 GB DDR4-2133**, quad-channel |
| OS | Windows 10/11 x64, Shader Model 6.6 D3D12 runtime |
| Upscaler / frame gen | Title's own **FSR 3.1** / **AMD FSR 3** (2x) |

The layer's target facts live in one place, `crates/victory-gpu/src/target.rs`:
14 physical cores (the ceiling), a 64-byte cache line, **64-lane waves** (RDNA 2),
RDNA-2-only, `worker_threads()` = 14, `cache_align`, and `apply_host_facts()`
which the host and the replay/translate commands call. `.cargo/config.toml`
pins `target-cpu=haswell` (AVX2/FMA3/BMI2, no AVX-512) for this rig.

### What changed in this branch

Code:

- **DLSS is off at every entry point.** `streamline::Asked::from_env()` sets
  `dlss`, `framegen` and `present_hook` to off; `fsr4_requested()` /
  `enable_host_fsr4()` are stubs returning `false`; `fsr::asked_from_env()`
  accepts only `"1"` and `ml_requested()` is always `false`. Streamline's
  machinery stays in the tree (the ABI, the probe) but is never loaded.
- **FSR 3 frame generation no longer needs DLSS.** `streamline::init()` no
  longer gates `fsr_framegen` on `available.dlss`; the `fsr_needs_dlss` guard
  and its notice branch are gone. `upscale()` still notes the depth/motion
  inputs for FSR 3 at the present when DLSS is given up.
- **The F1 menu is FSR 3.1-only.** `host/menu.rs`: DLSS/MFG/FSR-4/preset items
  and notes deleted; `FSR_PATH = "VICTORY_FSR_PATH"` (`FSR 3.1 UPSCALER`)
  added; `VICTORY_MENU_FG_TYPE` is `["auto","fsr"]`; `match_series_s` and the
  DLAA step-over removed.
- **The launcher is FSR 3.1-only.** `apps/victory/src/play.rs`: NVIDIA/MFG
  fetchers and helpers (`fetch`, `get_dlss`, `offer_dlss`, `nvidia_home`,
  `has_streamline`, `streamline_dir`, the whole MFG Unlocker block) deleted;
  `settings()` is 2-arg and forces `dlss="off"`; FSR FG sets
  `VICTORY_FSR_FRAMEGEN=1` + `VICTORY_FIDELITYFX_DIR`. `main.rs`: `GetDlss` /
  `GetMfg` commands and dispatch arms removed. `run.rs`: `pc_fsr` / `pc_fg4` /
  `pc_mode` and the `VICTORY_PC_FSR` / `enable_host_fsr4` block removed;
  `upscaler_mode` keeps the title's FidelityFX on PC without DLSS.
- **FidelityFX.** `fidelityfx.rs` `init_pc()` is a stub returning `false` (FSR 4
  is not for RDNA 2); `upscale_fallback.rs` and `fidelityfx.rs` text dropped
  DLSS.
- **Target wiring.** `target.rs` items are `pub`; `victory-gpu/src/lib.rs` has
  `pub mod target;`; `victory-hle/src/lib.rs` re-exports it; `host.rs` calls
  `crate::target::apply_host_facts()` (wave 64, RDNA on) before the device-lanes
  log; `replay.rs` and `translate.rs` call `victory_hle::target::apply_host_facts()`
  and no longer set host wave/rdna from env (`VICTORY_HOST_WAVE` /
  `VICTORY_HOST_RDNA` deleted); `indirect.rs::amd()` deleted.
- **Cache alignment.** `pool.rs` `Piece` and `Reclaim` are `#[repr(align(64))]`
  (the target's 64-byte line).
- **Worker pools read `target::worker_threads()` = 14**: `pipeline/make.rs`
  `worker_count_for`, `list/thin.rs` `VICTORY_THIN_THREADS` (default 3),
  `land.rs` `VICTORY_LAND_THREADS` (default 3).

Scripts and launchers:

- Deleted: `Get-NVIDIA-DLSS.cmd`, `scripts/get-nvidia-sdks.ps1`,
  `scripts/get-nvidia-dlss.sh`, `scripts/get-mfg-unlocker.ps1`,
  `scripts/get-mfg-unlocker.sh`, `scripts/play-nvidia.ps1`.
- `scripts/play-foxhound.ps1`: NVIDIA/MFG blocks removed; FSR 3 FG only;
  `-Dlss` accepted but ignored; `-FgType` is `auto`/`fsr`.
- `scripts/play-gta6-framegen.ps1` + `PLAY_FRAMEGEN.cmd`: rewritten to the
  FSR 3.1 + FSR 3 frame-generation model (no DLSS card test, no NVIDIA fetch).
- `scripts/play-rig.ps1`: upscaler is the title's FSR 3.1; frame generation is
  FSR 3 (needs only AMD's FidelityFX files, **not** HAGS); `-Dlss` accepted but
  ignored. HAGS is reported as informational (it only ever gated DLSS frame
  generation, which this build has no).
- `scripts/bench.ps1`: `-Dlss` accepted but ignored (default `off`); the
  frame-generation log line matched is AMD FSR 3's; DLSS upscaling checks
  removed.
- `scripts/watch-rig.ps1`: watches FSR 3 frame-generation notice lines.

### Fixed this step (HAGS / FSR 3 frame generation + branding)

**Cause of the HAGS blocker.** HAGS (hardware-accelerated GPU scheduling) is
required only by **DLSS Frame Generation**: Streamline maps its
`HardwareSchedulingOff` result (code 4) to the notice
`DLSS FRAME GEN: WINDOWS GPU SCHEDULING (HAGS) IS OFF`
(`crates/victory-gpu/src/streamline.rs`). AMD **FSR 3** frame generation
(`crates/victory-gpu/src/streamline/fsr.rs`) never checks HAGS — it builds its
own FidelityFX frame-interpolation swap chain, and `host.rs` tries
`fsr::swap_chain()` before the Streamline proxy. So on an RX 6800 XT with HAGS
off, FSR 3 frame generation was never actually blocked by the engine; the block
came entirely from the **launcher scripts**, which wrongly treated HAGS as a
FSR 3 frame-generation requirement and refused to enable it.

**The fix (scripts only — the engine was already correct):**

- `scripts/play-rig.ps1`: the GPU check no longer fails on HAGS off. HAGS is
  now reported as **INFO** (it only ever affected DLSS frame generation, which
  this build has no). The `FrameGen` default is no longer gated on `$rig.Hags`
  — it now defaults to `2` (FSR 3 frame generation) regardless of HAGS, so the
  player gets the choice of FSR 3.1 upscaler alone, or FSR 3.1 + optional
  frame generation, without a HAGS gate cutting it off.
- `scripts/play-gta6-framegen.ps1`: the `$hagsText` "off: frame generation
  needs it" line and the `$hagsOff` warning are reworded so HAGS off is
  informational (DLSS-only requirement), not a FSR 3 blocker.
- No engine code changed for this: `streamline/fsr.rs` and `host.rs` already
  run FSR 3 frame generation without HAGS.

**Branding.** The only user-visible author/GitHub-repo reference was the F1
menu's "repository's link" line — the `REPO` constant in
`crates/victory-gpu/src/host/menu.rs`, which pointed at the original
`GITHUB.COM/TRUSTNO1-CODER/VICTORY-NVIDIA`. It is now the plain string
`"WLADZIU Emulator"`. `host/panel.rs` carried no such reference and needed no
change. (Upstream attribution in `docs/README-*.md` and the Credits section is
left as historical record, not user-facing branding.)

### What to test locally

The user compiles the `.exe` locally (no build/test was run in the sandbox).
Before calling this branch done, on the RDNA 2 rig:

1. **Build**: `cargo build --locked --release -p victory` (and the diagnostics
   build `cargo build --locked --profile diag -p victory --features
   diagnostics` for `bench.ps1`). `cargo clippy --all-targets -- -D warnings`
   must be clean (the repo denies warnings). The name the F3 panel and the logs
   call the build is taken from `VICTORY_BUILD_NAME` when set, else the release
   tag, else the commit — a build outside a checkout falls back to the version
   (`v0.1.0-local`), never to `unknown`; the launcher scripts that build
   (`scripts/play-foxhound.ps1`, `scripts/bench.ps1`,
   `scripts/lowspec-baseline.ps1`) set it before they call cargo.
2. **First start**: `victory.exe play <exe>` — the start's notice should say
   FSR 3.1 upscaler, no DLSS; frame generation off unless asked.
3. **FSR 3 frame generation without HAGS**: with HAGS **off**
   (`Settings > Display > Graphics`), run `victory.exe play <exe> --framegen 2`
   (or `-FrameGen` in the launcher) with AMD's FidelityFX files present
   (`Get-AMD-FSR.cmd`). The log's `FSR 3 frame generation:` line should report
   presents with it on and the picture should show ~2x the rendered frames —
   confirming HAGS is no longer a blocker.
4. **HAGS is informational**: `scripts/play-rig.ps1` prints HAGS off as INFO
   (not a FIX/failure) and still defaults `FrameGen` to 2; `scripts/play-gta6-
   framegen.ps1` no longer warns that frame generation "will not work" when HAGS
   is off.
5. **F1 menu**: `FSR 3.1 UPSCALER` (VICTORY_FSR_PATH) toggles the title's
   FidelityFX path; FRAME GEN TYPE is AUTO/FSR; no DLSS/MFG/FSR-4 items; the
   menu's last line reads **WLADZIU Emulator** (not the old GitHub link).
6. **No-DLSS behaviour**: with no NVIDIA files anywhere, the game still runs at
   the title's FSR 3.1 upscaler — confirm nothing tries to load Streamline.
7. **Target facts**: the host logs wave 64 / RDNA on; worker pools use 14
   threads; `VICTORY_THIN_THREADS` / `VICTORY_LAND_THREADS` default to 3.
8. **`victory census` / `victory inspect`** against the title's dump to confirm
   translation coverage (see the chart below).

### Next step

**Immediate: in-game test of the shader batches on PR #9.** Build PR #9's
`beta` head (`cargo build --release --locked -p victory`) and play the title on
the RDNA 2 rig, watching for the artifacts the batches target — window/door-glass
orange-red haze/noise, bright facial highlights, residual purple flickers — and
reading the F3 panel for frame rate. Expect the base ~12–13 fps and FSR 3 frame
generation ~24–25 fps in Lucia's cell to hold or improve; report any remaining
haze/flicker against the opcodes still unhandled (see the coverage table and
the skipped family below).

**Still pending, not started:** **RAM/VRAM usage reduction** — trim the host
texture/scene pools and the 64 KiB-page directory footprint so the layer fits
more comfortably in 32 GB DDR4 and the RX 6800 XT's 16 GB, using the existing
`VICTORY_RT_HEAP_MB` / `VICTORY_SCENE_POOL_MB` / `VICTORY_CARD_BUFFERS_*` knobs
as the measuring sticks. No new switches, no engine redesign.

### Translation coverage (measured in this tree)

Every number below is counted straight from the sources in this repository
(grep/python over the Rust crates), not estimated. For each category the bar
is its **full size** (40 chars): `█` = handled/implemented, `░` = the rest.
The `X / Y` beside it is **handled / full size**, with its percentage; `stub`
and `not-impl` are the stubs/workarounds/limitations and the never-read or
absent entries.

```
metric                          handled / total   %    stub  not-impl  bar
Xbox calls (imports implemented)343 / 343      100.0%   0        0      ████████████████████████████████████████
gfx10 named opcodes             459 / 1232       37.3%   0      773      █████████████████░░░░░░░░░░░░░░░░░
unique VICTORY_* switches       757 / 849        89.2%   0       92      ██████████████████████████████████░░
extern "system" fn              618 / 633        97.6%  15        0      ████████████████████████████████████████░
hle_export! macros              284 / 284       100.0%   0        0      ████████████████████████████████████████
hle console modules             26 / 35          74.3%   9        0      ████████████████████████████████░░░░░░
```

### Positions requiring translation (each a row, counted from this tree)

Every position where the title's Xbox representation still needs (or is) a
translation is listed below with its total count in this tree. The shader
side is the front line for artifacts such as the purple light/glow bleed —
opcodes with no dedicated lowering arm and operand fields that fall through
to a generic path are the first places to look.

| Position (translation target)                     | Total | Handled | Not yet handled |
|---------------------------------------------------|------:|--------:|----------------:|
| gfx10 named opcodes (`opcodes.rs`)               | 1232  |   459   |       773       |
| gfx10 operand fields (scalar/vector/const/literal/attr) | 5   |   5    |        0        |
| shader program kinds (vertex, pixel, compute, mesh) | 4    |   4    |        0        |
| DXIL instruction kinds (census `KINDS`)          |  26   |   26   |        0        |
| HLE console imports (Xbox calls)                 |  343  |   343  |        0        |
| `extern "system" fn` stubs (victory-hle)         |  633  |   618  |       15        |
| `hle_export!` macro invocations                   |  284  |   284  |        0        |
| `hle` console modules (`modules/*.rs`)            |  35   |   26   |        9        |

How each count is taken:

- **Xbox calls** — `343` functions the title imports that Victory implements:
  `284` `hle_export!` invocations plus the `59` `HleExport { … }` entries built
  by hand in the modules (`d3d12x` data/interface ids and `function(…)`s,
  `files` `FIOPEN`/`FIOPEN_WIDE`, `net` ordinal imports, `xmem`
  `VirtualQuery`/`VirtualProtect`/`VirtualFree`, `xaudio2` `#1`,
  `gameinput` `#1`). All are wired (the registry resolves them).
- **gfx10 named opcodes** — `1232` quoted opcode names in
  `crates/victory-shader/src/gfx10/opcodes.rs`. **Handled** = `459` names that
  appear as string literals in the emit lowering crate
  (`crates/victory-shader/src/emit/`). The lowering dispatches many ops by
  prefix/suffix patterns (`&name[2..5]`, `strip_prefix`), so the remaining
  `773` are names with no dedicated lowering arm in this tree. (`459` and `773`
  are **source-counted**; the dynamic/prefix dispatch adds further coverage
  beyond the literal count, so the real handled share is higher than the
  percentage shown.)
- **VICTORY_* switches** — `849` unique `VICTORY_*` tokens across `crates/` and
  `apps/`. **Handled** = `757` read through `switch::on()`, `env::var()`,
  `env::var_os()`, `env!`/`option_env!`, config keys or match arms. The `92`
  never-read names are documentation/legacy references, not live switches.
- **extern "system" fn** — `633` actual `extern "system" fn` definitions in
  `crates/victory-hle/src` (the `1045` raw grep hits include function-pointer
  type declarations such as `static X: unsafe extern "system" fn(...) = f`).
  **Handled** = `618` with a real body; **stub** = `15` whose body returns
  `E_NOTIMPL`/`unimplemented!()`/`todo!()`.
- **hle_export! macros** — `284` `hle_export!` invocations in
  `crates/victory-hle/src`; all are wired exports.
- **hle console modules** — `35` top-level `*.rs` files under
  `crates/victory-hle/src/modules/`. **Handled** = `26` with no `E_NOTIMPL`
  stub marker; **stub** = `9` (`apu`, `audio`, `dstorage`, `gameinput`,
  `media`, `xasync`, `xg`, `xgameruntime`, `xstore`) that carry `E_NOTIMPL`
  stub entries.

Sources: `crates/victory-shader/src/gfx10/` (named opcodes), `crates/victory-hle/src`
(`hle_export!` macros, `extern "system" fn` stubs, console modules), and `VICTORY_*`
names across `crates/` and `apps/`. Coverage tools: `apps/victory/src/census.rs`,
`victory-shader/src/emit/bitcode/census.rs`, `victory-gpu/src/faultbook.rs`,
`apps/victory/src/inspect.rs`.

### Shader translation: batches on the `beta` branch (PR #9)

Shader lowering lives in `crates/victory-shader/src/emit/lower.rs`. Every name
below was previously left to the fallback (result `Val::Missing` → wrong colour
channel / purple glow); each batch adds dedicated lowering arms. All batches
are committed on `beta` and carried by **PR #9** (`beta` → `main`).

**Batches so far**

- **Batch 1** — packed 16-bit conversions `v_cvt_pk_i16_i32`, `v_cvt_pk_u16_u32`.
- **Batch 2 (fixes)** — `error[E0425]` (`int` helper) and `error[E0499]`
  (nested `self.s.m.*` borrow); both split into locals.
- **Batch 3** — 13 simple vector/int opcodes: `v_add_nc_i32`, `v_sub_nc_i32`,
  `v_mul_lo_i32`, `v_clrexcp`, `v_nop`, `v_add_nc_i16`, `v_sub_nc_i16`,
  `v_mad_i16`, `v_mad_u16`, `v_max3_i16`, `v_max3_u16`, `v_min3_i16`,
  `v_min3_u16`.
- **Batch 4** — 29 scalar/vector opcodes (the real remainder), listed below.

**Batch 4 — scalar `s_*` arms in `fn sop`:**
- `s_absdiff_i32` — `|a − b|` via the arithmetic-shift sign trick.
- `s_nop` — passes `src0` through.
- `s_sext_i32_i16`, `s_sext_i32_i8` — sign extension (`Shl` + `AShr`).
- `s_movreld_b32`, `s_movrels_b32`, `s_movrelsd_2_b32` — relaxed-address moves
  lowered as `a + b`.
- `s_bcnt0_i32_b32` — `32 − popcount` via the bit-folding chain.

**Batch 4 — scalar 64-bit arms in `fn sop` (`wide` branch):**
- `s_bcnt0_i32_b64` — `64 − popcount`.
- `s_bitset0_b64`, `s_bitset1_b64` — all-zero / all-one test of the 64-bit value.
- `s_brev_b64` — bit-reverse each 32-bit half, then swap the halves.
- `s_movreld_b64`, `s_movrels_b64` — relaxed-address moves lowered as `a + b`.

**Batch 4 — vector/int arms in `fn integer`:**
- `v_mad_i32_i16`, `v_mad_u32_u16` — 16-bit multiply-add (low 32-bit product).
- `v_med3_i16`, `v_med3_u16` — median of three 16-bit values.
- `v_lerp_u8` — `a + (b − a) * t` in u8.
- `v_dot2_u32_u16`, `v_dot2_i32_i16` — dot product of the two 16-bit halves.
- `v_frexp_mant_f32`, `v_frexp_exp_i32_f32`, `v_frexp_mant_f16`,
  `v_frexp_exp_i16_f16` — float mantissa / exponent extraction.
- `v_ldexp_f32`, `v_ldexp_f16` — `x * 2^n` by exponent-field add.
- `v_cvt_pknorm_i16_f16`, `v_cvt_pknorm_u16_f16` — both f16 channels
  normalised to 16 bits and packed into one dword.

**Skipped (not practical in a single pass):** the `s_*_saveexec/wrexec` family,
the atomic/scratch/buffer load-store family, `s_cmov_b32`, `s_cselect_b64`,
`s_bfe_*`, `s_flbit_*`, `s_rfe_b64`, and the `s_waitcnt_*` family — these need
thread/memory semantics (EXEC/SCC masks, atomics, fences) that cannot be
lowered safely in one pass without a real ISA semantics reference.

## Quick start: how to run it

**The easy way: one file, nothing to build**

1. Download `victory.exe` from the
   [latest release](https://github.com/trustno1-coder/VIctory-NVIDIA/releases/latest).
2. Put it into the folder of **your own dump** of the title's Xbox Series
   build v1.0.2.1, next to `game_scarlett_master.exe`.
3. Double-click it. Windows may say the publisher is unknown (the file is not
   signed): "More info", then "Run anyway".

The supported Xbox Series build shows the stock Victory keyboard prompts by
default. Animated hold prompts retain their original icons.
Use `--set VICTORY_PROMPTS=gamepad` with `victory play` to show Xbox prompts.
The optional custom mouse-and-keyboard profile continues to use gamepad prompts.

- The first start asks once whether to download AMD's FidelityFX files (about
  30 MB) from AMD's own GitHub, when frame generation is asked. They are
  AMD's and are not part of this program; say no and the game still runs, with
  the title's own FSR 3.1 upscaler and no frame generation.
- Settings, saves, caches, logs and AMD's files are kept under
  `%LOCALAPPDATA%\victory`. The one exception is on Windows 10. Its own
  Direct3D 12 stops at shader model 6.5, and the game's translated shaders
  need 6.6. Without 6.6 the game shows a black screen and closes within
  seconds. So the first start there offers to fetch Microsoft's newer
  Direct3D 12 runtime (the D3D12 Agility SDK, `D3D12Core.dll`, about 22 MB
  from nuget.org). It goes into a `D3D12` folder beside `victory.exe`.
  `victory.exe get-d3d12` does the same by hand, `Get-D3D12.cmd` does it for
  a build of your own (into `target\release\D3D12`), and
  `scripts\play-foxhound.ps1` (with `PLAY_FRAMEGEN.cmd`) runs it when that
  folder is missing and no device runs shader model 6.6. The file is checked
  against Microsoft's signature and the tested SHA-256. Windows 11 keeps
  using its own runtime. A `D3D12` folder that is already there, for example
  from a repack or another guide (1.618, 1.620), is used at the version of its
  `D3D12Core.dll`. Before v2026.11.27.6 that version had to be 1.614, or
  Windows refused Direct3D 12 with `0x887E0003` (the fix in .4 and .5 did not
  take effect).
- To use another drive, set `$env:VICTORY_HOME = 'E:\VIctory Data'` in
  PowerShell, then run `.\victory.exe config` in that window to check the cache
  and save directories. For future launches, run `setx VICTORY_HOME "E:\VIctory Data"`
  and open a fresh terminal from Start. Use an absolute path outside the repository.
  VIctory creates missing directories. Existing files stay in their original location.
  To keep using existing saves, copy the `data` folder with the game closed or
  point `VICTORY_DATA_DIR` at the existing folder.
- `VICTORY_CACHE_DIR` and `VICTORY_DATA_DIR` each override the corresponding
  `[paths]` entry in `victory.toml`. Those entries take precedence over the
  `cache` and `data` defaults under `VICTORY_HOME`. The Pareto launcher uses
  `cache-pareto` unless `VICTORY_CACHE_DIR` is set. GPU drivers and third-party
  SDKs manage their own internal caches separately.
- You need Windows 10 or 11, 32 GB of RAM or more, an SSD and a supported
  card with a recent driver (this build is tuned for RDNA 2). This repository
  and its releases contain no game files.
- **The first start of each new version makes every shader first.** A new
  `victory.exe`, with frame generation on, runs at about 14 fps on its first
  start and normally from then on. So the first start translates and builds
  every shader before the game's first frame, says so on the console, and then
  plays at the usual frame rate. It takes a while, and it doesn't happen again
  for that version (a mark is kept in `%LOCALAPPDATA%\victory\warmed`). The
  older behaviour, play ten seconds and start the game again, is still there:
  `--set VICTORY_WARMUP_RESTART=10`.

**Choosing a GPU on a PC with more than one**

If VIctory picks a different GPU than you intended, open PowerShell in the
folder containing `victory.exe`. Set `VICTORY_ADAPTER` and launch from the same
window.

```powershell
$env:VICTORY_ADAPTER = 'Radeon RX 6800 XT'
.\victory.exe
```

Replace `Radeon RX 6800 XT` with a distinctive part of your GPU's name. VIctory
uses the first hardware adapter whose name contains that text, ignoring case.
If no name matches, it uses its default selection. Check the `adapter` field
on the `host device on the card` line in the play log to see which GPU it chose.

**In the game**

In F1, **CONTROLS** selects Auto, Keyboard, Gamepad, or DualSense (Native). Save and restart to apply it. Auto keeps the mixed input behavior. Keyboard uses keyboard gamepad emulation. Mouse capture remains a separate setting for Auto and Keyboard. Gamepad accepts XInput and uses native Sony HID when XInput is unavailable. DualSense (Native) reads the original DualSense and DualSense Edge over USB or Bluetooth, even if a virtual XInput pad is present.

- **F1** brings up the settings menu (arrow keys pick and change, Enter does
  it): the FSR 3.1 upscaler, frame generation, frame rate cap, `VEHICLE
  AUTO-CENTER`, and more.
- For controller navigation in F1, set `VICTORY_MENU_PAD=menu` before
  launch. Open F1 with the keyboard or a spare controller button mapped
  to F1 in your input software. On the physical pad in slot 0, D-pad
  up/down picks a row, left/right changes its value, A (Cross) activates it
  and B (Circle) goes back. Select **STATS PANEL (F3)** to toggle F3.
- To also open or close F1 with L3+R3, use `VICTORY_MENU_PAD=1`. Press the
  two sticks within 250 ms of each other while they overlap. Release both
  to rearm. When the game uses that pad, both clicks reach it on their original samples,
  so this shortcut can also trigger a game binding. Use `menu` with a
  dedicated F1 binding if the game uses that combination.
- Controller navigation is off by default. It takes only fresh navigation
  presses while F1 is open, focused and has no controller toggle pending.
  A consumed press stays held back until release or focus loss. In the
  background the full pad passes through. Other controller slots, analog
  sticks and triggers pass through.
- In mouse and keyboard mode, the menu can still read the slot-zero XInput
  pad while the game keeps its keyboard and mouse input. In **Key Bindings**,
  select a row with A, then press the keyboard key or mouse button to assign.
  B cancels a pending assignment or returns to Settings.
- **F3** shows the stats panel (frame rate, frame generation, draws, GPU and
  memory numbers).
- **Pads**: Xbox (XInput) pads, PlayStation 4 and 5 pads, and generic HID
  pads (DirectInput pads), such as the no-name USB pads sold as "PC
  Controller" or "USB Gamepad" (tested with a DragonRise "PC Controller",
  0079:0126). An Xbox pad, while one is connected, is read instead of them.
  Generic pads do not rumble. Their buttons follow the PlayStation
  look-alike layout (Logitech and Nintendo pads get those makers' usual
  numbering, not tested here). A flight stick or a wheel is read as a pad
  too; if one moves the camera by itself, turn generic pads off (below). If
  yours comes out wrong, run `victory.exe pads` in a command prompt and
  press each button: it shows the number each one sends. Then add a line
  `VICTORY_PAD_BUTTONS=` to `%LOCALAPPDATA%\victory\victory-settings.txt`,
  with the numbers for A,B,X,Y,LB,RB,LT,RT,View,Menu,LS,RS (A is the bottom
  button). The default is `VICTORY_PAD_BUTTONS=3,2,4,1,5,6,7,8,9,10,11,12`.
  `VICTORY_GENERIC_PADS=0` turns generic pads off (`VICTORY_DUALSENSE=0`
  turns off only the PlayStation pads).
- **F8** toggles vehicle camera auto-center bypass live (bypassed by default;
  `VICTORY_VEHICLE_AUTO_CENTER=1` or **F1 > VEHICLE AUTO-CENTER** re-enables it).
- **F9** manually toggles mouse cursor capture; **`[`** / **`]`** step mouse
  sensitivity down/up by 15%.
- **Native 1:1 mouse aiming & keyboard controls** (`VICTORY_NATIVE_MOUSE=1` by
  default; `=0` falls back to `VICTORY_MOUSE_CAPTURE`):
  - **Camera & menus**: raw mouse deltas drive 1:1 camera radians with native
    ADS/zoom scaling, and automatically release/restore the cursor on the Pause
    menu, Map, Shop/Modal UI, and the **F1** overlay (click back in to re-lock
    without firing).
  - **On foot / aircraft**: `WASD` move/pitch, `LMB` = RT (fire), `RMB` = LT
    (aim), `MMB` / `H` / `Ctrl` = R3, `Shift` / `F` = L3, `Space` / `Enter` = A,
    `R` / `Backspace` = B, `X` / `Y`, `Q` = LB, `E` = RB, `Esc` = Menu,
    `Tab` = View, Arrow keys = D-pad (when no controller is attached, `IJKL` and
    `Z`/`C` also drive the stand-in right stick and triggers).
  - **Radial wheel (`Q`)**: moving the mouse selects sectors; scrolling the
    mouse wheel cycles sub-slot items via `RT` / `LT` (`VICTORY_WHEEL_SCROLL_INVERT=1`
    inverts wheel direction).
  - **Driving (non-aircraft vehicles)**: `W` = RT (throttle), `S` = LT
    (brake/reverse), `A`/`D` steer, `LShift`/`LCtrl` pitch forward/back
    (bikes/boats), `Space` = A, `E` = RB (handbrake), `F` = L3 (horn), `MMB` = R3
    (look behind), and when the radial wheel is closed `RMB` = LB / `LMB` = RB.
  - **Tuning env vars**: `VICTORY_MOUSE_SENS` (default `0.0015`),
    `VICTORY_MOUSE_INVERT_Y=1`, `VICTORY_WHEEL_SENS` (default `0.008`),
    `VICTORY_WHEEL_SCROLL_INVERT=1`, `VICTORY_VEHICLE_AUTO_CENTER=1`,
    `VICTORY_NATIVE_MOUSE=0`. With native aiming disabled, the existing
    **F1 > MOUSE AND KEYBOARD** mode uses the custom keys and sensitivity in
    `bindings.ini`.

**Building it yourself instead**

Install [Rust](https://rustup.rs) and the
[Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)
with "Desktop development with C++", then in PowerShell:

```powershell
git clone https://github.com/trustno1-coder/VIctory-NVIDIA
cd VIctory-NVIDIA
.\\Get-AMD-FSR.cmd
powershell -ExecutionPolicy Bypass -File scripts\\play-foxhound.ps1 -Exe 'D:\\Games\\MyDump\\game_scarlett_master.exe'
```

Put the path to **your** `game_scarlett_master.exe` in the last line. The
first start builds the layer, which takes a few minutes.

**Starting it through Steam (controller support)**

Steam's *Add a Non-Steam Game* browser lists `.exe` files only, so
`play-foxhound.ps1` cannot be picked there — and a game started outside Steam
gets neither Steam's overlay nor Steam Input, which is what a Stadia controller
needs (over Bluetooth it is a generic HID pad, not XInput, and Steam Input is
what turns it into the virtual Xbox pad the title reads).

`scripts\play-foxhound.exe` is that script as a program Steam takes: it starts
Windows PowerShell with `play-foxhound.ps1` beside it and hands every argument
on, so the launch options are the script's own.

1. Build it once (Rust is needed for this repository anyway):

   ```powershell
   scripts\\build-steam-launcher.cmd
   ```

2. Steam, **Games → Add a Non-Steam Game → Browse** → the
   `scripts\play-foxhound.exe` that step 1 built, then **Add Selected
   Programs**. Rename it if you like (right-click, Properties).

3. Right-click it, **Properties → Launch Options**, and put the path of **your
   own** `game_scarlett_master.exe` there — nothing else:

   ```
   "D:\Games\MyDump\game_scarlett_master.exe"
   ```

   A first argument that is not a switch is taken as the title and gets `-Exe`
   in front of it; the script's options work as well, e.g.
   `"D:\Games\MyDump\game_scarlett_master.exe" -FrameGen`.
   Or write the same lines into `scripts\play-args.txt` (one argument a line,
   `#` for comments) and leave the launch options empty.

   Switches the script takes through `-More` work here too, as `NAME=VALUE`
   (a hashtable cannot be written on a command line): several of them
   comma-separated, in one argument —
   `-More VICTORY_GAMEPAD_LOG=1,VICTORY_AMBIENT=0.8`. `NAME=` unsets a switch.

4. Controllers: Steam, **Settings → Controller** — turn on **Steam Input for
   Xbox/PlayStation controllers** and **Generic Gamepad Configuration Support**
   (a Stadia controller is a generic pad, so that second one is what makes
   Steam Input answer for it). Start the game from Steam and, in its controller
   settings, pick a gamepad template.

   The game has to be started from Steam for this: Steam Input only reaches a
   game Steam itself started. Pair the controller first (Stadia: hold
   **Stadia** + **Y** until the light flashes; Windows, Settings, Bluetooth),
   and check under Settings → Controller that Steam lists it.

   If nothing answers in the game, start it once with
   `... -More VICTORY_GAMEPAD_LOG=1`: the log
   (`%LOCALAPPDATA%\victory\logs`, the file the console names on its `Log:`
   line) then says, per pad slot, which XInput path answered and what the pad
   sent, or that no pad answered it at all.

   **F1's MOUSE AND KEYBOARD (`VICTORY_MNK=1`) turns the pad reader off
   altogether** — the mouse and the keyboard stand in for the pad instead,
   and then neither the Stadia controller nor Steam Input's virtual pad is read.
   For a controller, switch MOUSE AND KEYBOARD off in F1 (the console line
   `mouse/keyboard on: ...` at the start says when it is on).

- The whole chain is what Steam started (its PowerShell, the script,
  `victory.exe`, the title), so Steam counts the game as running and keeps its
  overlay and Steam Input on it until the game window closes.
- The F1 menu's saved settings stay where the script keeps them
  (`victory-settings.txt` in this folder), because this runs the same script.
- **Release download instead:** if `victory.exe` sits in your dump's folder, add
  *that* to Steam with no launch options — started with no arguments it plays
  the title beside it. Its switches are the built-in launcher's own, though,
  and its F1 menu saves to `%LOCALAPPDATA%\victory\victory-settings.txt`.

Options, requirements in full and the details are under
[How to run it](#how-to-run-it).

A fork of [VIctory](https://github.com/Marvisak/VIctory), a compatibility layer
that runs an Xbox Series title natively on Windows from files **you** supply,
retuned for an **RDNA 2** card with **FSR 3.1**.

> **This repository contains no game files, code or assets.** You need your
> own legally obtained copy of the title. It is not affiliated with or endorsed
> by the title's developer or publisher, nor by AMD. See
> [docs/asset-policy.md](docs/asset-policy.md).

## Built from many projects, and from running every one of them

This repository did not come from one place, and the base it stands on today
is the end of a long comparison, not the start of the work.
We built, ran and measured many projects on the same PC: Leonida,
[Marvisak's VIctory](https://github.com/Marvisak/VIctory),
[fxceless's fork](https://github.com/fxceless/victory-fork),
[the 7900 XTX fork](https://github.com/avatarmanz/VIctory-7900XTX),
[Belobug's](https://github.com/Belobug/VIctory-Belobug-AMD),
[DexNom's](https://github.com/DexNom/VIctory),
[CGBJ's cool_fox](https://github.com/codec-d/cool_fox), Kelvaroq's, Neptune,
xcl (another layer for the same title) and then
[foxhound](https://github.com/readmet3xt-lab/foxhound). On each we found what
stopped it on this card, fixed or worked around it, measured the result, and
carried what we learned to the next. Every pull request sent here was built
and run on the same card before it was merged. No single project got here
alone, and choosing the base that runs best was only one result of that work.

### What this fork brings

Not one fix but a long line of them: days of work, much of it around the clock,
across every one of those codebases, more than 300 measured runs on the same
rig, and each fault chased towards its cause before the next build. In rendering, in
speed, in the picture and in simply being able to play it:

**Rendering fixes**

- **Draws no longer skipped.** The pool of descriptor slots was reworked until
  almost none of the title's draws were dropped.
- **Menus, loading screens and subtitles on Series S**, black until then (the
  interface plane laid over the game), and **faces that move** (their network
  carried through as integers): ported from fxceless's pull requests 1189 and
  927 and made to work on this card.
- **The intro video without flicker**: its frames came out of order.
- **Black blobs gone**: a single bad number from a shader, spread by blur and
  the upscaler into patches on faces and in the air, is caught where it is
  written.
- **White, hazy rooms explained and tamed**: the title's ray tracing was
  running with its structure builder off, so every ray missed. Which passes
  can be left out without filling the picture with rainbow glitter was worked
  out pass by pass.
- **White-outs with black holes further into the game** followed up in frames
  captured in play: thousands of draws a frame were being dropped there for
  that same missing structure.

**Speed**

- **Memory compares moved to the card**: 11 to about 22 frames a second on the
  base of the time.
- **Settings measured, not guessed**: one switch at a time, on the same scene,
  run after run.
- **The base itself chosen by measurement**: the same rooms went from 15-17
  frames a second to 26-30, at a higher resolution.
- **The 30 frames a second were the title's own frame interval**, not the
  layer's limit: found, and lifted.

**Picture and frames**

- **The title's own FSR 3.1 upscaler**, with the FSR 3.1 path choosable in F1
  (`VICTORY_FSR_PATH`).
- **AMD FSR 3 frame generation, 2x**, switched and changed while playing,
  without a restart, once it is on at the start or made ready with
  `-FrameGenReady`.
- **Why frame generation showed nothing on a full card**, found and fixed: the
  card's memory is now shared out so that it has room.
- **The frame rate at the top left of the picture**: frames rendered a second
  and, with frame generation, frames shown (`FPS: 28.4  FG: 170.4`).

**Playing it**

- **The F1 settings menu**, in every build: the FSR 3.1 upscaler, frame
  generation, frame rate cap, console profile, picture size, the light estimates
  and the main speed switches, saved to `victory-settings.txt` and applied at
  the next start ("SAVE AND RESTART NOW" does that for you; lines marked LIVE
  change at once).
- **The F3 stats panel**, in every build: frame rate and frame time, frames
  shown with frame generation, draws, how busy the GPU and the submitting
  thread are, copies, RAM and VRAM. The menu switches it too.
- **Open water without dark blocks.** Two of the title's water light programs
  run on 32-lane cards only in a form that left whole tiles of the sea dark
  (around boats, along shores, under bridges) and cost about 15 ms of the
  card a frame. They are left out there: no blocks and 30 fps instead of 25
  on the first boat ride, with water that is darker and bluer.
  WATER LIGHT in the menu (`VICTORY_WATER_LIGHT=1`) runs them again.
  `--set VICTORY_WATER_VOLUME_PORTALS=1` separately enables an experimental
  lowering for the volume-portals compute shader on 32-lane hosts. An explicit
  `VICTORY_WAVE_WIDE` setting takes precedence.
- **The screen stays on with a pad in hand.** The title's pad input arrives
  through GameInput's synthetic pad, which the system's activity timer never
  counts, so Windows turned the picture off mid-session on its display
  timeout. A display and sleep request is now held for the whole run
  (`VICTORY_KEEP_AWAKE=0` leaves the power plan alone).
- **One command to play**: the launcher builds the layer the first time and
  applies what the menu saved.
- **`Get-AMD-FSR.cmd`**: AMD's FidelityFX files (the FSR 3.1 upscaler and FSR 3
  frame generation), about 30 MB, from AMD's FidelityFX SDK. AMD's licence
  does not let a repository carry them, so they come from AMD.

**Tested, not assumed**

- Every pull request sent here was read line by line and, where it touched the
  game, built and run on this card before it was merged.

Where each of these is today: this fork's own code in this tree is the F1
menu, the stats panel in every build, the water light switch, FSR 3 frame
generation with its live switching and memory handling, the lifted frame rate
cap, the frame rate line, the launcher and the AMD FidelityFX fetcher. The
foxhound line carries the descriptor slots, the compares on the card, the
interface plane and the face network in its own form. The black-blob scrub, the
graphics card picker and the ray-tracing builder path are in this repository's
history, and come over as this base turns out to need them.

### The base since 2026-11-26: foxhound

On 2026-11-26 this fork moved onto
[readmet3xt-lab/foxhound](https://github.com/readmet3xt-lab/foxhound)
(`02fc18a`, GPL-3.0-or-later). On the same PC it ran the same rooms at close to
twice the frame rate of what this fork had, at a higher resolution, so its
tree is now this one's, with its history kept, and this fork's own additions
are on top. What foxhound is and how it got there is in its own README, kept as
[docs/README-foxhound.md](docs/README-foxhound.md); its measurements are in
[docs/findings.md](docs/findings.md).

What foxhound brings:

- the Series X profile at a native 2560x1440;
- the title's FidelityFX upscaler and AMD FSR 3 frame generation (NVIDIA
  Streamline/DLSS machinery stays in the tree but is off in this build);
- an estimate of indirect light and of reflections in place of the title's ray
  tracing, and fewer stalls at scene cuts.

What this fork has on top of it is under
[What this fork brings](#what-this-fork-brings) above.

## Where it stands

Tuned for and tested on one rig: Windows 11, Xeon E5-2696 v3 (14 cores, no HT),
32 GB DDR4-2133, **Radeon RX 6800 XT** (RDNA 2, 16 GB); the title's Xbox Series
build v1.0.2.1, Series X profile, 2560x1440 output, the title's FSR 3.1
upscaler. Frame rates are the layer's own count, in the opening rooms.

| | |
|---|---|
| Opening rooms | target: about 26-30 frames a second rendered (33-38 ms a frame) |
| Frame generation | AMD FSR 3, 2x on top of that |
| Device losses, crashes | none expected in the measured runs (to be confirmed on the rig) |
| Before this base (Series S, 720p) | 15-17 frames a second in the same rooms |

foxhound's own measurements, on an RTX 4070 SUPER, are in its README.

What is known to be wrong:

- **No ray tracing.** The title's own is off (`VICTORY_BVH_BUILDER=1`, or the
  menu's RAY TRACING, turns it on: slow and with a broken picture on this
  base). An estimate stands in for indirect light and reflections.
- **Frame generation needs room in the card's memory.** The layer fills the
  card with textures up to its budget; with frame generation on from the start
  the launcher holds a fifth of the budget back (a little less while it is only
  ready), so a few more textures can come late. Switched on from the menu on a
  full card it can still say that memory is past the budget; it then
  runs, perhaps unevenly.
- **Frames are only generated while the game's window has the focus**, and
  about a second passes after a change before they come.
- **The first run of every new build stutters** while the driver compiles
  pipelines (foxhound's README, *Warming up*, says how to make them ahead).
- "SAVE AND RESTART NOW" can leave the old game's process behind without a
  window; it goes when the PC restarts.
- What foxhound lists as wrong (the heat-haze pass left out, hitches in
  cutscenes) applies here too.

## How to run it

You need Windows 10 or 11 (x64), a CPU with AVX2, 32 GB of RAM or more, an
SSD, a supported card with a recent driver (this build is tuned for RDNA 2;
FSR 3 frame generation needs hardware-accelerated GPU scheduling on),
[Rust](https://rustup.rs) (the toolchain is pinned), the Visual Studio
Build Tools with "Desktop development with C++", and **your own dump** of the
title's Xbox Series build v1.0.2.1 (the folder with
`game_scarlett_master.exe`).

The translated shaders need a D3D12 runtime and GPU driver that support Shader
Model 6.6 with directly indexed descriptor heaps. Parts of the world drawn with
mesh shaders also require GPU support (`D3D12_OPTIONS7`). RDNA 2 (RX 6000) and
later have this feature.

```powershell
git clone https://github.com/trustno1-coder/VIctory-NVIDIA
cd VIctory-NVIDIA
copy victory.example.toml victory.toml      # then set game_dir to your dump's folder, outside this one
.\\Get-AMD-FSR.cmd                          # once: AMD's FidelityFX files (FSR 3.1 upscaler + FSR 3 frame gen), about 30 MB
.\\Get-D3D12.cmd                            # once, Windows 10 only: Microsoft's newer Direct3D 12 runtime, about 22 MB
scripts\\play-foxhound.ps1 -Exe 'D:\\Games\\MyDump\\game_scarlett_master.exe'
```

The first start builds the layer (a few minutes). `Get-AMD-FSR.cmd` gets AMD's
files from
[GPUOpen-LibrariesAndSDKs/FidelityFX-SDK](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK)
into `amd-sdk\FidelityFX\bin` (git-ignored). They are AMD's, under AMD's
licences, which are saved beside them; this repository does not carry them and
may not. Nothing is downloaded unless you run that file;
`VICTORY_FIDELITYFX_DIR` names another folder if you have the FidelityFX SDK
already.

`scripts\play-foxhound.ps1` is the launcher; its options:

| Option | What |
|---|---|
| *(none)* | Series X profile, 2560x1440, the title's FSR 3.1 upscaler, no frame rate cap, frame generation ready but off |
| `-FrameGen`, `-FrameGenX 2` | FSR 3 frame generation on from the start, 2 frames shown for each one rendered |
| `-Dlss off` | accepted but ignored (DLSS is not in this build; the upscaler is the title's FSR 3.1) |
| `-Fps 60` | a frame rate cap (30 is the title's own) |
| `-SeriesS` | the Series S profile: faster, softer (the title renders its own 1280x720 scene, there is no DLSS here to change it) |
| `-Res 1080to1440` / `4k` | scene at 1080p upscaled by the title / the stock 3840x2160 output |
| `-FrameGenReady` | frame generation made ready but off, so the F1 menu can switch it while playing |
| `-FgType auto` / `fsr` | which frame generation (both are AMD FSR 3 here); FSR 3's DLLs from `VICTORY_FIDELITYFX_DIR`, else `amd-sdk\FidelityFX\bin` here |
| `-Preload` | every shader and the pipelines of earlier runs made before the game starts (once per build or driver; what is done is kept), with a progress window over the title's own splash screen: the step, how far it is, about how long is left, and Skip (or Esc) to start the game at once |
| `-Splash <file or URL>` / `-NoPreloadWindow` | another picture behind the preload's window (a URL is fetched once into `%LOCALAPPDATA%\victory\splash`) / the preload's progress in the console only |
| `-Build diag` | the diagnostics build (slower; captures, timelines, recording time in the F3 panel) |
| `-More @{VICTORY_X='1'}`, `-More VICTORY_X=1` | add or override any switch (the second form where a hashtable cannot be written: Steam's launch options, `play-args.txt`) |

The script reads F1 settings from `victory-settings.txt` in `VICTORY_HOME`
when set, or in the repository folder by default. Rename that file to restore
the script defaults. To switch to full screen, start the game and run
`.\scripts\fullscreen.ps1` in another window. Alt+Enter toggles borderless
full screen; exclusive full screen isn't used. The launcher prints its
log path at startup. Run `victory.exe config` to see the active save directory.

`Play-MyRig.cmd` (`scripts\play-rig.ps1`) is a wrapper around `victory.exe play`
that checks the PC first (commit room, a game process left behind, fast and slow
cores, the card's memory) and picks the settings for it. Its `-Summary` turns a
run's log into frame rate, stalls and memory numbers, so settings can be compared.
See [docs/rig-launcher.md](docs/rig-launcher.md).

If the menu works but loading a scene closes the game, see the
[Windows memory troubleshooting guide](docs/windows-memory.md). It shows how
to check memory on systems with 32 GB of RAM or GPUs with 8 GB of VRAM.

## How it works, and the findings

- [docs/README-foxhound.md](docs/README-foxhound.md): foxhound's own README
  (set-up by hand, warming up, its switches).
- [docs/troubleshooting.md](docs/troubleshooting.md): common errors and what
  to do about them.
- [docs/architecture.md](docs/architecture.md): the layer's parts.
- [docs/findings.md](docs/findings.md): measurements behind the choices.
- [docs/dlss.md](docs/dlss.md): the DLSS/Streamline layer that this build keeps
  in the tree but turns off (history).
- [docs/upscaler-validation.md](docs/upscaler-validation.md): the FSR 3.1
  upscaler and FSR 3 frame generation.
- [docs/linux-proton.md](docs/linux-proton.md): building on Linux and first
  runs under Proton (experimental).
- [docs/fork-ray-tracing.md](docs/fork-ray-tracing.md): the title's ray tracing
  and the light estimate.
- [docs/asset-policy.md](docs/asset-policy.md): what may and may not be in this
  repository.
- [docs/crash-addresses.md](docs/crash-addresses.md): the stops seen most often,
  by their address in `crashes.log`, with what is known of each.

## Credits

A tree of other people's work with a little on top; the history is kept.

- **[foxhound](https://github.com/readmet3xt-lab/foxhound)** by
  readmet3xt-lab: the base of this fork since 2026-11-26, and through it:
- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and its
  contributors: the loader, the runtime services, the Direct3D 12 back end and
  the shader recompiler.
- **[fxceless/victory-fork](https://github.com/fxceless/victory-fork)**,
  **[avatarmanz/VIctory-7900XTX](https://github.com/avatarmanz/VIctory-7900XTX),
  **[codec-d/cool_fox](https://github.com/codec-d/cool_fox),
  **[DexNom/VIctory](https://github.com/DexNom/VIctory),
  **[Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD)
  and the others foxhound's README names.
- Everyone who sent pull requests to this fork before the move; that work is
  in the history, on the branch that was `main` until then.
- Testing save sharing (F1 > EXPORT SAVE / IMPORT SAVE) with their own saves, in
  [discussion #520](https://github.com/trustno1-coder/VIctory-NVIDIA/discussions/520):
  [DueTonight](https://github.com/DueTonight) and
  [mikan123pro](https://github.com/mikan123pro).
- AMD's FidelityFX SDK (FSR 3.1 / FSR 3): loaded at run time from a folder you
  supply.
- Much of this fork's code was written with
  [Claude Code](https://claude.com/claude-code).

## License

GPL-3.0-or-later, as VIctory and foxhound. See [LICENSE](LICENSE); the one file
that is not covered is named in [docs/asset-policy.md](docs/asset-policy.md).
