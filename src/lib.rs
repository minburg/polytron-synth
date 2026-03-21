/*
 * Copyright (C) 2026 Marinus Burger
 * Polytron — a 3-oscillator polyphonic synthesizer
 */
//! Plugin entry point and top-level orchestration for **Polytron**.
//!
//! ## Signal flow
//!
//! ```text
//! MIDI ──► VoicePool (MAX_VOICES polyphonic voices)
//!               │
//!               │  Per voice:
//!               ├─ Osc1 (waveform, unison, PolyBLEP, FM target)
//!               ├─ Osc2 (waveform, unison, PolyBLEP, FM target)
//!               ├─ Osc3 (waveform, unison — FM source into Osc1/2)
//!               ├─ Noise (white / pink / brown, 1-pole tone filter)
//!               ├─ Amplitude ADSR  ×  velocity sensitivity
//!               ├─ Mod ADSR        →  mod-matrix target
//!               ├─ LFO 1 / LFO 2  →  mod-matrix targets
//!               └─ [optional] per-voice filter (FilterEngineV3)
//!               │
//!               └─► stereo voice mix  (tanh soft-clip at sum)
//!                         │
//!           ┌─────────────┴─────────────┐
//!    [Pre-NAM filter]          [mono down-mix for NAM]
//!           │                           │
//!           └─────────────┬─────────────┘
//!                    [NAM block]
//!                         │
//!              [Post-NAM filter (mono)]
//!                         │
//!              [Corrosion stereo delay]
//!                         │
//!              [Post-All filter (stereo)]
//!                         │
//!              [Output gain → peak meters]
//! ```
//!
//! ## Modulation matrix
//!
//! | Source          | Targets                                                |
//! |-----------------|--------------------------------------------------------|
//! | LFO 1           | Osc1-3 pitch, Osc1-3 level, Filter cutoff, Amp, Pan   |
//! | LFO 2           | same                                                   |
//! | Mod Envelope    | same                                                   |
//! | Velocity        | same (uni-polar source scaled to bi-polar depth)       |
//!
//! ## Module map
//!
//! | Module       | Responsibility                                           |
//! |--------------|----------------------------------------------------------|
//! | `params`     | `KickParams` (TODO: replace with `PolytronParams`)       |
//! | `filter_v3`  | ZDF Moog ladder + TPT SVF filter engine                  |
//! | `corrosion`  | Wow/flutter-style stereo delay effect                    |
//! | `drive`      | Saturation / distortion algorithms                       |
//! | `editor`     | Vizia GUI (unchanged — UI pass deferred)                 |
//! | `nam`        | Neural Amp Modeller block (feature = "nam")              |
use nih_plug::prelude::AtomicF32;
use nih_plug::prelude::*;
use std::cell::RefCell;
use std::f32::consts::{PI, TAU};
use std::num::NonZeroU32;
use std::sync::atomic::Ordering;
use std::sync::Arc;
// ── Modules ───────────────────────────────────────────────────────────────────
mod corrosion;
mod drive;
mod editor;
mod filter;
mod filter_v2;
mod filter_v3;
mod params;
mod presets;
mod voice;
#[cfg(feature = "nam")]
mod nam;
// ── Re-exports ────────────────────────────────────────────────────────────────
pub use filter_v3::{FilterEngineV3, FilterEnvMode, FilterPosition, FilterStyle, FilterType};
pub use params::{PolytronParams, NamModel};
use params::{OscWaveformParam, NoiseColorParam, LfoShapeParam, FmTargetParam, ModTargetParam};
use corrosion::CorrosionState;
// FilterEngineV3 is re-exported below via `pub use filter_v3::{...}`.
// ── Constants ─────────────────────────────────────────────────────────────────
/// Maximum simultaneous polyphonic voices.
pub const MAX_VOICES: usize = 16;
/// Maximum unison sub-voices per oscillator.
pub const MAX_UNISON: usize = 8;
/// Wavetable size — power of two for masking-based index wrapping.
pub const WAVETABLE_SIZE: usize = 2048;
/// NAM normalization target — identical to the kick synth heritage.
#[cfg(feature = "nam")]
const NAM_TARGET_LUFS: f32 = -18.0;
// ── Waveform / noise / LFO enumerations ──────────────────────────────────────
/// Per-oscillator waveform selection.
///
/// All discontinuous shapes (Triangle, Saw, Pulse) use PolyBLEP correction
/// so aliasing is suppressed without a full oversampling stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscWaveform {
    /// Pure sine — no PolyBLEP needed.
    Sine,
    /// Band-limited triangle (integrated PolyBLEP square).
    Triangle,
    /// Band-limited sawtooth (PolyBLEP corrected).
    Saw,
    /// Band-limited pulse/square with per-voice PWM.
    Pulse,
    /// Single-frame additive wavetable (multi-frame morphing: future work).
    Wavetable,
}
/// Which oscillator(s) Osc 3 phase-modulates as an FM source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FmTarget {
    Off,
    /// Osc3 → Osc1 (classic FM pair).
    Osc1,
    /// Osc3 → Osc2.
    Osc2,
    /// Osc3 → Osc1 and Osc2 simultaneously.
    Osc1And2,
}
/// Noise spectral colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseColor {
    /// Flat spectrum — all bins equal energy.
    White,
    /// −3 dB/oct rolloff — equal energy per octave.  Paul Kellett 7-stage.
    Pink,
    /// −6 dB/oct rolloff — Brownian / "red" noise.
    Brown,
}
/// LFO waveform shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoShape {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    /// Random stepped — holds a new value each LFO cycle.
    SampleAndHold,
    /// Random smoothed — glides toward a new target each LFO cycle.
    SampleAndGlide,
}
/// Modulation destinations shared by LFOs, mod envelope, and velocity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModTarget {
    Off,
    Osc1Pitch,
    Osc2Pitch,
    Osc3Pitch,
    /// Pitch offset applied identically to all three oscillators (vibrato).
    AllOscPitch,
    Osc1Level,
    Osc2Level,
    Osc3Level,
    FilterCutoff,
    Amplitude,
    Pan,
    Osc1Pwm,
    Osc2Pwm,
    Osc3Pwm,
}
// ── ADSR Envelope ─────────────────────────────────────────────────────────────
/// Envelope phase tracker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvPhase {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}
/// Generic ADSR envelope with exponential decay / release curves and
/// zero-click retrigger from any level.
///
/// All time parameters are in **seconds**.
/// Decay and Release use an RC one-pole IIR for a natural analogue feel.
/// Attack is linear — avoids the harsh convex onset of a pure exponential.
#[derive(Debug, Clone)]
pub struct AdsrEnvelope {
    pub phase: EnvPhase,
    /// Current output [0, 1].
    pub value: f32,
    /// Elapsed samples within the current phase.
    pub phase_samples: f32,
    /// Level at the moment of the last trigger — attack starts from here.
    pub start_level: f32,
}
impl Default for AdsrEnvelope {
    fn default() -> Self {
        Self { phase: EnvPhase::Idle, value: 0.0, phase_samples: 0.0, start_level: 0.0 }
    }
}
impl AdsrEnvelope {
    /// Trigger (note-on).  `current_level` enables click-free retrigger when
    /// the previous note is still decaying.
    #[inline]
    pub fn trigger(&mut self, current_level: f32) {
        self.start_level   = current_level;
        self.phase         = EnvPhase::Attack;
        self.phase_samples = 0.0;
    }
    /// Release (note-off).
    #[inline]
    pub fn release(&mut self) {
        if self.phase != EnvPhase::Idle {
            self.phase         = EnvPhase::Release;
            self.phase_samples = 0.0;
        }
    }
    /// Advance one sample; returns the current envelope value.
    ///
    /// `attack_s`, `decay_s`, `release_s` — segment durations in seconds.
    /// `sustain` — sustain level [0, 1].
    #[inline]
    pub fn tick(
        &mut self,
        sample_rate: f32,
        attack_s:    f32,
        decay_s:     f32,
        sustain:     f32,
        release_s:   f32,
    ) -> f32 {
        const MIN_T: f32 = 0.0001;
        match self.phase {
            EnvPhase::Idle => {
                self.value = 0.0;
            }
            EnvPhase::Attack => {
                // Linear attack: start_level → 1.0
                let samp = (attack_s.max(MIN_T) * sample_rate).max(1.0);
                let t = (self.phase_samples / samp).clamp(0.0, 1.0);
                self.value = self.start_level + (1.0 - self.start_level) * t;
                self.phase_samples += 1.0;
                if self.phase_samples >= samp {
                    self.value         = 1.0;
                    self.phase         = EnvPhase::Decay;
                    self.phase_samples = 0.0;
                }
            }
            EnvPhase::Decay => {
                // Exponential decay from current → sustain (one-pole IIR).
                let tau   = (decay_s.max(MIN_T) * sample_rate).max(1.0);
                let coeff = (-1.0_f32 / tau).exp();
                self.value = sustain + (self.value - sustain) * coeff;
                self.phase_samples += 1.0;
                if (self.value - sustain).abs() < 0.0005 {
                    self.value         = sustain;
                    self.phase         = EnvPhase::Sustain;
                    self.phase_samples = 0.0;
                }
            }
            EnvPhase::Sustain => {
                self.value = sustain;
            }
            EnvPhase::Release => {
                // Exponential release from current → 0 (one-pole IIR).
                let tau   = (release_s.max(MIN_T) * sample_rate).max(1.0);
                let coeff = (-1.0_f32 / tau).exp();
                self.value *= coeff;
                self.phase_samples += 1.0;
                if self.value < 0.0002 {
                    self.value         = 0.0;
                    self.phase         = EnvPhase::Idle;
                    self.phase_samples = 0.0;
                }
            }
        }
        self.value
    }
}
// ── LFO ──────────────────────────────────────────────────────────────────────
/// Per-voice LFO runtime state.  Retriggered on note-on when configured.
#[derive(Debug, Clone)]
pub struct LfoState {
    /// Current phase [0, 1).
    pub phase: f32,
    /// Last computed output — cached so the voice loop can read it cheaply.
    pub value: f32,
    /// Held value for Sample-and-Hold.
    held_value: f32,
    /// Glide target for Sample-and-Glide.
    glide_target: f32,
    /// Current interpolated value for Sample-and-Glide.
    glide_current: f32,
    /// Per-LFO LCG seed — LFO1 and LFO2 are independently random.
    rng: u32,
}
impl Default for LfoState {
    fn default() -> Self {
        Self {
            phase: 0.0, value: 0.0,
            held_value: 0.0, glide_target: 0.0, glide_current: 0.0,
            rng: 0xDEAD_C0DE,
        }
    }
}
impl LfoState {
    /// Advance by one sample; returns the current bipolar [−1, +1] output.
    #[inline]
    pub fn tick(&mut self, rate_hz: f32, shape: LfoShape, sample_rate: f32) -> f32 {
        let dt   = rate_hz / sample_rate;
        let prev = self.phase;
        self.phase += dt;
        if self.phase >= 1.0 { self.phase -= 1.0; }
        // Cycle-start edge: phase wrapped from near-1 back to near-0.
        let wrapped = prev > 0.9 && self.phase < prev;
        self.value = match shape {
            LfoShape::Sine     => (self.phase * TAU).sin(),
            LfoShape::Triangle =>
                if self.phase < 0.5 { 4.0 * self.phase - 1.0 } else { 3.0 - 4.0 * self.phase },
            LfoShape::SawUp    => 2.0 * self.phase - 1.0,
            LfoShape::SawDown  => 1.0 - 2.0 * self.phase,
            LfoShape::Square   => if self.phase < 0.5 { 1.0 } else { -1.0 },
            LfoShape::SampleAndHold => {
                if wrapped {
                    self.rng       = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
                    self.held_value = (self.rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
                }
                self.held_value
            }
            LfoShape::SampleAndGlide => {
                if wrapped {
                    self.rng         = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
                    self.glide_target = (self.rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
                }
                // One-pole glide toward target; time constant = one LFO period.
                let coeff = 1.0 - (-dt * TAU).exp();
                self.glide_current += (self.glide_target - self.glide_current) * coeff;
                self.glide_current
            }
        };
        self.value
    }
    /// Reset phase to zero (retrigger on note-on when so configured).
    #[inline]
    pub fn retrigger(&mut self) {
        self.phase = 0.0;
    }
}
// ── Oscillator ────────────────────────────────────────────────────────────────
/// PolyBLEP residual correction for anti-aliased waveforms.
///
/// Subtracts the ideal-band-limited Fourier residual around a phase
/// discontinuity to suppress aliasing without full oversampling.
///
/// `t`  = normalised phase [0, 1)
/// `dt` = phase increment per sample (freq / sample_rate)
///
/// Reference: Valimaki & Pakarinen (2006) "Reducing the Aliasing of
/// Nonlinear Waveshaping Using Continuous-Time Convolution".
#[inline(always)]
fn polyblep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}
/// Phase state for one unison sub-voice.
#[derive(Debug, Clone, Default)]
pub struct UnisonSubVoice {
    /// Oscillator phase [0, 1).
    pub phase: f32,
}
/// Complete oscillator state for one of the three oscillators (all unison slots).
#[derive(Debug, Clone)]
pub struct OscState {
    pub sub: [UnisonSubVoice; MAX_UNISON],

