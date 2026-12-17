//! The souped-up mixer: independent VCO1 / VCO2 / SUB levels, SUM or NORM,
//! and the load-time conversion of sessions saved with the MIX2 crossfade.

mod common;

use nih_plug::prelude::Plugin;
use nih_plug::wrapper::state::{ParamValue, PluginState};
use plugin303::dsp::filter::Tier;
use plugin303::dsp::vco::Vco303;
use plugin303::dsp::voice::Voice;
use plugin303::params::{CircuitTopology, CompTolerance, OscMixMode, OscWave, VcaEnvMode, VcfTaps};
use plugin303::Plugin303;

const SR: f32 = 48_000.0;

/// A FUN voice on `tier` holding A2 (110 Hz) with the mixer at `[VCO1, VCO2,
/// SUB]` levels, VCO2 a tritone up (no shared harmonics), the filter open, the
/// output clipper bypassed and no analog wear. The FUN VCO LUT is cached
/// first, so the topology switch adopts it on every call and equal settings
/// render equal samples.
fn fun_voice(tier: Tier, levels: [f32; 3], mode: OscMixMode) -> Voice {
    Vco303::warm_cache_nominal(SR, true);
    let mut v = Voice::new(SR);
    v.update_clipper_params_immediate(common::bypassed_clipper());
    v.set_tier_immediate(tier);
    v.update_params(
        0.0, // tuning_cents
        0.0, // osc1_pitch_st
        6.0, // osc2_pitch_st
        levels[0],
        levels[1],
        OscWave::Saw,
        0.5, // osc1_pw
        levels[2],
        mode,
        1.0, // cutoff
        0.0, // resonance
        0.0, // env_mod
        0.5, // decay
        0.5, // accent
        0.0, // volume_db
        VcfTaps::FourPole,
        0.0,   // vcf_drive_db
        false, // advanced_env
        3.0,
        200.0,
        0.0,
        200.0, // MEG ADSR
        3.0,
        200.0,
        0.0,
        200.0, // VEG ADSR
        VcaEnvMode::Envelope,
        0,   // comp_age
        0.0, // comp_drift
        CompTolerance::Zero,
        0, // thermal_noise
        CircuitTopology::Fun,
        0.0, // sweep_pos
        0,   // comp_seed: Voice::new's, so no wear is applied
        0.5, // glide
        0.0, // reso_comp
    );
    v.note_on(45);
    v.set_gate(true, true, false, false);
    v
}

fn render(tier: Tier, levels: [f32; 3], mode: OscMixMode) -> Vec<f32> {
    let mut v = fun_voice(tier, levels, mode);
    (0..9600).map(|_| v.tick()).collect()
}

/// Magnitude of `x` at `hz` under a Hann window.
fn level_at(x: &[f32], hz: f64) -> f64 {
    let n = x.len() as f64;
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (i, &s) in x.iter().enumerate() {
        let t = i as f64;
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * t / n).cos();
        let phase = std::f64::consts::TAU * hz * t / SR as f64;
        re += w * s as f64 * phase.cos();
        im -= w * s as f64 * phase.sin();
    }
    re.hypot(im)
}

/// VCO1 has its own level: with every level at zero no oscillator reaches
/// the filter.
#[test]
fn every_level_at_zero_is_silent() {
    for tier in [Tier::Draft, Tier::Low, Tier::High] {
        let out = render(tier, [0.0, 0.0, 0.0], OscMixMode::Sum);
        let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak < 1e-6, "{tier:?}: peak {peak} with every level at 0");
    }
}

/// VCO2 adds to VCO1 instead of crossfading with it: VCO1's 110 Hz
/// fundamental keeps its level with VCO2 at 100%. The MIX2 crossfade removed
/// it, leaving VCO2 alone, which carries none of it.
#[test]
fn vco2_leaves_vco1_in_the_mix() {
    for tier in [Tier::Draft, Tier::High] {
        let at_110 = |levels| level_at(&render(tier, levels, OscMixMode::Sum)[2400..], 110.0);
        let alone = at_110([1.0, 0.0, 0.0]);
        let with_vco2 = at_110([1.0, 1.0, 0.0]) / alone;
        let vco2_only = at_110([0.0, 1.0, 0.0]) / alone;
        assert!(
            with_vco2 > 0.7 && vco2_only < 0.1,
            "{tier:?}: VCO1's fundamental with VCO2 at 100%: {with_vco2:.3}, with VCO2 alone: \
             {vco2_only:.3}"
        );
    }
}

/// NORM scales levels that add past 100% down to a total of 100%, and leaves
/// a total at or below 100% alone.
#[test]
fn norm_scales_only_levels_past_full() {
    for tier in [Tier::Draft, Tier::High] {
        let third = 1.0 / 3.0;
        assert_eq!(
            render(tier, [1.0, 1.0, 1.0], OscMixMode::Normalized),
            render(tier, [third, third, third], OscMixMode::Sum),
            "{tier:?}: NORM with every level at 100%"
        );
        assert_eq!(
            render(tier, [0.5, 0.25, 0.25], OscMixMode::Normalized),
            render(tier, [0.5, 0.25, 0.25], OscMixMode::Sum),
            "{tier:?}: NORM with the levels adding to 100%"
        );
    }
}

fn plugin_state(params: &[(&str, ParamValue)]) -> PluginState {
    PluginState {
        version: String::new(),
        params: params
            .iter()
            .map(|(id, value)| (id.to_string(), value.clone()))
            .collect(),
        fields: Default::default(),
    }
}

fn f32_param(state: &PluginState, id: &str) -> f32 {
    match state.params.get(id) {
        Some(ParamValue::F32(v)) => *v,
        other => panic!("{id} is {other:?}"),
    }
}

/// A session saved with the MIX2 crossfade, `(osc1 + sub)·(1 − mix2) +
/// osc2·mix2`, loads onto the SUM mixer with the same mix, and with OCTAVE
/// and TRANSPOSE neutral rather than left where the instance had them.
#[test]
fn mix2_sessions_load_with_the_same_mix() {
    let mut state = plugin_state(&[
        ("osc2_vol", ParamValue::F32(0.25)),
        ("sub_vol", ParamValue::F32(0.8)),
    ]);
    <Plugin303 as Plugin>::filter_state(&mut state);

    assert_eq!(f32_param(&state, "osc1_vol"), 0.75);
    assert_eq!(f32_param(&state, "osc2_vol"), 0.25);
    assert!((f32_param(&state, "sub_vol") - 0.6).abs() < 1e-6);
    for id in ["osc_mix_mode", "octave", "transpose"] {
        assert!(
            matches!(state.params.get(id), Some(ParamValue::I32(0))),
            "{id} is {:?}",
            state.params.get(id)
        );
    }
}

/// A session saved with the mixer loads as saved.
#[test]
fn mixer_sessions_load_unchanged() {
    let mut state = plugin_state(&[
        ("osc1_vol", ParamValue::F32(0.3)),
        ("osc2_vol", ParamValue::F32(0.25)),
        ("sub_vol", ParamValue::F32(0.8)),
        ("transpose", ParamValue::I32(5)),
    ]);
    <Plugin303 as Plugin>::filter_state(&mut state);

    assert_eq!(f32_param(&state, "osc1_vol"), 0.3);
    assert_eq!(f32_param(&state, "sub_vol"), 0.8);
    assert!(matches!(
        state.params.get("transpose"),
        Some(ParamValue::I32(5))
    ));
    assert_eq!(state.params.len(), 4);
}
