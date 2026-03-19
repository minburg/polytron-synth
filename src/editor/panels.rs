/*
 * Copyright (C) 2026 Marinus Burger
 */
//! Editor panels for Polytron.
//!
//! `build_main_layout` produces a flat VStack of every parameter group.
//! Layout is intentionally unstyled — the user will arrange everything visually.
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use nih_plug::prelude::{util, AtomicF32};
use nih_plug_vizia::vizia::prelude::*;
use crate::editor::data::{Data, PresetEvent};
use crate::editor::my_peak_meter::MyPeakMeter;
use crate::editor::single_knob::SingleKnob;
use crate::editor::widgets::create_trigger_button;
use crate::params::KickParams;
// ── Section label ─────────────────────────────────────────────────────────────
fn section_label(cx: &mut Context, title: &'static str) {
    Label::new(cx, title).class("section-header");
}
// ── Knob row helper ───────────────────────────────────────────────────────────
/// Wraps a single SingleKnob with a fixed size — keep it small.
const K: f32 = 64.0;
// ── build_preset_header ───────────────────────────────────────────────────────
pub fn build_preset_header(cx: &mut Context) {
    HStack::new(cx, |cx| {
        // Bank dropdown
        Label::new(cx, "Bank:");
        PickList::new(cx, Data::bank_names, Data::selected_bank, true)
            .on_select(|cx, idx| cx.emit(PresetEvent::SelectBank(idx)));
        // Category dropdown
        Label::new(cx, "Cat:");
        PickList::new(cx, Data::category_names, Data::selected_category, true)
            .on_select(|cx, idx| cx.emit(PresetEvent::SelectCategory(idx)));
        // Preset dropdown
        PickList::new(cx, Data::preset_names, Data::selected_preset, true)
            .on_select(|cx, idx| cx.emit(PresetEvent::SelectPreset(idx)));
        // Action buttons
        Button::new(cx, |cx| cx.emit(PresetEvent::LoadSelection), |cx| Label::new(cx, "Load"));
        Button::new(cx, |cx| cx.emit(PresetEvent::SaveToFile),    |cx| Label::new(cx, "Save"));
        Button::new(cx, |cx| cx.emit(PresetEvent::LoadFromFile),  |cx| Label::new(cx, "Open"));
    });
}
// ── Main layout ───────────────────────────────────────────────────────────────
pub fn build_main_layout(
    params: &Arc<KickParams>,
    cx: &mut Context,
) {
    VStack::new(cx, |cx| {
        // ── Title ──────────────────────────────────────────────────────────
        Label::new(cx, "POLYTRON").class("plugin-title");
        // ── Preset header ──────────────────────────────────────────────────
        build_preset_header(cx);
        // ── Trigger + VU meters ────────────────────────────────────────────
        HStack::new(cx, |cx| {
            create_trigger_button(
                cx,
                "Trigger",
                Data::params.map(|p: &Arc<KickParams>| p.trigger.value()),
                params,
                |p| &p.trigger,
                "trigger-button",
                "trigger-button--active",
            );
            MyPeakMeter::new(
                cx,
                Data::peak_meter_l.map(|a: &Arc<AtomicF32>| {
                    util::gain_to_db(a.load(Ordering::Relaxed))
                }),
                Some(Duration::from_millis(600)),
                false,
            );
            MyPeakMeter::new(
                cx,
                Data::peak_meter_r.map(|a: &Arc<AtomicF32>| {
                    util::gain_to_db(a.load(Ordering::Relaxed))
                }),
                Some(Duration::from_millis(600)),
                true,
            );
        });
        // ── Global ─────────────────────────────────────────────────────────
        section_label(cx, "Global");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.portamento,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.vel_to_level, false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.output_gain,  false, K, "vintage-knob");
        });
        // ── Oscillator 1 ───────────────────────────────────────────────────
        section_label(cx, "Oscillator 1");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.osc1_waveform, false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc1_level,    false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc1_coarse,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc1_fine,     false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc1_octave,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc1_pan,      false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc1_pw,       false, K, "vintage-knob");
        });
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.osc1_unison,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc1_detune,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc1_spread,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc1_fm_depth, false, K, "vintage-knob");
        });
        // ── Oscillator 2 ───────────────────────────────────────────────────
        section_label(cx, "Oscillator 2");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.osc2_waveform, false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc2_level,    false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc2_coarse,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc2_fine,     false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc2_octave,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc2_pan,      false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc2_pw,       false, K, "vintage-knob");
        });
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.osc2_unison,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc2_detune,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc2_spread,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc2_fm_depth, false, K, "vintage-knob");
        });
        // ── Oscillator 3 / FM source ───────────────────────────────────────
        section_label(cx, "Oscillator 3 (FM source)");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.osc3_waveform, false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc3_level,    false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc3_coarse,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc3_fine,     false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc3_octave,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc3_pan,      false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc3_pw,       false, K, "vintage-knob");
        });
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.osc3_unison,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc3_detune,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.osc3_spread,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.fm_target,     false, K, "vintage-knob");
        });
        // ── Noise ──────────────────────────────────────────────────────────
        section_label(cx, "Noise");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.noise_color, false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.noise_level, false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.noise_tone,  false, K, "vintage-knob");
        });
        // ── Amplitude Envelope ─────────────────────────────────────────────
        section_label(cx, "Amplitude Envelope");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.amp_attack,  false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.amp_decay,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.amp_sustain, false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.amp_release, false, K, "vintage-knob");
        });
        // ── Mod Envelope ───────────────────────────────────────────────────
        section_label(cx, "Mod Envelope");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.mod_env_attack,  false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.mod_env_decay,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.mod_env_sustain, false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.mod_env_release, false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.mod_env_depth,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.mod_env_target,  false, K, "vintage-knob");
        });
        // ── LFO 1 ──────────────────────────────────────────────────────────
        section_label(cx, "LFO 1");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.lfo1_shape,     false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.lfo1_rate,      false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.lfo1_depth,     false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.lfo1_target,    false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.lfo1_retrigger, false, K, "vintage-knob");
        });
        // ── LFO 2 ──────────────────────────────────────────────────────────
        section_label(cx, "LFO 2");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.lfo2_shape,     false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.lfo2_rate,      false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.lfo2_depth,     false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.lfo2_target,    false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.lfo2_retrigger, false, K, "vintage-knob");
        });
        // ── Velocity Mod ───────────────────────────────────────────────────
        section_label(cx, "Velocity Mod");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.vel_to_level,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.vel_mod_depth,  false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.vel_mod_target, false, K, "vintage-knob");
        });
        // ── Filter ─────────────────────────────────────────────────────────
        section_label(cx, "Filter");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.filter_active,    false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_type,      false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_style,     false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_position,  false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_per_voice, false, K, "vintage-knob");
        });
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.filter_cutoff,     false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_resonance,  false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_drive,      false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_key_track,  false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_wet_dry,    false, K, "vintage-knob");
        });
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.filter_env_amount,  false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_env_attack,  false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_env_decay,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_env_sustain, false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_env_release, false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.filter_env_trigger, false, K, "vintage-knob");
        });
        // ── Corrosion ──────────────────────────────────────────────────────
        section_label(cx, "Corrosion");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.corrosion_amount,        false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.corrosion_frequency,     false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.corrosion_width,         false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.corrosion_noise_blend,   false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.corrosion_stereo,        false, K, "vintage-knob");
        });
        // ── NAM ────────────────────────────────────────────────────────────
        section_label(cx, "NAM");
        HStack::new(cx, |cx| {
            SingleKnob::new(cx, Data::params, |p| &p.nam_active,     false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.nam_model,      false, K, "vintage-knob");
            SingleKnob::new(cx, Data::params, |p| &p.nam_input_gain, false, K, "vintage-knob");
        });
    });
}