    // ── Cached per-slot values ──────────────────────────────────────────────
    // Recomputed only when the relevant params change (not every sample).
    // This moves the expensive powf/cos/sin calls off the per-sample hot path.

    /// Sentinel tracking which params the cache was last built for.
    /// `cache_count == 0` forces a recompute on first use.
    cache_count:         usize,
    cache_detune_cents:  f32,
    cache_spread:        f32,
    cache_pan:           f32,

    /// Per-slot frequency ratio: `2^(detune_semitones_i / 12)`.
    /// Multiply by `base_freq` each sample to get per-slot Hz.
    slot_ratio:   [f32; MAX_UNISON],
    /// Pre-baked cos/sin of the equal-power pan angle for each slot.
    slot_cos_pan: [f32; MAX_UNISON],
    slot_sin_pan: [f32; MAX_UNISON],

    /// Pre-baked cos/sin of the oscillator-level pan angle.
    osc_cos_pan: f32,
    osc_sin_pan: f32,
}
impl Default for OscState {
    fn default() -> Self {
        // Use f32::NAN sentinels so the first call always rebuilds the cache
        // regardless of what param values happen to be on creation.
        Self {
            sub:                std::array::from_fn(|_| UnisonSubVoice::default()),
            cache_count:        0,
            cache_detune_cents: f32::NAN,
            cache_spread:       f32::NAN,
            cache_pan:          f32::NAN,
            slot_ratio:   [1.0; MAX_UNISON],
            slot_cos_pan: [1.0; MAX_UNISON],
            slot_sin_pan: [0.0; MAX_UNISON],
            osc_cos_pan:  1.0,
            osc_sin_pan:  0.0,
        }
    }
}
/// Per-sample render parameters for a single oscillator.
/// Kept as a value type on the stack — no heap allocation.
pub struct OscRenderParams {
    /// Smoothed MIDI note (f32 for portamento / pitch-bend).
    pub base_note: f32,
    /// Coarse semitone offset (integer, stored as f32 for convenience).
    pub coarse: f32,
    /// Fine tune in cents.
    pub fine: f32,
    /// Octave shift (-2 ... +2).
    pub octave: i32,
    pub waveform: OscWaveform,
    /// Pulse width [0.05, 0.95] — only used for `Pulse`.
    pub pulse_width: f32,
    /// Oscillator output level [0, 1] — after velocity scaling.
    pub level: f32,
    /// Oscillator stereo pan (-1 = full L, +1 = full R).
    pub pan: f32,
    /// Active unison voice count [1, MAX_UNISON].
    pub unison_count: usize,
    /// Total unison detune width in cents (spread symmetrically around centre).
    pub unison_detune_cents: f32,
    /// Unison stereo spread [0, 1].
    pub unison_spread: f32,
    /// FM phase modulation depth (0 = off; 1 = one full phase cycle per carrier cycle).
    pub fm_depth: f32,
    /// Incoming FM signal from the source oscillator's mono output.
    pub fm_input: f32,
}
/// Convert a (possibly fractional) MIDI note number to Hz.
#[inline(always)]
fn midi_to_hz(note: f32) -> f32 {
    440.0 * 2.0_f32.powf((note - 69.0) / 12.0)
}
/// Render one stereo sample from a single oscillator, updating its phase state.
///
/// Returns `(left, right)` before the oscillator's own pan is applied; voice-
/// level panning is applied by the caller on top.
///
/// Details:
///  - PolyBLEP is applied to Triangle, Saw, and Pulse.
///  - Unison sub-voices are summed and normalised by sqrt(N) (constant loudness).
///  - Equal-power panning is used for both unison spread and oscillator pan.
///  - FM is implemented as phase modulation:
///    `phase_modulated = phase + fm_input * fm_depth * dt`
#[inline]
pub fn render_oscillator(
    state:       &mut OscState,
    p:           &OscRenderParams,
    sample_rate:  f32,
    wavetable:   &[f32; WAVETABLE_SIZE],
) -> (f32, f32) {
    if p.level == 0.0 || p.unison_count == 0 { return (0.0, 0.0); }
    let semitone_offset = p.coarse + p.fine / 100.0 + p.octave as f32 * 12.0;
    let base_freq       = midi_to_hz(p.base_note + semitone_offset);
    let count           = p.unison_count.clamp(1, MAX_UNISON);

    // ── Cache rebuild (only when unison / pan params change) ─────────────────
    // powf and cos/sin are expensive (~30–100 cycles each); hoisting them off
    // the per-sample hot path into this rarely-invalidated cache drops the
    // u1→u4 scaling from ~6× back to the expected ~4×.
    if state.cache_count        != count
        || state.cache_detune_cents != p.unison_detune_cents
        || state.cache_spread       != p.unison_spread
        || state.cache_pan          != p.pan
    {
        for i in 0..count {
            let detune_semitones = if count == 1 {
                0.0
            } else {
                let t = i as f32 / (count - 1) as f32;
                (t * 2.0 - 1.0) * p.unison_detune_cents / 200.0
            };
            // 2^(semitones/12): converts semitone detune to a freq multiplier.
            state.slot_ratio[i] = 2.0_f32.powf(detune_semitones / 12.0);

            let slot_pan = if count == 1 {
                0.0
            } else {
                let t = i as f32 / (count - 1) as f32;
                (t * 2.0 - 1.0) * p.unison_spread
            };
            let angle = (slot_pan + 1.0) * 0.5 * (PI * 0.5);
            state.slot_cos_pan[i] = angle.cos();
            state.slot_sin_pan[i] = angle.sin();
        }

        let osc_angle = (p.pan + 1.0) * 0.5 * (PI * 0.5);
        state.osc_cos_pan = osc_angle.cos();
        state.osc_sin_pan = osc_angle.sin();

        state.cache_count        = count;
        state.cache_detune_cents = p.unison_detune_cents;
        state.cache_spread       = p.unison_spread;
        state.cache_pan          = p.pan;
    }

    let mut sum_l = 0.0_f32;
    let mut sum_r = 0.0_f32;

    for i in 0..count {
        let sub = &mut state.sub[i];

        // base_freq changes every sample (portamento), but slot_ratio[i] is
        // cached — so this is one multiply instead of one powf per slot.
        let freq = base_freq * state.slot_ratio[i];
        let dt   = freq / sample_rate;

        // Phase modulation (FM).
        let pm       = p.fm_input * p.fm_depth * dt;
        let phase_pm = (sub.phase + pm).rem_euclid(1.0);

        // ── Waveform synthesis ───────────────────────────────────────────────
        let sample = match p.waveform {
            OscWaveform::Sine => (phase_pm * TAU).sin(),

            OscWaveform::Triangle => {
                // Branchless bipolar triangle via abs(): compiles to a single
                // ANDPS (bit-mask), eliminating the ~20% branch-mispredict rate
                // the original if/else produced.
                // Formula: 1 - |2·φ - 1| · 2   →  range [-1, +1], peaks at φ = 0.5.
                let naive = 1.0 - (2.0 * phase_pm - 1.0).abs() * 2.0;
                let b0 = polyblep(phase_pm, dt);
                // fract() is branchless for values in [0.5, 1.5), equivalent
                // to rem_euclid(1.0) but a single instruction on x86.
                let b1 = polyblep((phase_pm + 0.5).fract(), dt);
                naive + b0 * 2.0 - b1 * 2.0
            }

            OscWaveform::Saw => {
                (2.0 * phase_pm - 1.0) - polyblep(phase_pm, dt)
            }

            OscWaveform::Pulse => {
                let pw    = p.pulse_width.clamp(0.05, 0.95);
                let naive = if phase_pm < pw { 1.0_f32 } else { -1.0_f32 };
                let b_rise = polyblep(phase_pm, dt);
                let b_fall = polyblep((phase_pm - pw).rem_euclid(1.0), dt);
                (naive - b_rise + b_fall) - (2.0 * pw - 1.0)
            }

            OscWaveform::Wavetable => {
                let idx_f = phase_pm * WAVETABLE_SIZE as f32;
                let idx_a = idx_f as usize % WAVETABLE_SIZE;
                let idx_b = (idx_a + 1) % WAVETABLE_SIZE;
                let frac  = idx_f.fract();
                wavetable[idx_a] * (1.0 - frac) + wavetable[idx_b] * frac
            }
        };

        // Advance phase.
        sub.phase += dt;
        if sub.phase >= 1.0 { sub.phase -= 1.0; }

        // Use cached pan coefficients — avoids cos/sin per slot per sample.
        sum_l += sample * state.slot_cos_pan[i];
        sum_r += sample * state.slot_sin_pan[i];
    }

    // Normalise by sqrt(count) so loudness is constant regardless of unison count.
    let norm = 1.0 / (count as f32).sqrt();
    // Apply cached oscillator-level pan.
    (
        sum_l * norm * p.level * state.osc_cos_pan,
        sum_r * norm * p.level * state.osc_sin_pan,
    )
}
// ── Noise oscillator ──────────────────────────────────────────────────────────
/// Per-voice noise state — fully on the stack, no heap allocation.
#[derive(Debug, Clone)]
pub struct NoiseState {
    /// Paul Kellett 7-stage pink-noise filter bank.
    pink_b: [f32; 7],
    /// Brown noise integrator.
    brown_acc: f32,
    /// 1-pole IIR state for the noise tone-shaping lowpass.
    tone_lp: f32,
    /// Per-voice LCG seed for uncorrelated noise between voices.
    rng: u32,
}
impl Default for NoiseState {
    fn default() -> Self {
        Self { pink_b: [0.0; 7], brown_acc: 0.0, tone_lp: 0.0, rng: 0x1234_ABCD }
    }
}
/// Generate one noise sample with the given colour and apply a 1-pole lowpass
/// tone control.
///
/// Entirely stack-allocated and allocation-free — safe for the audio thread.
///
/// `tone_hz` — lowpass cutoff in Hz.  0.0 or >= Nyquist = bypass.
#[inline]
pub fn render_noise(
    s:           &mut NoiseState,
    color:        NoiseColor,
    level:        f32,
    tone_hz:      f32,
    sample_rate:  f32,
) -> f32 {
    if level == 0.0 { return 0.0; }
    s.rng = s.rng.wrapping_mul(1664525).wrapping_add(1013904223);
    let white = (s.rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
    let raw = match color {
        NoiseColor::White => white,
        NoiseColor::Pink => {
            // Paul Kellett's refined approximation — 7 one-pole filters.
            s.pink_b[0] =  0.99886 * s.pink_b[0] + white *  0.0555179;
            s.pink_b[1] =  0.99332 * s.pink_b[1] + white *  0.0750759;
            s.pink_b[2] =  0.96900 * s.pink_b[2] + white *  0.1538520;
            s.pink_b[3] =  0.86650 * s.pink_b[3] + white *  0.3104856;
            s.pink_b[4] =  0.55000 * s.pink_b[4] + white *  0.5329522;
            s.pink_b[5] = -0.76160 * s.pink_b[5] - white *  0.0168980;
            let sum = s.pink_b[0] + s.pink_b[1] + s.pink_b[2]
                    + s.pink_b[3] + s.pink_b[4] + s.pink_b[5]
                    + s.pink_b[6] + white * 0.5362;
            s.pink_b[6] = white * 0.115926;
            sum * 0.11 // calibrated to match white noise loudness
        }
        NoiseColor::Brown => {
            // Leaky integrator for brown (Brownian / red) noise.
            // Pole at 0.9999 ≈ 0.7 Hz gives the characteristic 1/f² slope.
            // Steady-state RMS of the accumulator with uniform[-1,1] input:
            //   σ = g / sqrt(1 − a²) × sqrt(1/3) ≈ 0.02/0.01414 × 0.577 ≈ 0.816
            // The original factor of 3.5 gave output RMS ≈ 2.86 → constant clipping.
            // 0.7 brings output RMS to ≈ 0.57, matching white/pink loudness.
            s.brown_acc = 0.9999 * s.brown_acc + 0.02 * white;
            s.brown_acc * 0.7
        }
    };
    // 1-pole tone-shaping lowpass.
    let out = if tone_hz > 20.0 && tone_hz < sample_rate * 0.499 {
        let a = (-TAU * tone_hz / sample_rate).exp();
        s.tone_lp = a * s.tone_lp + (1.0 - a) * raw;
        s.tone_lp
    } else {
        raw
    };
    out * level
}
// ── Modulation matrix ─────────────────────────────────────────────────────────
/// Accumulated modulation deltas for one voice, one sample.
/// All fields default to zero so unrouted targets are free.
#[derive(Debug, Clone, Default)]
pub struct ModMatrix {
    /// Pitch offsets in semitones.
    pub osc1_pitch: f32,
    pub osc2_pitch: f32,
    pub osc3_pitch: f32,
    /// Level multiplier deltas — applied as `level * (1 + delta).max(0)`.
    pub osc1_level: f32,
    pub osc2_level: f32,
    pub osc3_level: f32,
    /// Cutoff offset in octaves — applied as `cutoff_hz * 2^delta`.
    pub filter_cutoff: f32,
    /// Amplitude multiplier delta.
    pub amplitude: f32,
    /// Pan delta [-1, +1].
    pub pan: f32,
    /// Pulse-width deltas (additive to base pw).
    pub osc1_pwm: f32,
    pub osc2_pwm: f32,
    pub osc3_pwm: f32,
}
/// Route a scaled mod-source value to the appropriate field in the matrix.
#[inline]
fn apply_mod_source(mm: &mut ModMatrix, target: ModTarget, value: f32) {
    match target {
        ModTarget::Off          => {}
        ModTarget::Osc1Pitch    => mm.osc1_pitch    += value,
        ModTarget::Osc2Pitch    => mm.osc2_pitch    += value,
        ModTarget::Osc3Pitch    => mm.osc3_pitch    += value,
        ModTarget::AllOscPitch  => { mm.osc1_pitch  += value; mm.osc2_pitch += value; mm.osc3_pitch += value; }
        ModTarget::Osc1Level    => mm.osc1_level    += value,
        ModTarget::Osc2Level    => mm.osc2_level    += value,
        ModTarget::Osc3Level    => mm.osc3_level    += value,
        ModTarget::FilterCutoff => mm.filter_cutoff += value,
        ModTarget::Amplitude    => mm.amplitude     += value,
        ModTarget::Pan          => mm.pan            += value,
        ModTarget::Osc1Pwm      => mm.osc1_pwm      += value,
        ModTarget::Osc2Pwm      => mm.osc2_pwm      += value,
        ModTarget::Osc3Pwm      => mm.osc3_pwm      += value,
    }
}
/// Compute the full ModMatrix for one voice from pre-computed source values.
#[inline]
fn compute_mod_matrix(
    lfo1:     f32,
    lfo2:     f32,
    mod_env:  f32,
    velocity: f32,
    p:        &PolyRenderParams,
) -> ModMatrix {
    let mut mm = ModMatrix::default();
    apply_mod_source(&mut mm, p.lfo1_target,    lfo1    * p.lfo1_depth);
    apply_mod_source(&mut mm, p.lfo2_target,    lfo2    * p.lfo2_depth);
    apply_mod_source(&mut mm, p.mod_env_target, mod_env * p.mod_env_depth);
    // Velocity is unipolar [0, 1]; centre it so depth +-1 spans the full range.
    apply_mod_source(&mut mm, p.vel_mod_target, (velocity * 2.0 - 1.0) * p.vel_mod_depth);
    mm
}




// -- Param enum -> audio-thread enum conversions ----------------------------------
#[inline] fn waveform_from_param(p: OscWaveformParam) -> OscWaveform {
    match p {
        OscWaveformParam::Sine      => OscWaveform::Sine,
        OscWaveformParam::Triangle  => OscWaveform::Triangle,
        OscWaveformParam::Saw       => OscWaveform::Saw,
        OscWaveformParam::Pulse     => OscWaveform::Pulse,
        OscWaveformParam::Wavetable => OscWaveform::Wavetable,
    }
}
#[inline] fn noise_color_from_param(p: NoiseColorParam) -> NoiseColor {
    match p {
        NoiseColorParam::White => NoiseColor::White,
        NoiseColorParam::Pink  => NoiseColor::Pink,
        NoiseColorParam::Brown => NoiseColor::Brown,
    }
}
#[inline] fn lfo_shape_from_param(p: LfoShapeParam) -> LfoShape {
    match p {
        LfoShapeParam::Sine           => LfoShape::Sine,
        LfoShapeParam::Triangle       => LfoShape::Triangle,
        LfoShapeParam::SawUp          => LfoShape::SawUp,
        LfoShapeParam::SawDown        => LfoShape::SawDown,
        LfoShapeParam::Square         => LfoShape::Square,
        LfoShapeParam::SampleAndHold  => LfoShape::SampleAndHold,
        LfoShapeParam::SampleAndGlide => LfoShape::SampleAndGlide,
    }
}
#[inline] fn fm_target_from_param(p: FmTargetParam) -> FmTarget {
    match p {
        FmTargetParam::Off      => FmTarget::Off,
        FmTargetParam::Osc1     => FmTarget::Osc1,
        FmTargetParam::Osc2     => FmTarget::Osc2,
        FmTargetParam::Osc1And2 => FmTarget::Osc1And2,
    }
}
#[inline] fn mod_target_from_param(p: ModTargetParam) -> ModTarget {
    match p {
        ModTargetParam::Off          => ModTarget::Off,
        ModTargetParam::Osc1Pitch    => ModTarget::Osc1Pitch,
        ModTargetParam::Osc2Pitch    => ModTarget::Osc2Pitch,
        ModTargetParam::Osc3Pitch    => ModTarget::Osc3Pitch,
        ModTargetParam::AllOscPitch  => ModTarget::AllOscPitch,
        ModTargetParam::Osc1Level    => ModTarget::Osc1Level,
        ModTargetParam::Osc2Level    => ModTarget::Osc2Level,
        ModTargetParam::Osc3Level    => ModTarget::Osc3Level,
        ModTargetParam::FilterCutoff => ModTarget::FilterCutoff,
        ModTargetParam::Amplitude    => ModTarget::Amplitude,
        ModTargetParam::Pan          => ModTarget::Pan,
    }
}



