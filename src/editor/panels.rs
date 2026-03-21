/*
 * Copyright (C) 2026 Marinus Burger
 */
//! Editor panels for Polytron.
//!
//! `build_main_layout` produces a layout with a persistent header (presets,
//! meters, trigger) and two switchable tabs:
//!   - **SYNTH**: Oscillators 1–3, Noise, Amp/Mod envelopes, LFOs, Vel Mod
//!   - **FX**: Filter, Corrosion, NAM

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use crate::editor::data::{Data, PresetEvent};
use crate::editor::my_peak_meter::MyPeakMeter;
use crate::editor::single_knob::SingleKnob;
use crate::editor::widgets::create_trigger_button;
use crate::params::PolytronParams;
use nih_plug::prelude::{util, AtomicF32};
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::widgets::ResizeHandle;

// ── Local tab state model ─────────────────────────────────────────────────────

#[derive(Lens, Clone)]
struct TabState {
    active_tab: usize,
}

/// Private event for switching tabs (avoids clashing with vizia internals).
#[derive(Clone)]
enum PanelTabEvent {
    SelectTab(usize),
}

impl Model for TabState {
    fn event(&mut self, _cx: &mut EventContext, event: &mut Event) {
        event.map(|e: &PanelTabEvent, _| {
            if let PanelTabEvent::SelectTab(idx) = e {
                self.active_tab = *idx;
            }
        });
    }
}

// ── Constants & helpers ───────────────────────────────────────────────────────

/// Uniform knob diameter used throughout the plugin UI.
const K: f32 = 64.0;

fn section_label(cx: &mut Context, title: &'static str) {
    Label::new(cx, title)
        .class("section-header")
        .left(Stretch(1.0))
        .right(Stretch(1.0));
}

// ── Preset header (always visible) ────────────────────────────────────────────

pub fn build_preset_header(cx: &mut Context) {
    HStack::new(cx, |cx| {
        Label::new(cx, "Bank:").width(Stretch(0.2));
        PickList::new(cx, Data::bank_names, Data::selected_bank, true)
            .on_select(|cx, idx| cx.emit(PresetEvent::SelectBank(idx)))
            .width(Stretch(0.3));

        Label::new(cx, "Category:").width(Stretch(0.2));
        PickList::new(cx, Data::category_names, Data::selected_category, true)
            .on_select(|cx, idx| cx.emit(PresetEvent::SelectCategory(idx)))
            .width(Stretch(0.3));

        PickList::new(cx, Data::preset_names, Data::selected_preset, true)
            .on_select(|cx, idx| cx.emit(PresetEvent::SelectPreset(idx)))
            .width(Stretch(0.7));

        Button::new(
            cx,
            |cx| cx.emit(PresetEvent::SaveToFile),
            |cx| Label::new(cx, "Save"),
        );
        Button::new(
            cx,
            |cx| cx.emit(PresetEvent::LoadFromFile),
            |cx| Label::new(cx, "Open Preset"),
        );
    })
    .height(Stretch(0.05))
    .left(Stretch(0.01))
    .right(Stretch(0.01))
    .class("preset-header")
    .child_space(Stretch(1.0))
    .col_between(Pixels(6.0));
}

// ── SYNTH TAB ─────────────────────────────────────────────────────────────────

