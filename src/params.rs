/*
 * Copyright (C) 2026 Marinus Burger
 */
//! Plugin parameter definitions for **Polytron**.
//!
//! All nih-plug `Params` structs and selector enums live here.
//! The enum types (OscWaveformParam, LfoShapeParam, ...) mirror the internal
//! audio-thread types in `lib.rs` but derive the extra nih-plug / serde traits
//! required for parameter storage and UI display.
use nih_plug::prelude::*;
use nih_plug_vizia::ViziaState;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::Arc;
use crate::filter::{FilterPosition, FilterType};
use crate::FilterStyle;
use crate::presets::PresetOrigin;
// -- Embedded NAM model content ------------------------------------------------
pub const NAM_MODEL_PHILIPS: &str =
    include_str!("resource/nam/Philips_EL3541D.nam");
pub const NAM_MODEL_CULTURE_VULTURE: &str =
    include_str!("resource/nam/Culture_Vulture_HIGH_OD_Bias 3_Drive_14_PK5.nam");
pub const NAM_MODEL_JH24: &str =
    include_str!("resource/nam/TAPE_OUT_JH24_30-450_L.nam");
pub const NAM_MODEL_ART_PRO: &str =
    include_str!("resource/nam/ART_PRO_VLA.nam");
// -- Helpers -------------------------------------------------------------------
/// Maps a normalised 0-1 value to a logarithmic frequency range [min, max].
pub fn log_scale(value: f32, min: f32, max: f32) -> f32 {
    min * (max / min).powf(value)
}
// -- NAM model selector --------------------------------------------------------
#[derive(PartialEq, Eq, Clone, Copy, Enum, Serialize, Deserialize, Debug)]
pub enum NamModel {
    #[name = "Philips EL3541D"]
    PhilipsEL3541D,
    #[name = "CultureVulture"]
    CultureVulture,
    #[name = "JH24"]
    JH24,
    #[name = "ARTPRO"]
    ARTPRO,
}
// -- Polytron param enums ------------------------------------------------------
/// Oscillator waveform selector -- mirrors `OscWaveform` in `lib.rs`.
#[derive(PartialEq, Eq, Clone, Copy, Enum, Serialize, Deserialize, Debug)]
pub enum OscWaveformParam {
    #[name = "Sine"]     Sine,
    #[name = "Tri"]      Triangle,
    #[name = "Saw"]      Saw,
    #[name = "Pulse"]    Pulse,
    #[name = "WT"]       Wavetable,
}
/// Noise spectral colour selector -- mirrors `NoiseColor` in `lib.rs`.
#[derive(PartialEq, Eq, Clone, Copy, Enum, Serialize, Deserialize, Debug)]
pub enum NoiseColorParam {
    #[name = "White"]  White,
    #[name = "Pink"]   Pink,
    #[name = "Brown"]  Brown,
}
/// LFO waveform shape selector -- mirrors `LfoShape` in `lib.rs`.
#[derive(PartialEq, Eq, Clone, Copy, Enum, Serialize, Deserialize, Debug)]
pub enum LfoShapeParam {
    #[name = "Sine"]    Sine,
    #[name = "Tri"]     Triangle,
    #[name = "Saw Up"]  SawUp,
    #[name = "Saw Dn"]  SawDown,
    #[name = "Square"]  Square,
    #[name = "S+H"]     SampleAndHold,
    #[name = "S+G"]     SampleAndGlide,
}
/// FM routing -- which oscillator(s) Osc3 phase-modulates. Mirrors `FmTarget`.
#[derive(PartialEq, Eq, Clone, Copy, Enum, Serialize, Deserialize, Debug)]
pub enum FmTargetParam {
    #[name = "Off"]     Off,
    #[name = "-> Osc1"] Osc1,
    #[name = "-> Osc2"] Osc2,
    #[name = "-> 1+2"]  Osc1And2,
}
/// Modulation destination shared by all mod sources. Mirrors `ModTarget`.
#[derive(PartialEq, Eq, Clone, Copy, Enum, Serialize, Deserialize, Debug)]
pub enum ModTargetParam {
    #[name = "Off"]       Off,
    #[name = "O1 Pitch"]  Osc1Pitch,
    #[name = "O2 Pitch"]  Osc2Pitch,
    #[name = "O3 Pitch"]  Osc3Pitch,
    #[name = "All Pitch"] AllOscPitch,
    #[name = "O1 Level"]  Osc1Level,
    #[name = "O2 Level"]  Osc2Level,
    #[name = "O3 Level"]  Osc3Level,
    #[name = "Flt Cut"]   FilterCutoff,
    #[name = "Amp"]       Amplitude,
    #[name = "Pan"]       Pan,
}
// -- KickParams (Polytron) -----------------------------------------------------
// TODO: rename to PolytronParams once all downstream references are updated.
#[derive(Params)]
pub struct KickParams {
    #[persist = "editor-state"]
    pub editor_state: Arc<ViziaState>,
    // Trigger
    #[id = "trigger"]
    pub trigger: BoolParam,
    pub gui_trigger: AtomicU32,
    pub gui_release: AtomicU32,
    // Global
    #[id = "portamento"]
    pub portamento: FloatParam,
    #[id = "vel_to_level"]
    pub vel_to_level: FloatParam,
    // Oscillator 1
    #[id = "osc1_waveform"]  pub osc1_waveform: EnumParam<OscWaveformParam>,
    #[id = "osc1_level"]     pub osc1_level:    FloatParam,
    #[id = "osc1_coarse"]    pub osc1_coarse:   FloatParam,
    #[id = "osc1_fine"]      pub osc1_fine:     FloatParam,
    #[id = "osc1_octave"]    pub osc1_octave:   IntParam,
    #[id = "osc1_pan"]       pub osc1_pan:      FloatParam,
    #[id = "osc1_pw"]        pub osc1_pw:       FloatParam,
    #[id = "osc1_unison"]    pub osc1_unison:   IntParam,
    #[id = "osc1_detune"]    pub osc1_detune:   FloatParam,
    #[id = "osc1_spread"]    pub osc1_spread:   FloatParam,
    #[id = "osc1_fm_depth"]  pub osc1_fm_depth: FloatParam,
    // Oscillator 2
    #[id = "osc2_waveform"]  pub osc2_waveform: EnumParam<OscWaveformParam>,
    #[id = "osc2_level"]     pub osc2_level:    FloatParam,
    #[id = "osc2_coarse"]    pub osc2_coarse:   FloatParam,
    #[id = "osc2_fine"]      pub osc2_fine:     FloatParam,
    #[id = "osc2_octave"]    pub osc2_octave:   IntParam,
    #[id = "osc2_pan"]       pub osc2_pan:      FloatParam,
    #[id = "osc2_pw"]        pub osc2_pw:       FloatParam,
    #[id = "osc2_unison"]    pub osc2_unison:   IntParam,
    #[id = "osc2_detune"]    pub osc2_detune:   FloatParam,
    #[id = "osc2_spread"]    pub osc2_spread:   FloatParam,
    #[id = "osc2_fm_depth"]  pub osc2_fm_depth: FloatParam,
    // Oscillator 3 (FM source)
    #[id = "osc3_waveform"]  pub osc3_waveform: EnumParam<OscWaveformParam>,
    #[id = "osc3_level"]     pub osc3_level:    FloatParam,
    #[id = "osc3_coarse"]    pub osc3_coarse:   FloatParam,
    #[id = "osc3_fine"]      pub osc3_fine:     FloatParam,
    #[id = "osc3_octave"]    pub osc3_octave:   IntParam,
    #[id = "osc3_pan"]       pub osc3_pan:      FloatParam,
    #[id = "osc3_pw"]        pub osc3_pw:       FloatParam,
    #[id = "osc3_unison"]    pub osc3_unison:   IntParam,
    #[id = "osc3_detune"]    pub osc3_detune:   FloatParam,
    #[id = "osc3_spread"]    pub osc3_spread:   FloatParam,
    #[id = "fm_target"]      pub fm_target:     EnumParam<FmTargetParam>,
    // Noise
    #[id = "noise_color"]  pub noise_color: EnumParam<NoiseColorParam>,
    #[id = "noise_level"]  pub noise_level: FloatParam,
    #[id = "noise_tone"]   pub noise_tone:  FloatParam,
    // Amplitude ADSR
    #[id = "amp_attack"]   pub amp_attack:  FloatParam,
    #[id = "amp_decay"]    pub amp_decay:   FloatParam,
    #[id = "amp_sustain"]  pub amp_sustain: FloatParam,
    #[id = "amp_release"]  pub amp_release: FloatParam,
    // Mod Envelope
    #[id = "mod_env_attack"]   pub mod_env_attack:  FloatParam,
    #[id = "mod_env_decay"]    pub mod_env_decay:   FloatParam,
    #[id = "mod_env_sustain"]  pub mod_env_sustain: FloatParam,
    #[id = "mod_env_release"]  pub mod_env_release: FloatParam,
    #[id = "mod_env_depth"]    pub mod_env_depth:   FloatParam,
    #[id = "mod_env_target"]   pub mod_env_target:  EnumParam<ModTargetParam>,
    // LFO 1
    #[id = "lfo1_shape"]      pub lfo1_shape:     EnumParam<LfoShapeParam>,
    #[id = "lfo1_rate"]       pub lfo1_rate:      FloatParam,
    #[id = "lfo1_depth"]      pub lfo1_depth:     FloatParam,
    #[id = "lfo1_target"]     pub lfo1_target:    EnumParam<ModTargetParam>,
    #[id = "lfo1_retrigger"]  pub lfo1_retrigger: BoolParam,
    // LFO 2
    #[id = "lfo2_shape"]      pub lfo2_shape:     EnumParam<LfoShapeParam>,
    #[id = "lfo2_rate"]       pub lfo2_rate:      FloatParam,
    #[id = "lfo2_depth"]      pub lfo2_depth:     FloatParam,
    #[id = "lfo2_target"]     pub lfo2_target:    EnumParam<ModTargetParam>,
    #[id = "lfo2_retrigger"]  pub lfo2_retrigger: BoolParam,
    // Velocity Mod
    #[id = "vel_mod_depth"]   pub vel_mod_depth:  FloatParam,
    #[id = "vel_mod_target"]  pub vel_mod_target: EnumParam<ModTargetParam>,
    // Filter Engine
    #[id = "filter_active"]       pub filter_active:       BoolParam,
    #[id = "filter_type"]         pub filter_type:         EnumParam<FilterType>,
    #[id = "filter_style"]        pub filter_style:        EnumParam<FilterStyle>,
    #[id = "filter_position"]     pub filter_position:     EnumParam<FilterPosition>,
    #[id = "filter_cutoff"]       pub filter_cutoff:       FloatParam,
    #[id = "filter_resonance"]    pub filter_resonance:    FloatParam,
    #[id = "filter_env_amount"]   pub filter_env_amount:   FloatParam,
    #[id = "filter_env_attack"]   pub filter_env_attack:   FloatParam,
    #[id = "filter_env_decay"]    pub filter_env_decay:    FloatParam,
    #[id = "filter_env_sustain"]  pub filter_env_sustain:  FloatParam,
    #[id = "filter_env_release"]  pub filter_env_release:  FloatParam,
    #[id = "filter_env_trigger"]  pub filter_env_trigger:  BoolParam,
    #[id = "filter_drive"]        pub filter_drive:        FloatParam,
    #[id = "filter_key_track"]    pub filter_key_track:    FloatParam,
    #[id = "filter_wet_dry"]      pub filter_wet_dry:      FloatParam,
    #[id = "filter_per_voice"]    pub filter_per_voice:    BoolParam,
    // Corrosion
    #[id = "corrosion_frequency"]     pub corrosion_frequency:     FloatParam,
    #[id = "corrosion_width"]         pub corrosion_width:         FloatParam,
    #[id = "corrosion_noise_blend"]   pub corrosion_noise_blend:   FloatParam,
    #[id = "corrosion_stereo"]        pub corrosion_stereo:        FloatParam,
    #[id = "corrosion_amount"]        pub corrosion_amount:        FloatParam,
    // NAM
    #[id = "nam_active"]      pub nam_active:      BoolParam,
    #[id = "nam_input_gain"]  pub nam_input_gain:  FloatParam,
    #[id = "nam_model"]       pub nam_model:       EnumParam<NamModel>,
    pub nam_is_loaded:   AtomicBool,
    pub nam_status_text: Arc<RwLock<String>>,
    // Output
    #[id = "output_gain"]  pub output_gain: FloatParam,
}
impl KickParams {
    pub fn get_current_preset(&self) -> crate::presets::Preset {
        crate::presets::Preset {
            name: "Custom".to_string(),
            origin: PresetOrigin::User,
            portamento:        self.portamento.value(),
            vel_to_level:      self.vel_to_level.value(),
            osc1_waveform:     self.osc1_waveform.value(),
            osc1_level:        self.osc1_level.value(),
            osc1_coarse:       self.osc1_coarse.value(),
            osc1_fine:         self.osc1_fine.value(),
            osc1_octave:       self.osc1_octave.value(),
            osc1_pan:          self.osc1_pan.value(),
            osc1_pw:           self.osc1_pw.value(),
            osc1_unison:       self.osc1_unison.value(),
            osc1_detune:       self.osc1_detune.value(),
            osc1_spread:       self.osc1_spread.value(),
            osc1_fm_depth:     self.osc1_fm_depth.value(),
            osc2_waveform:     self.osc2_waveform.value(),
            osc2_level:        self.osc2_level.value(),
            osc2_coarse:       self.osc2_coarse.value(),
            osc2_fine:         self.osc2_fine.value(),
            osc2_octave:       self.osc2_octave.value(),
            osc2_pan:          self.osc2_pan.value(),
            osc2_pw:           self.osc2_pw.value(),
            osc2_unison:       self.osc2_unison.value(),
            osc2_detune:       self.osc2_detune.value(),
            osc2_spread:       self.osc2_spread.value(),
            osc2_fm_depth:     self.osc2_fm_depth.value(),
            osc3_waveform:     self.osc3_waveform.value(),
            osc3_level:        self.osc3_level.value(),
            osc3_coarse:       self.osc3_coarse.value(),
            osc3_fine:         self.osc3_fine.value(),
            osc3_octave:       self.osc3_octave.value(),
            osc3_pan:          self.osc3_pan.value(),
            osc3_pw:           self.osc3_pw.value(),
            osc3_unison:       self.osc3_unison.value(),
            osc3_detune:       self.osc3_detune.value(),
            osc3_spread:       self.osc3_spread.value(),
            fm_target:         self.fm_target.value(),
            noise_color:       self.noise_color.value(),
            noise_level:       self.noise_level.value(),
            noise_tone:        self.noise_tone.value(),
            amp_attack:        self.amp_attack.value(),
            amp_decay:         self.amp_decay.value(),
            amp_sustain:       self.amp_sustain.value(),
            amp_release:       self.amp_release.value(),
            mod_env_attack:    self.mod_env_attack.value(),
            mod_env_decay:     self.mod_env_decay.value(),
            mod_env_sustain:   self.mod_env_sustain.value(),
            mod_env_release:   self.mod_env_release.value(),
            mod_env_depth:     self.mod_env_depth.value(),
            mod_env_target:    self.mod_env_target.value(),
            lfo1_shape:        self.lfo1_shape.value(),
            lfo1_rate:         self.lfo1_rate.value(),
            lfo1_depth:        self.lfo1_depth.value(),
            lfo1_target:       self.lfo1_target.value(),
            lfo1_retrigger:    self.lfo1_retrigger.value(),
            lfo2_shape:        self.lfo2_shape.value(),
            lfo2_rate:         self.lfo2_rate.value(),
            lfo2_depth:        self.lfo2_depth.value(),
            lfo2_target:       self.lfo2_target.value(),
            lfo2_retrigger:    self.lfo2_retrigger.value(),
            vel_mod_depth:     self.vel_mod_depth.value(),
            vel_mod_target:    self.vel_mod_target.value(),
            filter_active:      self.filter_active.value(),
            filter_style_kept:  (),
            filter_type:        self.filter_type.value(),
            filter_style:       self.filter_style.value(),
            filter_position:   self.filter_position.value(),
            filter_cutoff:     self.filter_cutoff.value(),
            filter_resonance:  self.filter_resonance.value(),
            filter_env_amount: self.filter_env_amount.value(),
            filter_env_attack: self.filter_env_attack.value(),
            filter_env_decay:  self.filter_env_decay.value(),
            filter_env_sustain:self.filter_env_sustain.value(),
            filter_env_release:self.filter_env_release.value(),
            filter_env_trigger:self.filter_env_trigger.value(),
            filter_drive:      self.filter_drive.value(),
            filter_key_track:  self.filter_key_track.value(),
            filter_wet_dry:    self.filter_wet_dry.value(),
            filter_per_voice:  self.filter_per_voice.value(),
            corrosion_frequency:   self.corrosion_frequency.value(),
            corrosion_width:       self.corrosion_width.value(),
            corrosion_noise_blend: self.corrosion_noise_blend.value(),
            corrosion_stereo:      self.corrosion_stereo.value(),
            corrosion_amount:      self.corrosion_amount.value(),
            nam_active:      self.nam_active.value(),
            nam_input_gain:  self.nam_input_gain.value(),
            nam_model:       self.nam_model.value(),
            output_gain:     self.output_gain.value(),
            categories: Vec::new(),
        }
    }
}
impl Default for KickParams {
    fn default() -> Self {
        Self {
            editor_state: ViziaState::new_with_default_scale_factor(|| (1400, 900), 1.0),
            trigger:     BoolParam::new("Trigger", false),
            gui_trigger: AtomicU32::new(0),
            gui_release: AtomicU32::new(0),
            // Global
            portamento: FloatParam::new(
                "Portamento", 0.0,
                FloatRange::Skewed { min: 0.0, max: 5000.0, factor: FloatRange::skew_factor(-2.0) },
            ).with_unit(" ms").with_value_to_string(formatters::v2s_f32_rounded(1)),
            vel_to_level: FloatParam::new(
                "Vel -> Amp", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 },
            ).with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0)),
            // Oscillator 1
            osc1_waveform: EnumParam::new("Osc1 Wave", OscWaveformParam::Saw),
            osc1_level: FloatParam::new("Osc1 Level", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_smoother(SmoothingStyle::Linear(10.0)),
            osc1_coarse: FloatParam::new("Osc1 Semi", 0.0, FloatRange::Linear { min: -24.0, max: 24.0 })
                .with_unit(" st").with_value_to_string(formatters::v2s_f32_rounded(1)),
            osc1_fine: FloatParam::new("Osc1 Fine", 0.0, FloatRange::Linear { min: -100.0, max: 100.0 })
                .with_unit(" ct").with_value_to_string(formatters::v2s_f32_rounded(1)),
            osc1_octave: IntParam::new("Osc1 Oct", 0, IntRange::Linear { min: -2, max: 2 }),
            osc1_pan: FloatParam::new("Osc1 Pan", 0.0, FloatRange::Linear { min: -1.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_rounded(2))
                .with_smoother(SmoothingStyle::Linear(10.0)),
            osc1_pw: FloatParam::new("Osc1 PW", 0.5, FloatRange::Linear { min: 0.05, max: 0.95 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_smoother(SmoothingStyle::Linear(5.0)),
            osc1_unison: IntParam::new("Osc1 Unison", 1, IntRange::Linear { min: 1, max: 8 }),
            osc1_detune: FloatParam::new("Osc1 Detune", 10.0, FloatRange::Linear { min: 0.0, max: 100.0 })
                .with_unit(" ct").with_value_to_string(formatters::v2s_f32_rounded(1)),
            osc1_spread: FloatParam::new("Osc1 Spread", 0.7, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0)),
            osc1_fm_depth: FloatParam::new("Osc1 FM", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_smoother(SmoothingStyle::Linear(5.0)),
            // Oscillator 2
            osc2_waveform: EnumParam::new("Osc2 Wave", OscWaveformParam::Saw),
            osc2_level: FloatParam::new("Osc2 Level", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_smoother(SmoothingStyle::Linear(10.0)),
            osc2_coarse: FloatParam::new("Osc2 Semi", 0.0, FloatRange::Linear { min: -24.0, max: 24.0 })
                .with_unit(" st").with_value_to_string(formatters::v2s_f32_rounded(1)),
            osc2_fine: FloatParam::new("Osc2 Fine", 0.0, FloatRange::Linear { min: -100.0, max: 100.0 })
                .with_unit(" ct").with_value_to_string(formatters::v2s_f32_rounded(1)),
            osc2_octave: IntParam::new("Osc2 Oct", 0, IntRange::Linear { min: -2, max: 2 }),
            osc2_pan: FloatParam::new("Osc2 Pan", 0.0, FloatRange::Linear { min: -1.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_rounded(2))
                .with_smoother(SmoothingStyle::Linear(10.0)),
            osc2_pw: FloatParam::new("Osc2 PW", 0.5, FloatRange::Linear { min: 0.05, max: 0.95 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_smoother(SmoothingStyle::Linear(5.0)),
            osc2_unison: IntParam::new("Osc2 Unison", 1, IntRange::Linear { min: 1, max: 8 }),
            osc2_detune: FloatParam::new("Osc2 Detune", 10.0, FloatRange::Linear { min: 0.0, max: 100.0 })
                .with_unit(" ct").with_value_to_string(formatters::v2s_f32_rounded(1)),
            osc2_spread: FloatParam::new("Osc2 Spread", 0.7, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0)),
            osc2_fm_depth: FloatParam::new("Osc2 FM", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_smoother(SmoothingStyle::Linear(5.0)),
            // Oscillator 3 / FM source
            osc3_waveform: EnumParam::new("Osc3 Wave", OscWaveformParam::Sine),
            osc3_level: FloatParam::new("Osc3 Level", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_smoother(SmoothingStyle::Linear(10.0)),
            osc3_coarse: FloatParam::new("Osc3 Semi", 0.0, FloatRange::Linear { min: -24.0, max: 24.0 })
                .with_unit(" st").with_value_to_string(formatters::v2s_f32_rounded(1)),
            osc3_fine: FloatParam::new("Osc3 Fine", 0.0, FloatRange::Linear { min: -100.0, max: 100.0 })
                .with_unit(" ct").with_value_to_string(formatters::v2s_f32_rounded(1)),
            osc3_octave: IntParam::new("Osc3 Oct", 0, IntRange::Linear { min: -2, max: 2 }),
            osc3_pan: FloatParam::new("Osc3 Pan", 0.0, FloatRange::Linear { min: -1.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_rounded(2))
                .with_smoother(SmoothingStyle::Linear(10.0)),
            osc3_pw: FloatParam::new("Osc3 PW", 0.5, FloatRange::Linear { min: 0.05, max: 0.95 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_smoother(SmoothingStyle::Linear(5.0)),
            osc3_unison: IntParam::new("Osc3 Unison", 1, IntRange::Linear { min: 1, max: 8 }),
            osc3_detune: FloatParam::new("Osc3 Detune", 0.0, FloatRange::Linear { min: 0.0, max: 100.0 })
                .with_unit(" ct").with_value_to_string(formatters::v2s_f32_rounded(1)),
            osc3_spread: FloatParam::new("Osc3 Spread", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0)),
            fm_target: EnumParam::new("FM Target", FmTargetParam::Off),
            // Noise
            noise_color: EnumParam::new("Noise Color", NoiseColorParam::White),
            noise_level: FloatParam::new("Noise Level", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_smoother(SmoothingStyle::Linear(10.0)),
            noise_tone: FloatParam::new(
                "Noise Tone", 20_000.0,
                FloatRange::Skewed { min: 20.0, max: 20_000.0, factor: FloatRange::skew_factor(-2.0) },
            ).with_value_to_string(formatters::v2s_f32_hz_then_khz(1))
             .with_smoother(SmoothingStyle::Logarithmic(20.0)),
            // Amplitude ADSR
            amp_attack: FloatParam::new(
                "Amp A", 2.0,
                FloatRange::Skewed { min: 0.1, max: 5000.0, factor: FloatRange::skew_factor(-2.0) },
            ).with_unit(" ms").with_value_to_string(formatters::v2s_f32_rounded(1)),
            amp_decay: FloatParam::new(
                "Amp D", 300.0,
                FloatRange::Skewed { min: 1.0, max: 10000.0, factor: FloatRange::skew_factor(-2.0) },
            ).with_unit(" ms").with_value_to_string(formatters::v2s_f32_rounded(0)),
            amp_sustain: FloatParam::new("Amp S", 0.7, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0)),
            amp_release: FloatParam::new(
                "Amp R", 300.0,
                FloatRange::Skewed { min: 1.0, max: 10000.0, factor: FloatRange::skew_factor(-2.0) },
            ).with_unit(" ms").with_value_to_string(formatters::v2s_f32_rounded(0)),
            // Mod Envelope
            mod_env_attack: FloatParam::new(
                "Mod A", 1.0,
                FloatRange::Skewed { min: 0.1, max: 5000.0, factor: FloatRange::skew_factor(-2.0) },
            ).with_unit(" ms").with_value_to_string(formatters::v2s_f32_rounded(1)),
            mod_env_decay: FloatParam::new(
                "Mod D", 500.0,
                FloatRange::Skewed { min: 1.0, max: 10000.0, factor: FloatRange::skew_factor(-2.0) },
            ).with_unit(" ms").with_value_to_string(formatters::v2s_f32_rounded(0)),
            mod_env_sustain: FloatParam::new("Mod S", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0)),
            mod_env_release: FloatParam::new(
                "Mod R", 100.0,
                FloatRange::Skewed { min: 1.0, max: 5000.0, factor: FloatRange::skew_factor(-2.0) },
            ).with_unit(" ms").with_value_to_string(formatters::v2s_f32_rounded(0)),
            mod_env_depth: FloatParam::new("Mod Depth", 1.0, FloatRange::Linear { min: -4.0, max: 4.0 })
                .with_value_to_string(formatters::v2s_f32_rounded(2))
                .with_smoother(SmoothingStyle::Linear(10.0)),
            mod_env_target: EnumParam::new("Mod Target", ModTargetParam::FilterCutoff),
            // LFO 1
            lfo1_shape: EnumParam::new("LFO1 Shape", LfoShapeParam::Sine),
            lfo1_rate: FloatParam::new(
                "LFO1 Rate", 5.0,
                FloatRange::Skewed { min: 0.01, max: 30.0, factor: FloatRange::skew_factor(-1.5) },
            ).with_unit(" Hz").with_value_to_string(formatters::v2s_f32_rounded(2)),
            lfo1_depth: FloatParam::new("LFO1 Depth", 0.0, FloatRange::Linear { min: 0.0, max: 4.0 })
                .with_value_to_string(formatters::v2s_f32_rounded(2))
                .with_smoother(SmoothingStyle::Linear(10.0)),
            lfo1_target:    EnumParam::new("LFO1 Target",  ModTargetParam::AllOscPitch),
            lfo1_retrigger: BoolParam::new("LFO1 Retrig",  false),
            // LFO 2
            lfo2_shape: EnumParam::new("LFO2 Shape", LfoShapeParam::Triangle),
            lfo2_rate: FloatParam::new(
                "LFO2 Rate", 0.5,
                FloatRange::Skewed { min: 0.01, max: 30.0, factor: FloatRange::skew_factor(-1.5) },
            ).with_unit(" Hz").with_value_to_string(formatters::v2s_f32_rounded(2)),
            lfo2_depth: FloatParam::new("LFO2 Depth", 0.0, FloatRange::Linear { min: 0.0, max: 4.0 })
                .with_value_to_string(formatters::v2s_f32_rounded(2))
                .with_smoother(SmoothingStyle::Linear(10.0)),
            lfo2_target:    EnumParam::new("LFO2 Target",  ModTargetParam::FilterCutoff),
            lfo2_retrigger: BoolParam::new("LFO2 Retrig",  false),
            // Velocity Mod
            vel_mod_depth: FloatParam::new("Vel Depth", 0.0, FloatRange::Linear { min: -1.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_rounded(2))
                .with_smoother(SmoothingStyle::Linear(5.0)),
            vel_mod_target: EnumParam::new("Vel Target", ModTargetParam::Off),
            // Filter Engine
            filter_active:   BoolParam::new("Filter", false),
            filter_type:     EnumParam::new("Type",     FilterType::LP24),
            filter_style:    EnumParam::new("Style",    FilterStyle::Classic),
            filter_position: EnumParam::new("Position", FilterPosition::PostNam),
            filter_cutoff: FloatParam::new(
                "Cutoff", 1500.0,
                FloatRange::Skewed { min: 20.0, max: 20_000.0, factor: FloatRange::skew_factor(-2.0) },
            ).with_value_to_string(formatters::v2s_f32_hz_then_khz(1))
             .with_smoother(SmoothingStyle::Logarithmic(30.0)),
            filter_resonance: FloatParam::new("Resonance", 0.16, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(formatters::v2s_f32_rounded(2))
                .with_smoother(SmoothingStyle::Linear(20.0)),
            filter_env_amount: FloatParam::new("Env Amt", 4.0, FloatRange::Linear { min: -4.0, max: 4.0 })
                .with_unit(" oct").with_value_to_string(formatters::v2s_f32_rounded(1)),
            filter_env_attack: FloatParam::new(
                "Flt A", 0.1,
                FloatRange::Skewed { min: 0.1, max: 500.0, factor: FloatRange::skew_factor(-2.0) },
            ).with_unit(" ms").with_value_to_string(formatters::v2s_f32_rounded(1)),
            filter_env_decay: FloatParam::new(
                "Flt D", 230.0,
                FloatRange::Skewed { min: 5.0, max: 2000.0, factor: FloatRange::skew_factor(-2.0) },
            ).with_unit(" ms").with_value_to_string(formatters::v2s_f32_rounded(1)),
            filter_env_sustain: FloatParam::new("Flt S", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0)),
            filter_env_release: FloatParam::new(
                "Flt R", 200.0,
                FloatRange::Skewed { min: 5.0, max: 2000.0, factor: FloatRange::skew_factor(-2.0) },
            ).with_unit(" ms").with_value_to_string(formatters::v2s_f32_rounded(1)),
            filter_env_trigger: BoolParam::new("Flt Trig", true)
                .with_value_to_string(Arc::new(|v| {
                    if v { "Trigger".to_string() } else { "Gate".to_string() }
                }))
                .with_string_to_value(Arc::new(|s| match s.trim().to_lowercase().as_str() {
                    "trigger" | "on" | "true" => Some(true),
                    "gate" | "off" | "false"  => Some(false),
                    _                         => None,
                })),
            filter_drive: FloatParam::new("Flt Drive", 0.0, FloatRange::Linear { min: 0.0, max: 5.0 })
                .with_unit(" dB").with_value_to_string(formatters::v2s_f32_rounded(1)),
            filter_key_track: FloatParam::new("Key Track", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0)),
            filter_wet_dry: FloatParam::new("Flt Mix", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_smoother(SmoothingStyle::Linear(20.0)),
            filter_per_voice: BoolParam::new("Per Voice", false),
            // Corrosion
            corrosion_frequency: FloatParam::new(
                "Corr Freq", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 },
            ).with_value_to_string(Arc::new(move |v| format!("{:.0} hz", log_scale(v, 15.0, 22000.0)))),
            corrosion_width: FloatParam::new("Corr Width", 0.5, FloatRange::Linear { min: 0.1, max: 2.5 })
                .with_value_to_string(Arc::new(move |v| format!("{:.1}", v))),
            corrosion_noise_blend: FloatParam::new("Sine~Noise", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0)),
            corrosion_stereo: FloatParam::new("Corr Stereo", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0)),
            corrosion_amount: FloatParam::new("Corr Amt", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%").with_value_to_string(formatters::v2s_f32_percentage(0)),
            // NAM
            nam_active: BoolParam::new("NAM Active", false),
            nam_input_gain: FloatParam::new("NAM In", 0.0, FloatRange::Linear { min: -18.0, max: 18.0 })
                .with_unit(" dB").with_value_to_string(formatters::v2s_f32_rounded(1)),
            nam_model:       EnumParam::new("NAM Model", NamModel::PhilipsEL3541D),
            nam_is_loaded:   AtomicBool::new(false),
            nam_status_text: Arc::new(RwLock::new(String::from("No model loaded"))),
            // Output
            output_gain: FloatParam::new("Main Out", 0.0, FloatRange::Linear { min: -18.0, max: 18.0 })
                .with_unit(" dB").with_value_to_string(formatters::v2s_f32_rounded(1)),
        }
    }
}
