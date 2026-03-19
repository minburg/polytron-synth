use serde::{Deserialize, Serialize};
use crate::{FilterPosition, FilterType, FilterStyle, NamModel};
use crate::params::{
    OscWaveformParam, NoiseColorParam, LfoShapeParam, FmTargetParam, ModTargetParam,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PresetOrigin {
    #[serde(rename = "Factory")] Factory,
    #[serde(rename = "User")]    User,
}
impl Default for PresetOrigin {
    fn default() -> Self { PresetOrigin::Factory }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Preset {
    pub name: String,
    #[serde(default)] pub origin: PresetOrigin,
    #[serde(default)] pub categories: Vec<String>,
    // Global
    #[serde(default)] pub portamento:   f32,
    #[serde(default = "default_vel_to_level")] pub vel_to_level: f32,
    // Osc 1
    #[serde(default = "default_osc_wave")]  pub osc1_waveform: OscWaveformParam,
    #[serde(default = "default_osc1_level")] pub osc1_level:   f32,
    #[serde(default)] pub osc1_coarse:  f32,
    #[serde(default)] pub osc1_fine:    f32,
    #[serde(default)] pub osc1_octave:  i32,
    #[serde(default)] pub osc1_pan:     f32,
    #[serde(default = "default_pw")] pub osc1_pw: f32,
    #[serde(default = "default_unison")] pub osc1_unison: i32,
    #[serde(default = "default_detune")] pub osc1_detune: f32,
    #[serde(default = "default_spread")] pub osc1_spread: f32,
    #[serde(default)] pub osc1_fm_depth: f32,
    // Osc 2
    #[serde(default = "default_osc_wave")]  pub osc2_waveform: OscWaveformParam,
    #[serde(default)] pub osc2_level:   f32,
    #[serde(default)] pub osc2_coarse:  f32,
    #[serde(default)] pub osc2_fine:    f32,
    #[serde(default)] pub osc2_octave:  i32,
    #[serde(default)] pub osc2_pan:     f32,
    #[serde(default = "default_pw")] pub osc2_pw: f32,
    #[serde(default = "default_unison")] pub osc2_unison: i32,
    #[serde(default = "default_detune")] pub osc2_detune: f32,
    #[serde(default = "default_spread")] pub osc2_spread: f32,
    #[serde(default)] pub osc2_fm_depth: f32,
    // Osc 3 (FM source)
    #[serde(default = "default_osc3_wave")] pub osc3_waveform: OscWaveformParam,
    #[serde(default)] pub osc3_level:   f32,
    #[serde(default)] pub osc3_coarse:  f32,
    #[serde(default)] pub osc3_fine:    f32,
    #[serde(default)] pub osc3_octave:  i32,
    #[serde(default)] pub osc3_pan:     f32,
    #[serde(default = "default_pw")] pub osc3_pw: f32,
    #[serde(default = "default_unison")] pub osc3_unison: i32,
    #[serde(default)] pub osc3_detune:  f32,
    #[serde(default)] pub osc3_spread:  f32,
    #[serde(default)] pub fm_target: FmTargetParam,
    // Noise
    #[serde(default)] pub noise_color: NoiseColorParam,
    #[serde(default)] pub noise_level: f32,
    #[serde(default = "default_noise_tone")] pub noise_tone: f32,
    // Amplitude ADSR
    #[serde(default = "default_amp_attack")]  pub amp_attack:  f32,
    #[serde(default = "default_amp_decay")]   pub amp_decay:   f32,
    #[serde(default = "default_amp_sustain")] pub amp_sustain: f32,
    #[serde(default = "default_amp_decay")]   pub amp_release: f32,
    // Mod Envelope
    #[serde(default = "default_mod_attack")]  pub mod_env_attack:  f32,
    #[serde(default = "default_mod_decay")]   pub mod_env_decay:   f32,
    #[serde(default)] pub mod_env_sustain: f32,
    #[serde(default = "default_mod_release")] pub mod_env_release: f32,
    #[serde(default = "default_mod_depth")]   pub mod_env_depth:   f32,
    #[serde(default = "default_mod_env_target")] pub mod_env_target: ModTargetParam,
    // LFO 1
    #[serde(default)] pub lfo1_shape: LfoShapeParam,
    #[serde(default = "default_lfo1_rate")] pub lfo1_rate:  f32,
    #[serde(default)] pub lfo1_depth: f32,
    #[serde(default = "default_lfo1_target")] pub lfo1_target: ModTargetParam,
    #[serde(default)] pub lfo1_retrigger: bool,
    // LFO 2
    #[serde(default = "default_lfo2_shape")] pub lfo2_shape: LfoShapeParam,
    #[serde(default = "default_lfo2_rate")]  pub lfo2_rate:  f32,
    #[serde(default)] pub lfo2_depth: f32,
    #[serde(default = "default_lfo2_target")] pub lfo2_target: ModTargetParam,
    #[serde(default)] pub lfo2_retrigger: bool,
    // Velocity Mod
    #[serde(default)] pub vel_mod_depth: f32,
    #[serde(default)] pub vel_mod_target: ModTargetParam,
    // Filter
    #[serde(default)] pub filter_active:   bool,
    #[serde(default)] pub filter_type:     FilterType,
    #[serde(default)] pub filter_style:    FilterStyle,
    #[serde(default)] pub filter_position: FilterPosition,
    #[serde(default = "default_filter_cutoff")]    pub filter_cutoff:      f32,
    #[serde(default = "default_filter_resonance")] pub filter_resonance:   f32,
    #[serde(default = "default_filter_env_amount")]pub filter_env_amount:  f32,
    #[serde(default = "default_filter_env_attack")]pub filter_env_attack:  f32,
    #[serde(default = "default_filter_env_decay")] pub filter_env_decay:   f32,
    #[serde(default)] pub filter_env_sustain:  f32,
    #[serde(default = "default_filter_env_release")]pub filter_env_release: f32,
    #[serde(default = "default_filter_env_trigger")]pub filter_env_trigger: bool,
    #[serde(default)] pub filter_drive:      f32,
    #[serde(default)] pub filter_key_track:  f32,
    #[serde(default = "default_filter_wet_dry")] pub filter_wet_dry: f32,
    #[serde(default)] pub filter_per_voice:  bool,
    #[serde(default)] pub filter_style_kept: (),  // padding for old field removal
    // Corrosion
    #[serde(default = "default_corrosion_freq")]  pub corrosion_frequency:   f32,
    #[serde(default = "default_corrosion_width")] pub corrosion_width:       f32,
    #[serde(default = "default_corrosion_blend")] pub corrosion_noise_blend: f32,
    #[serde(default)] pub corrosion_stereo: f32,
    #[serde(default)] pub corrosion_amount: f32,
    // NAM + Output
    #[serde(default)] pub nam_active:     bool,
    #[serde(default)] pub nam_input_gain: f32,
    #[serde(default)] pub nam_model:      NamModel,
    #[serde(default)] pub output_gain:    f32,
}
// ── Defaults ──────────────────────────────────────────────────────────────────
fn default_vel_to_level()      -> f32 { 0.5 }
fn default_osc_wave()          -> OscWaveformParam { OscWaveformParam::Saw }
fn default_osc3_wave()         -> OscWaveformParam { OscWaveformParam::Sine }
fn default_osc1_level()        -> f32 { 1.0 }
fn default_pw()                -> f32 { 0.5 }
fn default_unison()            -> i32 { 1 }
fn default_detune()            -> f32 { 10.0 }
fn default_spread()            -> f32 { 0.7 }
fn default_noise_tone()        -> f32 { 20_000.0 }
fn default_amp_attack()        -> f32 { 2.0 }
fn default_amp_decay()         -> f32 { 150.0 }
fn default_amp_sustain()       -> f32 { 0.7 }
fn default_mod_attack()        -> f32 { 1.0 }
fn default_mod_decay()         -> f32 { 500.0 }
fn default_mod_release()       -> f32 { 100.0 }
fn default_mod_depth()         -> f32 { 1.0 }
fn default_mod_env_target()    -> ModTargetParam { ModTargetParam::FilterCutoff }
fn default_lfo1_rate()         -> f32 { 5.0 }
fn default_lfo1_target()       -> ModTargetParam { ModTargetParam::AllOscPitch }
fn default_lfo2_shape()        -> LfoShapeParam { LfoShapeParam::Triangle }
fn default_lfo2_rate()         -> f32 { 0.5 }
fn default_lfo2_target()       -> ModTargetParam { ModTargetParam::FilterCutoff }
fn default_filter_cutoff()     -> f32 { 1500.0 }
fn default_filter_resonance()  -> f32 { 0.16 }
fn default_filter_env_amount() -> f32 { 4.0 }
fn default_filter_env_attack() -> f32 { 0.1 }
fn default_filter_env_decay()  -> f32 { 230.0 }
fn default_filter_env_release()-> f32 { 200.0 }
fn default_filter_env_trigger()-> bool { true }
fn default_filter_wet_dry()    -> f32 { 1.0 }
fn default_corrosion_freq()    -> f32 { 0.5 }
fn default_corrosion_width()   -> f32 { 0.5 }
fn default_corrosion_blend()   -> f32 { 1.0 }
impl Default for OscWaveformParam {
    fn default() -> Self { OscWaveformParam::Saw }
}
impl Default for NoiseColorParam {
    fn default() -> Self { NoiseColorParam::White }
}
impl Default for LfoShapeParam {
    fn default() -> Self { LfoShapeParam::Sine }
}
impl Default for FmTargetParam {
    fn default() -> Self { FmTargetParam::Off }
}
impl Default for ModTargetParam {
    fn default() -> Self { ModTargetParam::Off }
}
impl Default for NamModel {
    fn default() -> Self { NamModel::PhilipsEL3541D }
}
impl Default for Preset {
    fn default() -> Self {
        Self {
            name: "Default".to_string(),
            origin: PresetOrigin::Factory,
            categories: Vec::new(),
            portamento: 0.0,
            vel_to_level: 0.5,
            osc1_waveform: OscWaveformParam::Saw,
            osc1_level: 1.0,
            osc1_coarse: 0.0, osc1_fine: 0.0, osc1_octave: 0,
            osc1_pan: 0.0,
            osc1_pw: 0.5, osc1_unison: 1, osc1_detune: 10.0, osc1_spread: 0.7,
            osc1_fm_depth: 0.0,
            osc2_waveform: OscWaveformParam::Saw,
            osc2_level: 0.0,
            osc2_coarse: 0.0, osc2_fine: 0.0, osc2_octave: 0,
            osc2_pan: 0.0,
            osc2_pw: 0.5, osc2_unison: 1, osc2_detune: 10.0, osc2_spread: 0.7,
            osc2_fm_depth: 0.0,
            osc3_waveform: OscWaveformParam::Sine,
            osc3_level: 0.0,
            osc3_coarse: 0.0, osc3_fine: 0.0, osc3_octave: 0,
            osc3_pan: 0.0,
            osc3_pw: 0.5, osc3_unison: 1, osc3_detune: 0.0, osc3_spread: 0.0,
            fm_target: FmTargetParam::Off,
            noise_color: NoiseColorParam::White,
            noise_level: 0.0, noise_tone: 20_000.0,
            amp_attack: 2.0, amp_decay: 150.0, amp_sustain: 0.7, amp_release: 300.0,
            mod_env_attack: 1.0, mod_env_decay: 500.0, mod_env_sustain: 0.0,
            mod_env_release: 100.0, mod_env_depth: 1.0,
            mod_env_target: ModTargetParam::FilterCutoff,
            lfo1_shape: LfoShapeParam::Sine, lfo1_rate: 5.0, lfo1_depth: 0.0,
            lfo1_target: ModTargetParam::AllOscPitch, lfo1_retrigger: false,
            lfo2_shape: LfoShapeParam::Triangle, lfo2_rate: 0.5, lfo2_depth: 0.0,
            lfo2_target: ModTargetParam::FilterCutoff, lfo2_retrigger: false,
            vel_mod_depth: 0.0, vel_mod_target: ModTargetParam::Off,
            filter_active: false,
            filter_type: FilterType::LP24,
            filter_style: FilterStyle::Classic,
            filter_position: FilterPosition::PostNam,
            filter_cutoff: 1500.0, filter_resonance: 0.16,
            filter_env_amount: 4.0, filter_env_attack: 0.1, filter_env_decay: 230.0,
            filter_env_sustain: 0.0, filter_env_release: 200.0,
            filter_env_trigger: true, filter_drive: 0.0, filter_key_track: 0.0,
            filter_wet_dry: 1.0, filter_per_voice: false,
            filter_style_kept: (),
            corrosion_frequency: 0.5, corrosion_width: 0.5, corrosion_noise_blend: 1.0,
            corrosion_stereo: 0.0, corrosion_amount: 0.0,
            nam_active: false, nam_input_gain: 0.0,
            nam_model: NamModel::PhilipsEL3541D,
            output_gain: 0.0,
        }
    }
}
include!(concat!(env!("OUT_DIR"), "/presets_generated.rs"));
pub fn get_factory_presets() -> Vec<Preset> {
    PRESET_JSONS
        .iter()
        .map(|json| serde_json::from_str(json).expect("Failed to parse factory preset"))
        .collect()
}