fn build_synth_tab(cx: &mut Context) {
    VStack::new(cx, |cx| {
        // ── Global ──────────────────────────────────────────────────────────
        HStack::new(cx, |cx| {
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.portamento,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.vel_to_level,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.output_gain,
                false,
                K,
                "vintage-knob",
            );
        })
        .height(Stretch(0.15))
        .class("global-class");

        // --------------------------------------------------------------------
        HStack::new(cx, |cx| {
            // OSC 1
            VStack::new(cx, |cx| {
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc1_waveform,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc1_level,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc1_coarse,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
                HStack::new(cx, |cx| {
                    SingleKnob::new(cx, Data::params, |p| &p.osc1_fine, false, K, "vintage-knob");
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc1_octave,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(cx, Data::params, |p| &p.osc1_pan, false, K, "vintage-knob");
                });
                HStack::new(cx, |cx| {
                    SingleKnob::new(cx, Data::params, |p| &p.osc1_pw, false, K, "vintage-knob");
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc1_unison,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc1_detune,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc1_spread,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc1_fm_depth,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
            })
            .class("osc-class");

            // OSC 2
            VStack::new(cx, |cx| {
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc2_waveform,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc2_level,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc2_coarse,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
                HStack::new(cx, |cx| {
                    SingleKnob::new(cx, Data::params, |p| &p.osc2_fine, false, K, "vintage-knob");
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc2_octave,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(cx, Data::params, |p| &p.osc2_pan, false, K, "vintage-knob");
                });
                HStack::new(cx, |cx| {
                    SingleKnob::new(cx, Data::params, |p| &p.osc2_pw, false, K, "vintage-knob");
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc2_unison,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc2_detune,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc2_spread,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc2_fm_depth,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
            })
            .class("osc-class");

            // OSC 3
            VStack::new(cx, |cx| {
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc3_waveform,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc3_level,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc3_coarse,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
                HStack::new(cx, |cx| {
                    SingleKnob::new(cx, Data::params, |p| &p.osc3_fine, false, K, "vintage-knob");
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc3_octave,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(cx, Data::params, |p| &p.osc3_pan, false, K, "vintage-knob");
                });
                HStack::new(cx, |cx| {
                    SingleKnob::new(cx, Data::params, |p| &p.osc3_pw, false, K, "vintage-knob");
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc3_unison,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc3_detune,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.osc3_spread,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(cx, Data::params, |p| &p.fm_target, false, K, "vintage-knob");
                });
            })
            .class("osc-class");
        })
        .height(Stretch(0.8));

        // --------------------------------------------------------------------

        // ── Noise | Amp Env | Mod Env — three groups in one row ─────────────
        HStack::new(cx, |cx| {
            // Noise
            VStack::new(cx, |cx| {
                section_label(cx, "Noise");
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.noise_color,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.noise_level,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.noise_tone,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
            })
            .width(Stretch(1.0))
            .class("noise-class");

            // Amplitude Envelope
            VStack::new(cx, |cx| {
                section_label(cx, "Amp Env");
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.amp_attack,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(cx, Data::params, |p| &p.amp_decay, false, K, "vintage-knob");
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.amp_sustain,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.amp_release,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
            })
            .width(Stretch(1.0))
            .class("amp-class");

            // Mod Envelope (wider: 6 controls)
            VStack::new(cx, |cx| {
                section_label(cx, "Mod Env");
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.mod_env_attack,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.mod_env_decay,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.mod_env_sustain,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.mod_env_release,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.mod_env_depth,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.mod_env_target,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
            })
            .width(Stretch(1.5))
            .class("mod-class");
        })
        .col_between(Pixels(12.0))
        .height(Stretch(0.2));

        // ── LFO 1 | LFO 2 | Velocity Mod — three groups in one row ─────────
        HStack::new(cx, |cx| {
            // LFO 1
            VStack::new(cx, |cx| {
                section_label(cx, "LFO 1");
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.lfo1_shape,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(cx, Data::params, |p| &p.lfo1_rate, false, K, "vintage-knob");
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.lfo1_depth,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.lfo1_target,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.lfo1_retrigger,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
            })
            .width(Stretch(1.0))
            .class("lfo1-class");

            // LFO 2
            VStack::new(cx, |cx| {
                section_label(cx, "LFO 2");
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.lfo2_shape,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(cx, Data::params, |p| &p.lfo2_rate, false, K, "vintage-knob");
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.lfo2_depth,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.lfo2_target,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.lfo2_retrigger,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
            })
            .width(Stretch(1.0))
            .class("lfo2-class");

            // Velocity Mod (narrower: 2 controls)
            VStack::new(cx, |cx| {
                section_label(cx, "Vel Mod");
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.vel_mod_depth,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.vel_mod_target,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
            })
            .width(Stretch(0.5))
            .class("vel-mod-class");
        })
        .col_between(Pixels(12.0))
        .height(Stretch(0.2));
    })
    .row_between(Pixels(8.0))
    .height(Stretch(2.0))
    .left(Stretch(0.01))
    .right(Stretch(0.01))
    .bottom(Stretch(0.03));
}

// ── FX TAB ────────────────────────────────────────────────────────────────────

fn build_fx_tab(cx: &mut Context) {
    VStack::new(cx, |cx| {
        // ── Filter ──────────────────────────────────────────────────────────
        section_label(cx, "Filter");
        // Row 1: mode/routing controls
        HStack::new(cx, |cx| {
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_active,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_type,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_style,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_position,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_per_voice,
                false,
                K,
                "vintage-knob",
            );
        });
        // Row 2: core sound parameters
        HStack::new(cx, |cx| {
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_cutoff,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_resonance,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_drive,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_key_track,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_wet_dry,
                false,
                K,
                "vintage-knob",
            );
        });
        // Row 3: filter envelope
        HStack::new(cx, |cx| {
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_env_amount,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_env_attack,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_env_decay,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_env_sustain,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_env_release,
                false,
                K,
                "vintage-knob",
            );
            SingleKnob::new(
                cx,
                Data::params,
                |p| &p.filter_env_trigger,
                false,
                K,
                "vintage-knob",
            );
        });

        // ── Corrosion | NAM — side-by-side ───────────────────────────────────
        HStack::new(cx, |cx| {
            VStack::new(cx, |cx| {
                section_label(cx, "Corrosion");
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.corrosion_amount,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.corrosion_frequency,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.corrosion_width,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.corrosion_noise_blend,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.corrosion_stereo,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
            })
            .width(Stretch(1.0))
            .class("fx-group");

            VStack::new(cx, |cx| {
                section_label(cx, "NAM");
                HStack::new(cx, |cx| {
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.nam_active,
                        false,
                        K,
                        "vintage-knob",
                    );
                    SingleKnob::new(cx, Data::params, |p| &p.nam_model, false, K, "vintage-knob");
                    SingleKnob::new(
                        cx,
                        Data::params,
                        |p| &p.nam_input_gain,
                        false,
                        K,
                        "vintage-knob",
                    );
                });
            })
            .width(Stretch(0.6))
            .class("fx-group");
        })
        .col_between(Pixels(16.0));
    })
    .row_between(Pixels(8.0))
    .height(Stretch(2.0))
    .left(Stretch(0.01))
    .right(Stretch(0.01))
    .height(Stretch(2.0));
}

