# Profiling Polytron for CPU Performance

Two complementary tools are wired in:

| Tool | What it tells you | When to use |
|------|-------------------|-------------|
| **Tracy** (runtime) | Flame graph across a live audio session — exact timing per named zone, per audio buffer | Find *which stage* costs the most |
| **Criterion** (micro-bench) | Nanosecond-accurate throughput for isolated DSP paths | Find *how much* a specific change gains |

---

## Part 1 — Tracy Runtime Profiler

Tracy is a real-time, frame-based profiler with a sub-100 ns overhead per
annotated zone. It communicates over a localhost TCP socket, so the plugin
keeps running at full speed while you explore the timeline.

### 1.1  Download Tracy Viewer

1. Go to <https://github.com/wolfpld/tracy/releases> and download the latest
   **Windows release** (e.g. `Tracy-0.11.1.7z`).
2. Extract it somewhere stable (e.g. `C:\Tools\Tracy\`).
3. Run `Tracy.exe` — it will sit idle waiting for a connection.

### 1.2  Build With Tracy Enabled

```bash
# Release build (always profile release — debug is too slow to be representative)
cargo build --release --features profile-with-tracy
```

This activates:
- `tracy-client` (links the C++ Tracy runtime into the binary)
- `profiling/profile-with-tracy` (routes all `profiling::scope!()` calls to Tracy)

### 1.3  Connect Tracy to the Running Plugin

**Option A — Standalone mode (easiest, no DAW needed):**
```bash
cargo run --release --features profile-with-tracy
```
The standalone window opens, plays the built-in chord progression, and Tracy
auto-connects within a few seconds.

**Option B — Inside your DAW:**
1. The built VST3 is at `target/release/polytron_synth.vst3`.
2. Tell your DAW about that path (or copy it to `C:\Program Files\Common Files\VST3\`).
3. Load the plugin on a MIDI track, start playback.
4. In Tracy, click **Connect** → the plugin appears in the list.

### 1.4  Reading the Tracy Timeline

Once connected you'll see a flame graph updated in real time:

```
Frame ──────── (one audio buffer, e.g. 512 samples @ 44.1 kHz ≈ 11.6 ms budget)
  PolytronSynth::process          [total callback time]
    process::voice_sample_loop    [per-sample osc + env + mod matrix loop]
      VoicePool::render_sample    [one sample across all active voices]
    process::pre_nam_filter       [pre-NAM ZDF filter block, if active]
    process::nam_block            [Neural Amp Modeller, if active]
    process::post_nam_filter      [post-NAM ZDF filter block, if active]
    process::stereo_output        [Corrosion + post-all filter + peak meters]
```

**Key numbers to watch:**

| Metric | Danger zone |
|--------|-------------|
| `PolytronSynth::process` total | > 50 % of buffer period (e.g. > 5.8 ms at 512 / 44100) |
| `process::voice_sample_loop` | Typically the biggest slice; expect ~60–80 % |
| `process::nam_block` | Can dominate with NAM enabled — check model size |
| Frame-to-frame jitter | > 20 % variance → investigate allocations or locks |

### 1.5  Typical Tracy Workflow

1. Set up a worst-case patch: 16 voices, 8× unison on Osc1, per-voice filter.
2. In Tracy: **Statistics** tab → sort by "Time" → the top entries are your bottlenecks.
3. Click a zone name → **Find Zone** → see min/max/average and histogram.
4. Make an optimisation, rebuild, reconnect, compare.

---

## Part 2 — Criterion Micro-benchmarks

Criterion runs outside the DAW with no audio driver overhead, giving
statistically-stable ns/iter measurements.

### 2.1  Run All Benchmarks

```bash
cargo bench
```

Output lands in `target/criterion/report/index.html` — open it in any browser
for interactive charts.

### 2.2  Run a Specific Group

```bash
cargo bench -- oscillator          # only the oscillator group
cargo bench -- filter/LP24_Classic # single benchmark
```

### 2.3  Compare Two Versions (Baseline Workflow)

```bash
# 1. Capture baseline on the current code
cargo bench -- --save-baseline main

# 2. Make your optimisation (e.g. SIMD unison loop, tanh approx, …)

# 3. Compare against baseline
cargo bench -- --baseline main
```

Criterion prints "Performance has improved" / "Performance has regressed" with
a confidence interval. Any improvement ≥ 5 % is statistically reliable.

### 2.4  What Each Benchmark Covers

| Benchmark group | What it exercises |
|-----------------|-------------------|
| `voice_pool/render_sample_block512` | Full polyphonic mix (osc × 3 + env + LFO + mod matrix) at 1/4/8/16 voices |
| `filter/process_mono_block512` | ZDF ladder and SVF in Clean vs Classic/Raw/Tube (Newton-Raphson cost) |
| `oscillator/render_oscillator_block512` | Single oscillator × 1/4/8 unison, all waveforms incl. PolyBLEP |
| `voice_pool/per_voice_filter_block512` | 16 voices × per-voice ZDF filter — the worst-case scenario |

---

## Part 3 — Reading the Results & Optimising

### 3.1  Decision Tree

```
Tracy says voice_sample_loop dominates?
  │
  ├─ oscillator bench: Saw/Pulse u8 >> Sine u1?
  │    → PolyBLEP or unison loop is hot
  │    → Optimisations: SIMD unison phase advance, fast_tanh, fewer harmonics
  │
  ├─ all waveforms similar?
  │    → Envelope / mod-matrix overhead
  │    → Optimisations: batch envelope coefficients, skip Idle voices earlier
  │
  └─ scales linearly with voice count?
       → Expected — each voice is independent; consider voice stealing threshold

Tracy says filter dominates?
  │
  ├─ filter bench: LP24_Classic >> LP24_Clean?
  │    → Newton-Raphson iterations are costly
  │    → Optimisations: reduce NR steps, use Clean style when drive=0
  │
  └─ filter bench: all styles similar?
       → Coefficient smoothing (smooth_coeffs) or cutoff computation
       → Optimisation: reduce smoothing precision at high sample rates

Tracy says nam_block dominates?
  → NAM is inherently expensive (LSTM/WaveNet)
  → Optimisation: smaller model, reduce buffer size, run NAM at lower rate + resample
```

### 3.2  Quick-Win Optimisation Checklist

- [ ] **`#[inline(always)]` on hot inner functions** — `render_oscillator`,
      `compute_mod_matrix`, `AdsrEnvelope::tick` are called millions of times.
- [ ] **Fast `tanh` approximation** — replace `f32::tanh()` with a polynomial
      (e.g. Pade approximation) in `render_oscillator` / `ZdfLadder::process`.
      Saves ~3–5 ns per call.
- [ ] **Skip silent voices early** — the `if !v.active { continue; }` guard
      already exists; ensure the compiler doesn't reorder it.
- [ ] **Batch envelope coefficients** — compute attack/decay/release coefficients
      once per block (not once per sample).
- [ ] **Per-voice filter: skip when envelope is idle** — when filter_env_amount=0
      and no modulation, use the Clean path unconditionally.
- [ ] **SIMD unison loop** — the inner `for i in 0..count` in `render_oscillator`
      is a good target for `std::simd` or `wide` crate.
- [ ] **Avoid `f32::powf` in hot path** — `2.0_f32.powf(x)` in pitch calculations
      can be replaced with a fast integer+fractional exponent approximation.

### 3.3  Validate With Both Tools

After every optimisation:
1. Run `cargo bench -- --baseline <name>` to confirm the μbench improved.
2. Run the Tracy build in your DAW and verify the zone time dropped.
3. Do an A/B listening test — some "optimisations" subtly change the sound.

---

## Quick Reference

```bash
# Build for profiling
cargo build --release --features profile-with-tracy

# Run standalone with profiling
cargo run  --release --features profile-with-tracy

# Run benchmarks
cargo bench

# Run benchmarks and save baseline
cargo bench -- --save-baseline before_opt

# Compare to saved baseline
cargo bench -- --baseline before_opt

# Open HTML report
start target/criterion/report/index.html
```