// ── Polyphonic voice ──────────────────────────────────────────────────────────
/// Complete state for one polyphonic voice — owned by VoicePool.
///
/// Each voice is entirely self-contained; oscillators, envelopes, LFOs, noise,
/// and optional per-voice filter are all stored here.  This means the render
/// loop has no shared mutable state between voices.
#[derive(Debug, Clone)]
pub struct PolyVoice {
    /// True while the voice is producing sound.
    pub active: bool,
    /// MIDI note [0, 127] that triggered this voice.
    pub note: u8,
    /// Smoothed playback frequency (Hz) — used for portamento glide.
    pub note_hz_smoothed: f32,
    /// Trigger velocity [0, 1].
    pub velocity: f32,
    /// True after note-off; voice lives until the amp envelope reaches Idle.
    pub releasing: bool,
    /// Sample count at voice allocation — for oldest-note voice stealing.
    pub age: u64,
    pub osc1: OscState,
    pub osc2: OscState,
    pub osc3: OscState,
    pub noise: NoiseState,
    /// Main amplitude envelope.
    pub amp_env: AdsrEnvelope,
    /// Auxiliary mod envelope (routed through mod matrix, default: filter cutoff).
    pub mod_env: AdsrEnvelope,
    /// Per-voice LFOs, retriggered on note-on.
    pub lfo1: LfoState,
    pub lfo2: LfoState,
    /// When `filter_per_voice` is true each voice owns its own ZDF filter so
    /// per-voice filter envelopes are fully independent with no bleed-through.
    pub filter: FilterEngineV3,
    /// Tiny random pitch offset in cents, seeded at note-on.
    /// Recreates the subtle analogue instability of a real polysynth.
    pub analog_drift_cents: f32,
    /// Stereo pan position: key-position spread + small random per-voice offset.
    pub voice_pan: f32,
}
impl Default for PolyVoice {
    fn default() -> Self {
        Self {
            active: false, note: 0, note_hz_smoothed: 440.0,
            velocity: 1.0, releasing: false, age: 0,
            osc1: OscState::default(), osc2: OscState::default(), osc3: OscState::default(),
            noise: NoiseState::default(),
            amp_env: AdsrEnvelope::default(), mod_env: AdsrEnvelope::default(),
            lfo1: LfoState::default(), lfo2: LfoState::default(),
            filter: FilterEngineV3::default(),
            analog_drift_cents: 0.0, voice_pan: 0.0,
        }
    }
}
// ── Voice pool ────────────────────────────────────────────────────────────────
/// Manages MAX_VOICES polyphonic voices with allocation, release, and
/// oldest-note voice stealing.
pub struct VoicePool {
    pub voices: Box<[PolyVoice; MAX_VOICES]>,
    /// Monotonic sample counter used for voice-age comparisons.
    pub sample_clock: u64,
    /// RNG for seeding per-voice analog drift + voice pan.
    rng: u32,
}
impl Default for VoicePool {
    fn default() -> Self {
        Self {
            voices: Box::new(std::array::from_fn(|_| PolyVoice::default())),
            sample_clock: 0,
            rng: 0xC0FF_EE_AB,
        }
    }
}
impl VoicePool {
    /// Allocate or steal a voice for a note-on event.
    ///
    /// Priority:
    ///   1. Same note already sounding (retrigger without stealing).
    ///   2. Idle (inactive) voice.
    ///   3. Voice in the Release phase (note already off).
    ///   4. Oldest active voice (forced steal).
    pub fn note_on(
        &mut self,
        note:        u8,
        velocity:    f32,
        sample_rate: f32,
        portamento_s: f32,
    ) {
        // 1. Same note retrigger.
        if let Some(v) = self.voices.iter_mut().find(|v| v.active && v.note == note) {
            init_voice(v, note, velocity, self.sample_clock, &mut self.rng, portamento_s);
            return;
        }
        // 2. Idle voice.
        if let Some(v) = self.voices.iter_mut().find(|v| !v.active) {
            init_voice(v, note, velocity, self.sample_clock, &mut self.rng, portamento_s);
            return;
        }
        // 3. Releasing voice.
        if let Some(v) = self.voices.iter_mut().find(|v| v.releasing) {
            init_voice(v, note, velocity, self.sample_clock, &mut self.rng, portamento_s);
            return;
        }
        // 4. Oldest active voice (steal).
        if let Some(v) = self.voices.iter_mut().min_by_key(|v| v.age) {
            init_voice(v, note, velocity, self.sample_clock, &mut self.rng, portamento_s);
        }
    }
    /// Begin the Release phase for all voices playing the given MIDI note.
    pub fn note_off(&mut self, note: u8) {
        for v in self.voices.iter_mut() {
            if v.active && v.note == note && !v.releasing {
                v.releasing = true;
                v.amp_env.release();
                v.mod_env.release();
                v.filter.release(); // release the per-voice filter envelope
            }
        }
    }
    /// Silence all voices immediately (MIDI All Notes Off / plugin reset).
    pub fn all_notes_off(&mut self) {
        for v in self.voices.iter_mut() { *v = PolyVoice::default(); }
    }
    /// Advance all active voices by one sample and return the accumulated
    /// stereo output `(left, right)`.
    pub fn render_sample(
        &mut self,
        params:    &PolyRenderParams,
        sr:         f32,
        wavetable: &[f32; WAVETABLE_SIZE],
    ) -> (f32, f32) {
        profiling::scope!("VoicePool::render_sample");
        self.sample_clock = self.sample_clock.wrapping_add(1);
        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;
        for v in self.voices.iter_mut() {
            if !v.active { continue; }
            // Portamento: smooth the playback frequency toward target.
            let target_hz = midi_to_hz(v.note as f32 + params.pitch_bend_semitones);
            if params.portamento_s > 0.001 {
                let coeff = 1.0 - (-1.0 / (params.portamento_s * sr)).exp();
                v.note_hz_smoothed += (target_hz - v.note_hz_smoothed) * coeff;
            } else {
                v.note_hz_smoothed = target_hz;
            }
            // Back-convert smoothed Hz to a fractional MIDI note for the oscillators.
            let smoothed_note = 69.0 + 12.0 * (v.note_hz_smoothed / 440.0).log2();
            // LFO ticks
            let lfo1_val = v.lfo1.tick(params.lfo1_rate, params.lfo1_shape, sr);
            let lfo2_val = v.lfo2.tick(params.lfo2_rate, params.lfo2_shape, sr);
            // Envelope ticks
            let amp_val = v.amp_env.tick(
                sr, params.amp_attack_s, params.amp_decay_s,
                params.amp_sustain, params.amp_release_s,
            );
            let mod_val = v.mod_env.tick(
                sr, params.mod_env_attack_s, params.mod_env_decay_s,
                params.mod_env_sustain, params.mod_env_release_s,
            );
            // Deactivate once the amp envelope finishes its release tail.
            if v.amp_env.phase == EnvPhase::Idle && v.releasing {
                v.active = false;
                continue;
            }
            // Modulation matrix
            let mm = compute_mod_matrix(lfo1_val, lfo2_val, mod_val, v.velocity, params);
            // Render Osc3 first — it is the FM source for Osc1 and/or Osc2.
            // All pitch translation is baked into base_note for Osc3.
            let osc3_p = OscRenderParams {
                base_note: smoothed_note
                    + params.osc3_coarse
                    + params.osc3_fine / 100.0
                    + params.osc3_octave as f32 * 12.0
                    + mm.osc3_pitch
                    + v.analog_drift_cents / 100.0,
                coarse: 0.0, fine: 0.0, octave: 0,
                waveform:     params.osc3_waveform,
                pulse_width:  (params.osc3_pw + mm.osc3_pwm).clamp(0.05, 0.95),
                level:        params.osc3_level * (1.0 + mm.osc3_level).max(0.0),
                pan:          params.osc3_pan,
                unison_count: params.osc3_unison_count,
                unison_detune_cents: params.osc3_unison_detune_cents,
                unison_spread: params.osc3_unison_spread,
                fm_depth: 0.0, fm_input: 0.0,
            };
            let (osc3_l, osc3_r) = render_oscillator(&mut v.osc3, &osc3_p, sr, wavetable);
            let fm_mono = (osc3_l + osc3_r) * 0.5;
            // Render Osc1
            let osc1_fm = if matches!(params.fm_target, FmTarget::Osc1 | FmTarget::Osc1And2) { fm_mono } else { 0.0 };
            let osc1_p  = OscRenderParams {
                base_note: smoothed_note + mm.osc1_pitch + v.analog_drift_cents / 100.0,
                coarse: params.osc1_coarse, fine: params.osc1_fine, octave: params.osc1_octave,
                waveform:     params.osc1_waveform,
                pulse_width:  (params.osc1_pw + mm.osc1_pwm).clamp(0.05, 0.95),
                level:        params.osc1_level * (1.0 + mm.osc1_level).max(0.0),
                pan:          params.osc1_pan,
                unison_count: params.osc1_unison_count,
                unison_detune_cents: params.osc1_unison_detune_cents,
                unison_spread: params.osc1_unison_spread,
                fm_depth: params.osc1_fm_depth, fm_input: osc1_fm,
            };
            let (osc1_l, osc1_r) = render_oscillator(&mut v.osc1, &osc1_p, sr, wavetable);
            // Render Osc2
            let osc2_fm = if matches!(params.fm_target, FmTarget::Osc2 | FmTarget::Osc1And2) { fm_mono } else { 0.0 };
            let osc2_p  = OscRenderParams {
                base_note: smoothed_note + mm.osc2_pitch + v.analog_drift_cents / 100.0,
                coarse: params.osc2_coarse, fine: params.osc2_fine, octave: params.osc2_octave,
                waveform:     params.osc2_waveform,
                pulse_width:  (params.osc2_pw + mm.osc2_pwm).clamp(0.05, 0.95),
                level:        params.osc2_level * (1.0 + mm.osc2_level).max(0.0),
                pan:          params.osc2_pan,
                unison_count: params.osc2_unison_count,
                unison_detune_cents: params.osc2_unison_detune_cents,
                unison_spread: params.osc2_unison_spread,
                fm_depth: params.osc2_fm_depth, fm_input: osc2_fm,
            };
            let (osc2_l, osc2_r) = render_oscillator(&mut v.osc2, &osc2_p, sr, wavetable);
            // Noise oscillator
            let noise_s = render_noise(
                &mut v.noise, params.noise_color, params.noise_level, params.noise_tone_hz, sr,
            );
            // Oscillator mix
            let mix_l = osc1_l + osc2_l + osc3_l + noise_s;
            let mix_r = osc1_r + osc2_r + osc3_r + noise_s;
            // Amplitude envelope x velocity scaling x amplitude mod.
            // `vel_to_level` = 0: all velocities play at full level.
            //                = 1: velocity directly scales amplitude.
            let vel_scale = 1.0 - params.vel_to_level * (1.0 - v.velocity);
            let amp = amp_val * vel_scale * (1.0 + mm.amplitude).max(0.0);
            let mix_l = mix_l * amp;
            let mix_r = mix_r * amp;
            // Per-voice filter (optional)
            let (voiced_l, voiced_r) = if params.filter_per_voice && params.filter_active {
                // Mod matrix applies cutoff modulation in octaves.
                let cutoff_hz = params.filter_cutoff * 2.0_f32.powf(mm.filter_cutoff);
                let (fl, fr) = v.filter.process_stereo(
                    mix_l, mix_r, sr,
                    params.filter_type, params.filter_style,
                    cutoff_hz, params.filter_resonance,
                    params.filter_env_amount,
                    params.filter_env_attack_s  * 1000.0,  // s -> ms
                    params.filter_env_decay_s   * 1000.0,
                    params.filter_env_sustain,
                    params.filter_env_release_s * 1000.0,
                    params.filter_drive, v.note, params.filter_key_track,
                );
                let w = params.filter_wet;
                (fl * w + mix_l * (1.0 - w), fr * w + mix_r * (1.0 - w))
            } else {
                (mix_l, mix_r)
            };
            // Voice stereo pan
            let pan   = (v.voice_pan + mm.pan).clamp(-1.0, 1.0);
            let angle = (pan + 1.0) * 0.5 * (PI * 0.5);
            out_l += voiced_l * angle.cos();
            out_r += voiced_r * angle.sin();
        }
        // Gentle tanh soft-clip at the mix bus.  With 16 voices at full amplitude
        // the summed output can be very loud; tanh acts as a mix-bus "limiter"
        // rather than a harsh hard clip.
        (out_l.tanh(), out_r.tanh())
    }
}
/// Initialise (or retrigger) a single voice for a note-on event.
///
/// When portamento is active and the voice was already playing, `note_hz_smoothed`
/// is preserved so the pitch glides smoothly from the old note to the new one.
fn init_voice(
    v:           &mut PolyVoice,
    note:         u8,
    velocity:     f32,
    sample_clock: u64,
    rng:         &mut u32,
    portamento_s: f32,
) {
    if !v.active || portamento_s <= 0.001 {
        v.note_hz_smoothed = midi_to_hz(note as f32);
    }
    v.active    = true;
    v.note      = note;
    v.velocity  = velocity;
    v.releasing = false;
    v.age       = sample_clock;
    // Per-voice analog pitch drift: +-1 cent of static offset, re-seeded per note-on
    // so every note sounds slightly unique — like a real polysynth.
    *rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
    v.analog_drift_cents = (*rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
    // Per-voice pan: slight spread by key position (low=L, high=R) plus noise.
    // Keeps the stereo image wide and natural without hard panning.
    *rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
    let rnd_pan = (*rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
    let key_pan = ((note as f32 - 60.0) / 48.0).clamp(-1.0, 1.0);
    v.voice_pan = key_pan * 0.3 + rnd_pan * 0.15;
    // Click-free retrigger: attack starts from the current envelope level.
    let cur_amp = v.amp_env.value;
    v.amp_env.trigger(cur_amp);
    v.mod_env.trigger(0.0);
    v.lfo1.retrigger();
    v.lfo2.retrigger();
    v.filter.trigger(velocity);
}
// ── PolyRenderParams ──────────────────────────────────────────────────────────
/// Block-rate snapshot of every synthesis parameter.
///
/// Built once per process block from the nih-plug atomic parameter store
/// and passed as a read-only reference into the per-sample voice loop.
/// This amortises atomic loads and makes the sample-level code parameter-
/// store-agnostic.
///
/// TODO: populate from PolytronParams once that struct is defined in params.rs.
#[derive(Debug, Clone)]
pub struct PolyRenderParams {
    // Global
    pub portamento_s: f32,
    pub pitch_bend_semitones: f32,
    pub vel_to_level: f32,
    pub output_gain: f32,
    // NAM
    pub nam_active: bool,
    pub nam_input_gain_db: f32,
    // Oscillator 1
    pub osc1_waveform: OscWaveform,
    pub osc1_level: f32,
    pub osc1_coarse: f32,
    pub osc1_fine: f32,
    pub osc1_octave: i32,
    pub osc1_pan: f32,
    pub osc1_pw: f32,
    pub osc1_unison_count: usize,
    pub osc1_unison_detune_cents: f32,
    pub osc1_unison_spread: f32,
    pub osc1_fm_depth: f32,
    // Oscillator 2
    pub osc2_waveform: OscWaveform,
    pub osc2_level: f32,
    pub osc2_coarse: f32,
    pub osc2_fine: f32,
    pub osc2_octave: i32,
    pub osc2_pan: f32,
    pub osc2_pw: f32,
    pub osc2_unison_count: usize,
    pub osc2_unison_detune_cents: f32,
    pub osc2_unison_spread: f32,
    pub osc2_fm_depth: f32,
    // Oscillator 3 (also FM source)
    pub osc3_waveform: OscWaveform,
    pub osc3_level: f32,
    pub osc3_coarse: f32,
    pub osc3_fine: f32,
    pub osc3_octave: i32,
    pub osc3_pan: f32,
    pub osc3_pw: f32,
    pub osc3_unison_count: usize,
    pub osc3_unison_detune_cents: f32,
    pub osc3_unison_spread: f32,
    /// Which oscillator(s) Osc3 phase-modulates.
    pub fm_target: FmTarget,
    // Noise
    pub noise_color: NoiseColor,
    pub noise_level: f32,
    /// 1-pole lowpass tone cutoff for noise shaping (Hz; 0 = bypass).
    pub noise_tone_hz: f32,
    // Amplitude ADSR (seconds)
    pub amp_attack_s: f32,
    pub amp_decay_s: f32,
    pub amp_sustain: f32,
    pub amp_release_s: f32,
    // Mod ADSR (seconds)
    pub mod_env_attack_s: f32,
    pub mod_env_decay_s: f32,
    pub mod_env_sustain: f32,
    pub mod_env_release_s: f32,
    pub mod_env_depth: f32,
    pub mod_env_target: ModTarget,
    // LFO 1
    pub lfo1_shape: LfoShape,
    pub lfo1_rate: f32,
    pub lfo1_depth: f32,
    pub lfo1_target: ModTarget,
    pub lfo1_retrigger: bool,
    // LFO 2
    pub lfo2_shape: LfoShape,
    pub lfo2_rate: f32,
    pub lfo2_depth: f32,
    pub lfo2_target: ModTarget,
    pub lfo2_retrigger: bool,
    // Filter
    pub filter_active: bool,
    /// When true, each voice uses its own FilterEngineV3 instance.
    /// When false, a single global filter processes the summed mix.
    pub filter_per_voice: bool,
    pub filter_position: FilterPosition,
    pub filter_type: FilterType,
    pub filter_style: FilterStyle,
    pub filter_cutoff: f32,
    pub filter_resonance: f32,
    pub filter_drive: f32,
    pub filter_key_track: f32,
    pub filter_wet: f32,
    pub filter_env_amount: f32,
    pub filter_env_attack_s: f32,
    pub filter_env_decay_s: f32,
    pub filter_env_sustain: f32,
    pub filter_env_release_s: f32,
    /// true = Trigger mode (fire-and-forget A→D→S→R regardless of note length).
    /// false = Gate mode (hold at sustain while note is held, release on note-off).
    pub filter_env_trigger: bool,
    // Velocity mod
    pub vel_mod_depth: f32,
    pub vel_mod_target: ModTarget,
}
impl Default for PolyRenderParams {
    fn default() -> Self {
        Self {
            portamento_s: 0.0, pitch_bend_semitones: 0.0,
            vel_to_level: 0.5, output_gain: 1.0,
            nam_active: false, nam_input_gain_db: 0.0,
            osc1_waveform: OscWaveform::Saw, osc1_level: 1.0,
            osc1_coarse: 0.0, osc1_fine: 0.0, osc1_octave: 0, osc1_pan: 0.0, osc1_pw: 0.5,
            osc1_unison_count: 1, osc1_unison_detune_cents: 10.0, osc1_unison_spread: 0.7,
            osc1_fm_depth: 0.0,
            osc2_waveform: OscWaveform::Saw, osc2_level: 0.0,
            osc2_coarse: 0.0, osc2_fine: 0.0, osc2_octave: 0, osc2_pan: 0.0, osc2_pw: 0.5,
            osc2_unison_count: 1, osc2_unison_detune_cents: 10.0, osc2_unison_spread: 0.7,
            osc2_fm_depth: 0.0,
            osc3_waveform: OscWaveform::Sine, osc3_level: 0.0,
            osc3_coarse: 0.0, osc3_fine: 0.0, osc3_octave: 0, osc3_pan: 0.0, osc3_pw: 0.5,
            osc3_unison_count: 1, osc3_unison_detune_cents: 0.0, osc3_unison_spread: 0.0,
            fm_target: FmTarget::Off,
            noise_color: NoiseColor::White, noise_level: 0.0, noise_tone_hz: 0.0,
            amp_attack_s: 33.0, amp_decay_s: 47.0, amp_sustain: 0.2, amp_release_s: 0.15,
            mod_env_attack_s: 0.001, mod_env_decay_s: 0.5,
            mod_env_sustain: 0.0, mod_env_release_s: 0.1,
            mod_env_depth: 1.0, mod_env_target: ModTarget::FilterCutoff,
            lfo1_shape: LfoShape::Sine, lfo1_rate: 5.0, lfo1_depth: 0.0,
            lfo1_target: ModTarget::AllOscPitch, lfo1_retrigger: false,
            lfo2_shape: LfoShape::Triangle, lfo2_rate: 0.5, lfo2_depth: 0.0,
            lfo2_target: ModTarget::FilterCutoff, lfo2_retrigger: false,
            filter_active: true, filter_per_voice: false,
            filter_position: FilterPosition::PostNam,
            filter_type: FilterType::LP24, filter_style: FilterStyle::Classic,
            filter_cutoff: 2000.0, filter_resonance: 0.3,
            filter_drive: 0.0, filter_key_track: 0.0, filter_wet: 1.0,
            filter_env_amount: 0.0,
            filter_env_attack_s: 0.001, filter_env_decay_s: 0.3,
            filter_env_sustain: 0.0, filter_env_release_s: 0.1,
            filter_env_trigger: true,
            vel_mod_depth: 0.0, vel_mod_target: ModTarget::Off,
        }
    }
}
// ── NAM helpers (preserved from kick synth) ───────────────────────────────────
#[cfg(feature = "nam")]
fn parse_nam_loudness(content: &str) -> Option<f32> {
    let key   = "\"loudness\":";
    let start = content.find(key)? + key.len();
    let slice = content[start..].trim_start();
    let end   = slice.find(|c: char| c == ',' || c == '}' || c.is_whitespace())
                     .unwrap_or(slice.len());
    slice[..end].trim().parse::<f32>().ok()
}
#[cfg(feature = "nam")]
fn model_pre_input_db(model: NamModel) -> f32 {
    match model {
        NamModel::PhilipsEL3541D => 0.0,
        NamModel::CultureVulture => 0.0,
        NamModel::JH24           => 28.0,
        NamModel::ARTPRO         => 22.0,
    }
}
#[cfg(feature = "nam")]
fn model_reference_trim_db(model: NamModel) -> f32 {
    match model {
        NamModel::PhilipsEL3541D => -3.5,
        NamModel::CultureVulture => -2.0,
        NamModel::JH24           =>  14.5,
        NamModel::ARTPRO         =>  14.0,
    }
}
// ── Polytron — top-level plugin ───────────────────────────────────────────────
/// Polytron: a 3-oscillator, 16-voice polyphonic synthesizer.
///
/// Inherits the NAM block, Corrosion effect, and ZDF filter from the Kick Synth.
/// The entire voice engine above the NAM block is rewritten for polyphony.
///
/// TODO: replace KickParams with a dedicated PolytronParams struct once the
///       per-oscillator, LFO, mod-matrix, and polyphony parameters are defined.
pub struct PolytronSynth {
    // TODO: Arc<PolytronParams>
    params: Arc<PolytronParams>,
    sample_rate: f32,
    voice_pool: VoicePool,
    /// Shared additive wavetable — frame 0: sawtooth harmonics 1-32.
    /// TODO: multi-frame support for Serum-style wavetable morphing.
    wavetable: Box<[f32; WAVETABLE_SIZE]>,
    /// Global (post-mix) stereo filter engine.
    /// Active when filter_per_voice == false.
    global_filter:        FilterEngineV3,
    last_filter_type:     FilterType,
    last_filter_position: FilterPosition,
    /// Corrosion wow/flutter stereo effect (unchanged from kick synth).
    corrosion: RefCell<CorrosionState>,
    render_params:        PolyRenderParams,
    pitch_bend_semitones: f32,
    peak_meter_l:           Arc<AtomicF32>,
    peak_meter_r:           Arc<AtomicF32>,
    meter_decay_per_sample: f32,
    #[cfg(feature = "nam")]
    nam_synth:            nam::NamSynth,
    #[cfg(feature = "nam")]
    current_nam_model:    Option<NamModel>,
    #[cfg(feature = "nam")]
    nam_calibration_gain: f32,
    #[cfg(feature = "nam")]
    nam_pre_input_scale:  f32,
    /// Pre-allocated work buffers — no heap alloc in the audio thread.
    mono_buffer:       Vec<f32>,
    nam_output_buffer: Vec<f32>,
    nam_output_buffer_l: Vec<f32>,
    nam_output_buffer_r: Vec<f32>,
    /// Raw stereo voice output before the mono downmix — used to reconstruct
    /// the oscillator stereo image after the mono NAM / filter chain.
    stereo_l_buffer: Vec<f32>,
    stereo_r_buffer: Vec<f32>,
    /// Debug-only: Giant Steps chord progression — seconds elapsed in current chord.
    #[cfg(debug_assertions)]
    debug_phase: f32,
    /// Current index into the debug chord progression (wraps around on loop).
    #[cfg(debug_assertions)]
    debug_chord_index: usize,
}
/// Build the additive sawtooth wavetable used by all `Wavetable`-mode oscillators.
///
/// The table is constructed from 32 harmonics with randomised phase offsets,
/// which gives a "warm" additive texture rather than a phase-coherent harsh saw.
/// Exposed as `pub` so benchmarks and tests can construct a realistic wavetable
/// without instantiating the full plugin.
pub fn build_wavetable() -> Box<[f32; WAVETABLE_SIZE]> {
    let mut wavetable = Box::new([0.0f32; WAVETABLE_SIZE]);
    let mut seed = 42u32;
    let mut lcg  = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); seed };
    for h in 1usize..=32 {
        let amp          = 1.0 / h as f32;
        let phase_offset = (lcg() as f32 / u32::MAX as f32) * TAU;
        for j in 0..WAVETABLE_SIZE {
            let phase = (j as f32 / WAVETABLE_SIZE as f32) * h as f32 * TAU + phase_offset;
            wavetable[j] += phase.sin() * amp;
        }
    }
    let max_val = wavetable.iter().cloned().fold(0.0f32, f32::max);
    if max_val > 0.0 { wavetable.iter_mut().for_each(|s| *s /= max_val); }
    wavetable
}

