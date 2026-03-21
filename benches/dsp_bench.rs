//! Criterion micro-benchmarks for Polytron's hot DSP paths.
//!
//! Run all benchmarks:
//!   cargo bench
//!
//! Run a specific group (e.g. filter only):
//!   cargo bench --bench dsp_bench -- filter
//!
//! Compare two builds (baseline + candidate):
//!   cargo bench -- --save-baseline main
//!   # make changes ...
//!   cargo bench -- --baseline main
//!
//! HTML reports land in: target/criterion/report/index.html

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use polytron_synth::{
    build_wavetable,
    render_oscillator,
    FilterEngineV3, FilterPosition, FilterStyle, FilterType,
    OscRenderParams, OscState, OscWaveform,
    PolyRenderParams, VoicePool,
    WAVETABLE_SIZE, MAX_VOICES,
};

const SR: f32 = 44100.0;
const BLOCK: usize = 512; // typical DAW buffer size

// ── Voice pool (the main hot path) ───────────────────────────────────────────

/// Benchmark the full polyphonic render loop at 1, 4, 8 and 16 voices.
///
/// This exercises: oscillator synthesis, PolyBLEP, envelopes, LFOs,
/// the mod matrix, and the mix-bus tanh limiter.
fn bench_voice_pool(c: &mut Criterion) {
    let wavetable = build_wavetable();
    let params = PolyRenderParams {
        // Max-stress config: all three oscillators on, 4-voice unison on osc1.
        osc1_waveform: OscWaveform::Saw,
        osc1_level: 1.0,
        osc1_unison_count: 4,
        osc1_unison_detune_cents: 12.0,
        osc2_waveform: OscWaveform::Pulse,
        osc2_level: 0.8,
        osc3_waveform: OscWaveform::Sine,
        osc3_level: 0.3,
        filter_active: false, // filter is benched separately
        ..PolyRenderParams::default()
    };

    let mut group = c.benchmark_group("voice_pool/render_sample_block512");
    for &n_voices in &[1usize, 4, 8, MAX_VOICES] {
        group.bench_with_input(
            BenchmarkId::new("voices", n_voices),
            &n_voices,
            |b, &n| {
                let mut pool = VoicePool::default();
                // Spread notes across a chord so all voices stay active.
                let notes = [48u8, 52, 55, 59, 62, 64, 67, 69, 71, 72, 74, 76, 77, 79, 81, 83];
                for &note in notes.iter().take(n) {
                    pool.note_on(note, 0.8, SR, 0.0);
                }
                b.iter(|| {
                    for _ in 0..BLOCK {
                        criterion::black_box(pool.render_sample(&params, SR, &wavetable));
                    }
                });
            },
        );
    }
    group.finish();
}

// ── Filter ────────────────────────────────────────────────────────────────────

/// Benchmark one block through the ZDF ladder and SVF in every style variant.
///
/// Styles: Clean (exact solve) vs Classic/Raw/Tube (3-step Newton-Raphson + 2× OS).
/// A noticeable gap between Clean and saturating styles reveals NR iteration cost.
fn bench_filter(c: &mut Criterion) {
    // Pre-build a realistic input signal (440 Hz sine at 44100 Hz).
    let input: Vec<f32> = (0..BLOCK)
        .map(|i| (i as f32 * 440.0 / SR * std::f32::consts::TAU).sin())
        .collect();

    let mut group = c.benchmark_group("filter/process_mono_block512");

    let configs: &[(&str, FilterType, FilterStyle)] = &[
        ("LP24_Clean",   FilterType::LP24, FilterStyle::Clean),
        ("LP24_Classic", FilterType::LP24, FilterStyle::Classic),
        ("LP24_Raw",     FilterType::LP24, FilterStyle::Raw),
        ("LP24_Tube",    FilterType::LP24, FilterStyle::Tube),
        ("HP24_Classic", FilterType::HP24, FilterStyle::Classic),
        ("LP12_Classic", FilterType::LP12, FilterStyle::Classic),
        ("BP12_Classic", FilterType::BP12, FilterStyle::Classic),
    ];

    for &(name, ft, fs) in configs {
        group.bench_function(name, |b| {
            let mut filter = FilterEngineV3::default();
            // Trigger the filter envelope so the full tick path runs.
            filter.trigger(1.0);
            b.iter(|| {
                for &x in &input {
                    criterion::black_box(filter.process_mono(
                        x, SR,
                        ft, fs,
                        /* cutoff_hz   */ 2000.0,
                        /* resonance   */ 0.7,
                        /* env_amount  */ 2.0,   // 2 oct sweep
                        /* attack_ms   */ 10.0,
                        /* decay_ms    */ 200.0,
                        /* sustain     */ 0.5,
                        /* release_ms  */ 300.0,
                        /* drive_db    */ 6.0,
                        /* midi_note   */ 60,
                        /* key_track   */ 0.0,
                    ));
                }
            });
        });
    }
    group.finish();
}