// ── Main layout ───────────────────────────────────────────────────────────────

pub fn build_main_layout(params: &Arc<PolytronParams>, cx: &mut Context) {
    // Register local tab state before building any views that depend on it.
    TabState { active_tab: 0 }.build(cx);

    VStack::new(cx, |cx| {
        // ── Title ────────────────────────────────────────────────────────────
        Label::new(cx, "POLYTRON Synth by Convolution")
            .class("header-title")
            .height(Stretch(0.08))
            .left(Stretch(1.0))
            .right(Stretch(1.0));

        // ── Always-visible: Preset header ────────────────────────────────────
        build_preset_header(cx);

        // ── Always-visible: L/R VU meters ───────────────────
        HStack::new(cx, |cx| {
            MyPeakMeter::new(
                cx,
                Data::peak_meter_l
                    .map(|a: &Arc<AtomicF32>| util::gain_to_db(a.load(Ordering::Relaxed))),
                Some(Duration::from_millis(600)),
                false,
            )
            .class("vu-meter-no-text");
            MyPeakMeter::new(
                cx,
                Data::peak_meter_r
                    .map(|a: &Arc<AtomicF32>| util::gain_to_db(a.load(Ordering::Relaxed))),
                Some(Duration::from_millis(600)),
                true,
            )
            .class("vu-meter-no-text");
        })
        .class("meter-row")
        .left(Stretch(0.01))
        .right(Stretch(0.01))
        .col_between(Pixels(8.0))
        .height(Stretch(0.05));

        // ── Tab bar ──────────────────────────────────────────────────────────
        HStack::new(cx, |cx| {
            Button::new(
                cx,
                |cx| cx.emit(PanelTabEvent::SelectTab(0)),
                |cx| Label::new(cx, "SYNTH"),
            )
            .toggle_class("tab-active", TabState::active_tab.map(|t| *t == 0))
            .class("tab-button")
            .left(Stretch(1.0));

            Button::new(
                cx,
                |cx| cx.emit(PanelTabEvent::SelectTab(1)),
                |cx| Label::new(cx, "FX"),
            )
            .toggle_class("tab-active", TabState::active_tab.map(|t| *t == 1))
            .class("tab-button");
        })
        .class("tab-bar")
        .col_between(Pixels(4.0))
        .left(Stretch(0.01))
        .right(Stretch(0.01))
        .height(Stretch(0.05));

        // main-gui

        // ── Tab content — rebuilt reactively when the active tab changes ──────
        Binding::new(cx, TabState::active_tab, |cx, tab_lens| {
            match tab_lens.get(cx) {
                0 => build_synth_tab(cx),
                _ => build_fx_tab(cx),
            }
        });
    })
    .class("main-gui")
    .row_between(Pixels(8.0));
}