impl Default for PolytronSynth {
    fn default() -> Self {
        let wavetable = build_wavetable();
        let corrosion_buf = 2048usize;
        Self {
            params: Arc::new(PolytronParams::default()),
            sample_rate: 44100.0,
            voice_pool: VoicePool::default(),
            wavetable,
            global_filter:        FilterEngineV3::default(),
            last_filter_type:     FilterType::LP24,
            last_filter_position: FilterPosition::PostNam,
            corrosion: RefCell::new(CorrosionState {
                buf_l: vec![0.0; corrosion_buf], buf_r: vec![0.0; corrosion_buf],
                write: 0, sine_phase: 0.0,
                bp_l: [0.0; 2], bp_r: [0.0; 2],
                rng: 0xDEAD_BEEF,
            }),
            render_params:         PolyRenderParams::default(),
            pitch_bend_semitones:  0.0,
            peak_meter_l:          Arc::new(AtomicF32::new(0.0)),
            peak_meter_r:          Arc::new(AtomicF32::new(0.0)),
            meter_decay_per_sample: 1.0,
            #[cfg(feature = "nam")]
            nam_synth:             nam::NamSynth::new(44100.0, 2048),
            #[cfg(feature = "nam")]
            current_nam_model:     None,
            #[cfg(feature = "nam")]
            nam_calibration_gain:  1.0,
            #[cfg(feature = "nam")]
            nam_pre_input_scale:   1.0,
            mono_buffer:       Vec::with_capacity(2048),
            stereo_l_buffer: Vec::with_capacity(2048),
            stereo_r_buffer: Vec::with_capacity(2048),
            nam_output_buffer: Vec::with_capacity(2048),
            nam_output_buffer_l: Vec::with_capacity(2048),
            nam_output_buffer_r: Vec::with_capacity(2048),
            #[cfg(debug_assertions)]
            debug_phase: 999.0,        // large → fires first chord transition on sample 0
            #[cfg(debug_assertions)]
            debug_chord_index: 25,     // (25 + 1) % 26 == 0 → starts at Bmaj7
        }
    }
}
// ── Plugin impl ───────────────────────────────────────────────────────────────
impl Plugin for PolytronSynth {
    const NAME:    &'static str = "Polytron";
    const VENDOR:  &'static str = "Convolution DEV";
    const URL:     &'static str = "https://github.com/minburg/polytron-synth";
    const EMAIL:   &'static str = "email@example.com";
    const VERSION: &'static str = "0.1.0";
    // Pure synthesizer — no audio input.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels:  None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];
    const MIDI_INPUT:  MidiConfig = MidiConfig::Basic;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::None;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;
    type SysExMessage  = ();
    type BackgroundTask = ();
    fn params(&self) -> Arc<dyn Params> { self.params.clone() }
    fn initialize(
        &mut self,
        _layout:       &AudioIOLayout,
        buffer_config: &BufferConfig,
        _ctx:          &mut impl InitContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;
        let corrosion_buf =
            ((buffer_config.sample_rate * 0.004) as usize + 4).next_power_of_two();
        {
            let mut cs  = self.corrosion.borrow_mut();
            cs.buf_l    = vec![0.0; corrosion_buf];
            cs.buf_r    = vec![0.0; corrosion_buf];
            cs.write    = 0;
        }
        let release_db_per_second = 160.0;
        self.meter_decay_per_sample = 10.0_f32.powf(
            -release_db_per_second / (20.0 * buffer_config.sample_rate),
        );
        let buf_n = buffer_config.max_buffer_size as usize;
        self.mono_buffer.resize(buf_n, 0.0);
        self.stereo_l_buffer.resize(buf_n, 0.0);
        self.stereo_r_buffer.resize(buf_n, 0.0);
        self.nam_output_buffer.resize(buf_n, 0.0);
        self.nam_output_buffer_l.resize(buf_n, 0.0);
        self.nam_output_buffer_r.resize(buf_n, 0.0);
        #[cfg(feature = "nam")]
        self.nam_synth.update_settings(
            buffer_config.sample_rate,
            buffer_config.max_buffer_size as i32,
        );
        true
    }
    fn reset(&mut self) {
        self.voice_pool.all_notes_off();
        self.voice_pool.sample_clock = 0;
        self.pitch_bend_semitones    = 0.0;
        self.global_filter.clear();
        let mut cs = self.corrosion.borrow_mut();
        cs.buf_l.iter_mut().for_each(|s| *s = 0.0);
        cs.buf_r.iter_mut().for_each(|s| *s = 0.0);
        cs.write = 0; cs.sine_phase = 0.0;
        cs.bp_l  = [0.0; 2]; cs.bp_r = [0.0; 2];
    }
    fn process(
        &mut self,
        buffer:  &mut Buffer,
        _aux:    &mut AuxiliaryBuffers,
        ctx:     &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        profiling::scope!("PolytronSynth::process");
        let num_samples = buffer.samples();
        let mut next_event = ctx.next_event();
        let mut max_amp_l  = 0.0_f32;
        let mut max_amp_r  = 0.0_f32;
        // 0. Update NAM model on selection change.
        #[cfg(feature = "nam")]
        {
            let selected = self.params.nam_model.value();
            if self.current_nam_model != Some(selected) {
                let content = match selected {
                    NamModel::PhilipsEL3541D => params::NAM_MODEL_PHILIPS,
                    NamModel::CultureVulture => params::NAM_MODEL_CULTURE_VULTURE,
                    NamModel::JH24           => params::NAM_MODEL_JH24,
                    NamModel::ARTPRO         => params::NAM_MODEL_ART_PRO,
                };
                match self.nam_synth.load_model_content(content) {
                    Ok(_) => {
                        self.params.nam_is_loaded.store(true, Ordering::SeqCst);
                        let loudness       = parse_nam_loudness(content).unwrap_or(NAM_TARGET_LUFS);
                        let offset_db      = NAM_TARGET_LUFS - loudness;
                        let trim_db        = model_reference_trim_db(selected);
                        let pre_input_db   = model_pre_input_db(selected);
                        let calibration_db = offset_db + trim_db - pre_input_db;
                        self.nam_pre_input_scale  = util::db_to_gain_fast(pre_input_db);
                        self.nam_calibration_gain = util::db_to_gain_fast(calibration_db);
                        nih_log!("NAM: {:?} loaded — cal {:+.1} dB", selected, calibration_db);
                    }
                    Err(e) => {
                        self.params.nam_is_loaded.store(false, Ordering::SeqCst);
                        nih_log!("NAM load error: {}", e);
                    }
                }
                self.current_nam_model = Some(selected);
            }
        }
        // 1. Snapshot render params once per block.
        self.snapshot_render_params(num_samples);
        self.render_params.pitch_bend_semitones = self.pitch_bend_semitones;
        // Clear stale filter state on topology change.
        let ft = self.render_params.filter_type;
        let fp = self.render_params.filter_position;
        if ft != self.last_filter_type || fp != self.last_filter_position {
            self.global_filter.clear();
            self.last_filter_type     = ft;
            self.last_filter_position = fp;
        }
        // 2. Render voices sample-by-sample, accumulate mono_buffer.
        {
        profiling::scope!("process::voice_sample_loop");
        for sample_idx in 0..num_samples {
            // Sample-accurate MIDI dispatch.
            while let Some(event) = next_event {
                if event.timing() > sample_idx as u32 { break; }
                self.handle_midi_event(event);
                next_event = ctx.next_event();
            }
            // Debug: cycle through the Giant Steps chord progression at 95 BPM.
            // Length 1 = one eighth note; chords loop indefinitely.
            #[cfg(debug_assertions)]
            {
                const BPM: f32 = 45.0;
                // Duration of one eighth note in seconds.
                let eighth_period = 30.0 / BPM;

                // Giant Steps progression — (midi_notes, length_in_eighths).
                // Voicings: root-3rd-5th-7th, centred around the 3rd/4th octave.
                const PROGRESSION: &[([u8; 4], u32)] = &[
                    ([59, 63, 66, 70], 1),  // Bmaj7
                    ([50, 54, 57, 60], 1),  // D7
                    ([55, 59, 62, 66], 1),  // Gmaj7
                    ([58, 62, 65, 68], 1),  // Bb7
                    ([63, 67, 70, 74], 2),  // Ebmaj7
                    ([57, 60, 64, 67], 1),  // Am7
                    ([50, 54, 57, 60], 1),  // D7
                    ([55, 59, 62, 66], 1),  // Gmaj7
                    ([58, 62, 65, 68], 1),  // Bb7
                    ([63, 67, 70, 74], 1),  // Ebmaj7
                    ([54, 58, 61, 64], 1),  // F#7
                    ([59, 63, 66, 70], 2),  // Bmaj7
                    ([53, 56, 60, 63], 1),  // Fm7
                    ([58, 62, 65, 68], 1),  // Bb7
                    ([63, 67, 70, 74], 2),  // Ebmaj7
                    ([57, 60, 64, 67], 1),  // Am7
                    ([50, 54, 57, 60], 1),  // D7
                    ([55, 59, 62, 66], 2),  // Gmaj7
                    ([61, 64, 68, 71], 1),  // C#m7
                    ([54, 58, 61, 64], 1),  // F#7
                    ([59, 63, 66, 70], 2),  // Bmaj7
                    ([53, 56, 60, 63], 1),  // Fm7
                    ([58, 62, 65, 68], 1),  // Bb7
                    ([63, 67, 70, 74], 2),  // Ebmaj7
                    ([61, 64, 68, 71], 1),  // C#m7
                    ([54, 58, 61, 64], 1),  // F#7
                ];

                let (chord_notes, chord_len) = PROGRESSION[self.debug_chord_index];
                let chord_duration = eighth_period * chord_len as f32;

                self.debug_phase += 1.0 / self.sample_rate;

                if self.debug_phase >= chord_duration / 3.0 {
                    // Release the outgoing chord.
                    for &note in chord_notes.iter() {
                        self.voice_pool.note_off(note);
                    }
                }

                if self.debug_phase >= chord_duration {
                    // Advance to the next chord, wrapping around.
                    self.debug_chord_index = (self.debug_chord_index + 1) % PROGRESSION.len();
                    // Carry the fractional overshoot so tempo stays accurate.
                    self.debug_phase -= chord_duration;
                    // Trigger the incoming chord.
                    let (new_notes, _) = PROGRESSION[self.debug_chord_index];
                    for &note in new_notes.iter() {
                        self.voice_pool.note_on(note, 0.8, self.sample_rate, 0.0);
                    }
                }
            }
            let (vl, vr) = self.voice_pool.render_sample(
                &self.render_params, self.sample_rate, &self.wavetable,
            );
            // Down-mix to mono for the NAM block (NAM runs mono).
            let pre_gain = if self.render_params.nam_active {
                #[cfg(feature = "nam")]
                let input_scale = self.nam_pre_input_scale;
                #[cfg(not(feature = "nam"))]
                let input_scale = 1.0_f32;
                util::db_to_gain_fast(self.render_params.nam_input_gain_db) * input_scale
            } else {
                1.0
            };
            // self.mono_buffer[sample_idx] = (vl + vr) * 0.5 * pre_gain;
            self.stereo_l_buffer[sample_idx] = vl * 0.5 * pre_gain;
            self.stereo_r_buffer[sample_idx] = vr * 0.5 * pre_gain;
        }
        } // end process::voice_sample_loop scope
        // 3. Pre-NAM global filter (stereo).
        // NOTE: previously called process_mono twice (once for L, once for R),
        // which ran both channels through the same ladder_l/svf_l state and
        // advanced the envelope twice per sample — collapsing stereo to mono.
        // Now uses process_stereo so L→ladder_l, R→ladder_r, one envelope tick.
        if self.render_params.filter_active
            && !self.render_params.filter_per_voice
            && self.render_params.filter_position == FilterPosition::PreNam
        {
            profiling::scope!("process::pre_nam_filter");
            let rp   = self.render_params.clone();
            let note = self.lowest_active_note();
            for i in 0..num_samples {
                let dry_l = self.stereo_l_buffer[i];
                let dry_r = self.stereo_r_buffer[i];
                let (wet_l, wet_r) = self.global_filter.process_stereo(
                    dry_l, dry_r, self.sample_rate,
                    rp.filter_type, rp.filter_style,
                    rp.filter_cutoff, rp.filter_resonance,
                    rp.filter_env_amount,
                    rp.filter_env_attack_s  * 1000.0,
                    rp.filter_env_decay_s   * 1000.0,
                    rp.filter_env_sustain,
                    rp.filter_env_release_s * 1000.0,
                    rp.filter_drive, note, rp.filter_key_track,
                );
                self.stereo_l_buffer[i] = wet_l * rp.filter_wet + dry_l * (1.0 - rp.filter_wet);
                self.stereo_r_buffer[i] = wet_r * rp.filter_wet + dry_r * (1.0 - rp.filter_wet);
            }
        }
        // 4. NAM block.
        #[cfg(feature = "nam")]
        if self.render_params.nam_active {
            profiling::scope!("process::nam_block");
            self.nam_synth.process_block(
                &self.mono_buffer[..num_samples],
                &mut self.nam_output_buffer[..num_samples],
            );
        } else {
            self.nam_output_buffer[..num_samples]
                .copy_from_slice(&self.mono_buffer[..num_samples]);
        }
        // #[cfg(not(feature = "nam"))]
        // self.nam_output_buffer[..num_samples]
        //     .copy_from_slice(&self.mono_buffer[..num_samples]);

        #[cfg(not(feature = "nam"))]
        self.nam_output_buffer_l[..num_samples]
            .copy_from_slice(&self.stereo_l_buffer[..num_samples]);

        #[cfg(not(feature = "nam"))]
        self.nam_output_buffer_r[..num_samples]
            .copy_from_slice(&self.stereo_r_buffer[..num_samples]);

        // 5. Post-NAM global filter (stereo).
        // Same fix as step 3: use process_stereo so both channels are filtered
        // independently and the envelope advances only once per sample.
        if self.render_params.filter_active
            && !self.render_params.filter_per_voice
            && self.render_params.filter_position == FilterPosition::PostNam
        {
            profiling::scope!("process::post_nam_filter");
            let rp   = self.render_params.clone();
            let note = self.lowest_active_note();
            for i in 0..num_samples {
                let dry_l = self.nam_output_buffer_l[i];
                let dry_r = self.nam_output_buffer_r[i];
                let (wet_l, wet_r) = self.global_filter.process_stereo(
                    dry_l, dry_r, self.sample_rate,
                    rp.filter_type, rp.filter_style,
                    rp.filter_cutoff, rp.filter_resonance,
                    rp.filter_env_amount,
                    rp.filter_env_attack_s  * 1000.0,
                    rp.filter_env_decay_s   * 1000.0,
                    rp.filter_env_sustain,
                    rp.filter_env_release_s * 1000.0,
                    rp.filter_drive, note, rp.filter_key_track,
                );
                self.nam_output_buffer_l[i] = wet_l * rp.filter_wet + dry_l * (1.0 - rp.filter_wet);
                self.nam_output_buffer_r[i] = wet_r * rp.filter_wet + dry_r * (1.0 - rp.filter_wet);
            }
        }
        // 6. Stereoize + Corrosion + Post-All filter -> output buffer.
        {
        profiling::scope!("process::stereo_output");
        for (sample_idx, channel_samples) in buffer.iter_samples().enumerate() {
            let calibration = if self.render_params.nam_active {
                #[cfg(feature = "nam")]      { self.nam_calibration_gain }
                #[cfg(not(feature = "nam"))] { 1.0 }
            } else {
                1.0
            };
            // let driven = self.nam_output_buffer[sample_idx]
            //     * calibration
            //     * self.render_params.output_gain;

            let driven_l = self.nam_output_buffer_l[sample_idx]
                * calibration
                * self.render_params.output_gain;

            let driven_r = self.nam_output_buffer_r[sample_idx]
                * calibration
                * self.render_params.output_gain;

            // Corrosion: mono -> stereo (wow/flutter delay).
            let (mut out_l, mut out_r) = corrosion::apply(
                self.sample_rate,
                driven_l,
                driven_r,
                self.params.corrosion_amount.value(),
                &self.corrosion,
                &self.params,
            );
            // Post-All global stereo filter.
            if self.render_params.filter_active
                && !self.render_params.filter_per_voice
                && self.render_params.filter_position == FilterPosition::PostAll
            {
                let rp   = &self.render_params;
                let note = self.lowest_active_note();
                let (fl, fr) = self.global_filter.process_stereo(
                    out_l, out_r, self.sample_rate,
                    rp.filter_type, rp.filter_style,
                    rp.filter_cutoff, rp.filter_resonance,
                    rp.filter_env_amount,
                    rp.filter_env_attack_s  * 1000.0,
                    rp.filter_env_decay_s   * 1000.0,
                    rp.filter_env_sustain,
                    rp.filter_env_release_s * 1000.0,
                    rp.filter_drive, note, rp.filter_key_track,
                );
                out_l = fl * rp.filter_wet + out_l * (1.0 - rp.filter_wet);
                out_r = fr * rp.filter_wet + out_r * (1.0 - rp.filter_wet);
            }
            max_amp_l = max_amp_l.max(out_l.abs());
            max_amp_r = max_amp_r.max(out_r.abs());
            for (ch, s) in channel_samples.into_iter().enumerate() {
                *s = if ch == 0 { out_l } else { out_r };
            }
        }
        update_peak_meters(
            self.params.editor_state.is_open(),
            num_samples as f32,
            self.meter_decay_per_sample,
            &self.peak_meter_l, &self.peak_meter_r,
            max_amp_l, max_amp_r,
        );
        } // end process::stereo_output scope
        // Mark the end of this audio buffer as a Tracy frame boundary.
        // Lets you see per-buffer timing clearly in the Tracy timeline.
        profiling::finish_frame!();
        ProcessStatus::KeepAlive
    }
    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        // Editor rewrite for polyphonic UI is a future pass.
        editor::create(
            self.params.clone(),
            self.peak_meter_l.clone(),
            self.peak_meter_r.clone(),
            self.params.editor_state.clone(),
        )
    }
}
// ── Polytron helpers ──────────────────────────────────────────────────────────
impl PolytronSynth {
    /// Snapshot the current nih-plug parameter values into self.render_params.
    ///
    /// Uses KickParams for any fields that already exist there; everything else
    /// is defaulted until PolytronParams is implemented.
    /// `num_samples` is the current buffer size. Passing it here lets every
    /// smoother advance by the correct number of sample-steps so that e.g. a
    /// `SmoothingStyle::Linear(10.0)` smoother truly resolves in ~10 ms
    /// regardless of host buffer size, rather than one step per block.
    fn snapshot_render_params(&mut self, num_samples: usize) {
        let steps = num_samples as u32;
        let p  = &self.params;
        let rp = &mut self.render_params;
        // Global
        rp.portamento_s      = p.portamento.smoothed.next_step(steps) / 1000.0;
        rp.vel_to_level      = p.vel_to_level.smoothed.next_step(steps);
        rp.output_gain       = util::db_to_gain_fast(p.output_gain.smoothed.next_step(steps));
        rp.nam_active        = p.nam_active.value();
        rp.nam_input_gain_db = p.nam_input_gain.smoothed.next_step(steps);
        // Oscillator 1
        rp.osc1_waveform            = waveform_from_param(p.osc1_waveform.value());
        rp.osc1_level               = p.osc1_level.smoothed.next_step(steps);
        rp.osc1_coarse              = p.osc1_coarse.smoothed.next_step(steps);
        rp.osc1_fine                = p.osc1_fine.smoothed.next_step(steps);
        rp.osc1_octave              = p.osc1_octave.value();
        rp.osc1_pan                 = p.osc1_pan.smoothed.next_step(steps);
        rp.osc1_pw                  = p.osc1_pw.smoothed.next_step(steps);
        rp.osc1_unison_count        = p.osc1_unison.value() as usize;
        rp.osc1_unison_detune_cents = p.osc1_detune.smoothed.next_step(steps);
        rp.osc1_unison_spread       = p.osc1_spread.smoothed.next_step(steps);
        rp.osc1_fm_depth            = p.osc1_fm_depth.smoothed.next_step(steps);
        // Oscillator 2
        rp.osc2_waveform            = waveform_from_param(p.osc2_waveform.value());
        rp.osc2_level               = p.osc2_level.smoothed.next_step(steps);
        rp.osc2_coarse              = p.osc2_coarse.smoothed.next_step(steps);
        rp.osc2_fine                = p.osc2_fine.smoothed.next_step(steps);
        rp.osc2_octave              = p.osc2_octave.value();
        rp.osc2_pan                 = p.osc2_pan.smoothed.next_step(steps);
        rp.osc2_pw                  = p.osc2_pw.smoothed.next_step(steps);
        rp.osc2_unison_count        = p.osc2_unison.value() as usize;
        rp.osc2_unison_detune_cents = p.osc2_detune.smoothed.next_step(steps);
        rp.osc2_unison_spread       = p.osc2_spread.smoothed.next_step(steps);
        rp.osc2_fm_depth            = p.osc2_fm_depth.smoothed.next_step(steps);
        // Oscillator 3 (FM source)
        rp.osc3_waveform            = waveform_from_param(p.osc3_waveform.value());
        rp.osc3_level               = p.osc3_level.smoothed.next_step(steps);
        rp.osc3_coarse              = p.osc3_coarse.smoothed.next_step(steps);
        rp.osc3_fine                = p.osc3_fine.smoothed.next_step(steps);
        rp.osc3_octave              = p.osc3_octave.value();
        rp.osc3_pan                 = p.osc3_pan.smoothed.next_step(steps);
        rp.osc3_pw                  = p.osc3_pw.smoothed.next_step(steps);
        rp.osc3_unison_count        = p.osc3_unison.value() as usize;
        rp.osc3_unison_detune_cents = p.osc3_detune.smoothed.next_step(steps);
        rp.osc3_unison_spread       = p.osc3_spread.smoothed.next_step(steps);
        rp.fm_target                = fm_target_from_param(p.fm_target.value());
        // Noise
        rp.noise_color   = noise_color_from_param(p.noise_color.value());
        rp.noise_level   = p.noise_level.smoothed.next_step(steps);
        rp.noise_tone_hz = p.noise_tone.smoothed.next_step(steps);
        // Amplitude ADSR (ms -> s)
        rp.amp_attack_s  = p.amp_attack.smoothed.next_step(steps)  / 1000.0;
        rp.amp_decay_s   = p.amp_decay.smoothed.next_step(steps)   / 1000.0;
        rp.amp_sustain   = p.amp_sustain.smoothed.next_step(steps);
        rp.amp_release_s = p.amp_release.smoothed.next_step(steps) / 1000.0;
        // Mod envelope
        rp.mod_env_attack_s  = p.mod_env_attack.smoothed.next_step(steps)  / 1000.0;
        rp.mod_env_decay_s   = p.mod_env_decay.smoothed.next_step(steps)   / 1000.0;
        rp.mod_env_sustain   = p.mod_env_sustain.smoothed.next_step(steps);
        rp.mod_env_release_s = p.mod_env_release.smoothed.next_step(steps) / 1000.0;
        rp.mod_env_depth     = p.mod_env_depth.smoothed.next_step(steps);
        rp.mod_env_target    = mod_target_from_param(p.mod_env_target.value());
        // LFO 1
        rp.lfo1_shape     = lfo_shape_from_param(p.lfo1_shape.value());
        rp.lfo1_rate      = p.lfo1_rate.smoothed.next_step(steps);
        rp.lfo1_depth     = p.lfo1_depth.smoothed.next_step(steps);
        rp.lfo1_target    = mod_target_from_param(p.lfo1_target.value());
        rp.lfo1_retrigger = p.lfo1_retrigger.value();
        // LFO 2
        rp.lfo2_shape     = lfo_shape_from_param(p.lfo2_shape.value());
        rp.lfo2_rate      = p.lfo2_rate.smoothed.next_step(steps);
        rp.lfo2_depth     = p.lfo2_depth.smoothed.next_step(steps);
        rp.lfo2_target    = mod_target_from_param(p.lfo2_target.value());
        rp.lfo2_retrigger = p.lfo2_retrigger.value();
        // Velocity mod
        rp.vel_mod_depth  = p.vel_mod_depth.smoothed.next_step(steps);
        rp.vel_mod_target = mod_target_from_param(p.vel_mod_target.value());
        // Filter
        rp.filter_active    = p.filter_active.value();
        rp.filter_per_voice = p.filter_per_voice.value();
        rp.filter_position  = p.filter_position.value();
        rp.filter_type      = p.filter_type.value();
        rp.filter_style     = p.filter_style.value();
        rp.filter_cutoff    = p.filter_cutoff.smoothed.next_step(steps);
        rp.filter_resonance = p.filter_resonance.smoothed.next_step(steps);
        rp.filter_drive     = p.filter_drive.smoothed.next_step(steps);
        rp.filter_key_track = p.filter_key_track.smoothed.next_step(steps);
        rp.filter_wet       = p.filter_wet_dry.smoothed.next_step(steps);
        rp.filter_env_amount    = p.filter_env_amount.smoothed.next_step(steps);
        rp.filter_env_attack_s  = p.filter_env_attack.smoothed.next_step(steps)  / 1000.0;
        rp.filter_env_decay_s   = p.filter_env_decay.smoothed.next_step(steps)   / 1000.0;
        rp.filter_env_sustain   = p.filter_env_sustain.smoothed.next_step(steps);
        rp.filter_env_release_s = p.filter_env_release.smoothed.next_step(steps) / 1000.0;
        rp.filter_env_trigger   = p.filter_env_trigger.value();
    }
    /// Dispatch a single MIDI event to the voice pool or internal state.
    fn handle_midi_event(&mut self, event: NoteEvent<()>) {
        match event {
            NoteEvent::NoteOn { note, velocity, .. } => {
                if velocity > 0.0 {
                    self.voice_pool.note_on(
                        note, velocity, self.sample_rate, self.render_params.portamento_s,
                    );
                    // Trigger the global filter envelope on every NoteOn.
                    // The per-voice filter is triggered inside init_voice(); this
                    // covers the global (non-per-voice) case which was previously
                    // never triggered, leaving the envelope stuck in Idle at 0.0.
                    if self.render_params.filter_active && !self.render_params.filter_per_voice {
                        self.global_filter.envelope.mode = if self.render_params.filter_env_trigger {
                            FilterEnvMode::Trigger
                        } else {
                            FilterEnvMode::Gate
                        };
                        self.global_filter.trigger(velocity);
                    }
                } else {
                    // NoteOn with velocity 0 is treated as a note-off in MIDI.
                    self.voice_pool.note_off(note);
                    self.maybe_release_global_filter();
                }
            }
            NoteEvent::NoteOff { note, .. } => {
                self.voice_pool.note_off(note);
                self.maybe_release_global_filter();
            }
            NoteEvent::MidiPitchBend { value, .. } => {
                // value is [0, 1] from nih-plug, 0.5 = centre.
                // Map to +-2 semitones (standard pitch-bend range).
                // TODO: expose pitch-bend range as a PolytronParams field.
                self.pitch_bend_semitones = (value - 0.5) * 4.0;
            }
            NoteEvent::MidiCC { cc: 1, value, .. } => {
                // Mod wheel (CC1).
                // TODO: wire into mod matrix as a named source (ModSource::ModWheel).
                let _ = value;
            }
            NoteEvent::MidiCC { cc: 120 | 123, .. } => {
                // CC 120 = All Sound Off, CC 123 = All Notes Off.
                self.voice_pool.all_notes_off();
                self.global_filter.release();
            }
            _ => {}
        }
    }