// ── Oscillator ────────────────────────────────────────────────────────────────

/// Benchmark a single oscillator at varying unison counts and waveforms.
///
/// The cost scales roughly linearly with unison count; big gaps between
/// waveforms indicate the PolyBLEP correction or wavetable lerp overhead.
fn bench_oscillator(c: &mut Criterion) {
    let wavetable = build_wavetable();
    let mut group = c.benchmark_group("oscillator/render_oscillator_block512");

    let waveforms: &[(&str, OscWaveform)] = &[
        ("Sine",      OscWaveform::Sine),
        ("Saw",       OscWaveform::Saw),
        ("Pulse",     OscWaveform::Pulse),
        ("Triangle",  OscWaveform::Triangle),
        ("Wavetable", OscWaveform::Wavetable),
    ];

    for &(wname, waveform) in waveforms {
        for &unison in &[1usize, 4, 8] {
            let id = format!("{wname}_u{unison}");
            group.bench_function(&id, |b| {
                let mut state = OscState::default();
                let p = OscRenderParams {
                    base_note: 60.0,
                    coarse: 0.0,
                    fine: 0.0,
                    octave: 0,
                    waveform,
                    pulse_width: 0.5,
                    level: 1.0,
                    pan: 0.0,
                    unison_count: unison,
                    unison_detune_cents: 12.0,
                    unison_spread: 0.7,
                    fm_depth: 0.0,
                    fm_input: 0.0,
                };
                b.iter(|| {
                    for _ in 0..BLOCK {
                        criterion::black_box(render_oscillator(&mut state, &p, SR, &wavetable));
                    }
                });
            });
        }
    }
    group.finish();
}

// ── Per-voice filter (worst case) ─────────────────────────────────────────────

/// Benchmark 16 voices with per-voice ZDF filter enabled.
///
/// This is the worst-case scenario: 16 × (oscillators + filter NR iterations).
/// Compare this against `bench_voice_pool` to quantify the filter overhead.
fn bench_per_voice_filter(c: &mut Criterion) {
    let wavetable = build_wavetable();
    let params = PolyRenderParams {
        osc1_waveform: OscWaveform::Saw,
        osc1_level: 1.0,
        osc1_unison_count: 1,
        filter_active: true,
        filter_per_voice: true,
        filter_position: FilterPosition::PostNam,
        filter_type: FilterType::LP24,
        filter_style: FilterStyle::Classic,
        filter_cutoff: 2000.0,
        filter_resonance: 0.7,
        filter_env_amount: 2.0,
        filter_env_attack_s: 0.01,
        filter_env_decay_s: 0.2,
        filter_env_sustain: 0.5,
        filter_env_release_s: 0.3,
        ..PolyRenderParams::default()
    };

    let mut group = c.benchmark_group("voice_pool/per_voice_filter_block512");
    group.bench_function("16_voices_LP24_Classic", |b| {
        let mut pool = VoicePool::default();
        let notes = [48u8, 52, 55, 59, 62, 64, 67, 69, 71, 72, 74, 76, 77, 79, 81, 83];
        for &note in &notes {
            pool.note_on(note, 0.8, SR, 0.0);
        }
        b.iter(|| {
            for _ in 0..BLOCK {
                criterion::black_box(pool.render_sample(&params, SR, &wavetable));
            }
        });
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_voice_pool,
    bench_filter,
    bench_oscillator,
    bench_per_voice_filter
);
criterion_main!(benches);