    /// Release the global filter envelope when appropriate on note-off.
    ///
    /// - **Trigger mode**: the envelope self-completes A→D→S→R regardless of
    ///   note length, so no explicit release is needed.
    /// - **Gate mode**: hold at sustain while any voice is still held;
    ///   release only when the last held note ends.
    fn maybe_release_global_filter(&mut self) {
        if self.render_params.filter_active
            && !self.render_params.filter_per_voice
            && self.global_filter.envelope.mode == FilterEnvMode::Gate
        {
            // Check if any voice is still in a held (non-releasing) state.
            let any_held = self.voice_pool.voices.iter().any(|v| v.active && !v.releasing);
            if !any_held {
                self.global_filter.release();
            }
        }
    }
    /// Return the MIDI note of the lowest currently-active voice.
    /// Used for filter key-tracking when the global filter is active.
    /// Falls back to middle C (60) when no voices are sounding.
    fn lowest_active_note(&self) -> u8 {
        self.voice_pool.voices.iter()
            .filter(|v| v.active)
            .map(|v| v.note)
            .min()
            .unwrap_or(60)
    }
}
// ── Peak meter ────────────────────────────────────────────────────────────────
#[inline]
fn update_peak_meters(
    editor_open:           bool,
    buffer_samples:        f32,
    meter_decay_per_sample: f32,
    peak_meter_l:          &Arc<AtomicF32>,
    peak_meter_r:          &Arc<AtomicF32>,
    max_amplitude_l:       f32,
    max_amplitude_r:       f32,
) {
    if !editor_open { return; }
    let block_decay = meter_decay_per_sample.powf(buffer_samples);
    for (meter, max_amp) in [
        (peak_meter_l, max_amplitude_l),
        (peak_meter_r, max_amplitude_r),
    ] {
        let current = meter.load(Ordering::Relaxed);
        let mut new = if max_amp > current { max_amp } else { current * block_decay };
        if new < 0.001 { new = 0.0; }
        meter.store(new, Ordering::Relaxed);
    }
}
// ── VST3 / CLAP exports ───────────────────────────────────────────────────────
impl Vst3Plugin for PolytronSynth {
    const VST3_CLASS_ID: [u8; 16] = *b"PolytronSynthV10";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}
nih_export_vst3!(PolytronSynth);
impl ClapPlugin for PolytronSynth {
    const CLAP_ID:          &'static str           = "com.convolution-dev.polytron";
    const CLAP_DESCRIPTION: Option<&'static str>   = Some("3-oscillator polyphonic synthesizer");
    const CLAP_MANUAL_URL:  Option<&'static str>   = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str>   = Some(Self::URL);
    const CLAP_FEATURES:    &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Stereo,
    ];
}
nih_export_clap!(PolytronSynth);

