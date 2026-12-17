use plugin303::dsp::filter::Tier;
use plugin303::dsp::vco::Vco303;
use plugin303::dsp::voice::Voice;
use plugin303::params::{
    CircuitTopology, CompTolerance, OscMixMode, OscWave, VcaEnvMode, VcfTaps,
};

fn realized_hz(buf: &[f32], sr: f32) -> f32 {
    let (mut first_t, mut last_t, mut count) = (-1.0f64, 0.0f64, 0i64);
    for i in 1..buf.len() {
        if buf[i - 1] < 0.0 && buf[i] >= 0.0 {
            let frac = (-buf[i - 1] as f64) / ((buf[i] - buf[i - 1]) as f64);
            let t = (i - 1) as f64 + frac;
            if first_t < 0.0 {
                first_t = t;
            } else {
                last_t = t;
                count += 1;
            }
        }
    }
    if count == 0 || last_t <= first_t {
        return 0.0;
    }
    (count as f64 * sr as f64 / (last_t - first_t)) as f32
}

#[test]
fn test_live_tweaks_during_playback() {
    let sr = 48000.0;
    let mut v = Voice::new(sr);
    v.set_tier_immediate(Tier::Best);
    v.set_wave(OscWave::Saw);
    v.set_cutoff(4000.0);
    v.set_reso(0.0);

    let note = 60u8; // Middle C = 261.63 Hz
    let target = 440.0 * 2.0f32.powf((note as f32 - 69.0) / 12.0);

    // Start playing note
    v.note_on(note);
    v.set_gate(true, true, false, false);

    // Warm up 1 second
    for _ in 0..48000 {
        v.tick();
    }

    let buf0: Vec<f32> = (0..4800).map(|_| v.tick()).collect();
    let hz0 = realized_hz(&buf0, sr);
    let error0 = (1200.0 * (hz0 / target).log2()).abs();
    eprintln!("Initial steady pitch: {hz0:.2} Hz (target {target:.2} Hz, error {error0:.1} cents)");

    // Tweak age + tolerance live while playing
    v.update_params(
        0.0,
        0.0,
        0.0,
        1.0, // osc1_vol
        0.0,
        OscWave::Saw,
        0.5,
        0.0,
        plugin303::params::OscMixMode::Sum,
        0.5,
        0.5,
        0.5,
        0.5,
        0.5,
        0.0,
        VcfTaps::FourPole,
        0.0,
        false,
        3.0,
        200.0,
        0.0,
        200.0,
        3.0,
        200.0,
        0.0,
        200.0,
        VcaEnvMode::Envelope,
        50,
        0.0,
        CompTolerance::Five,
        0,
        CircuitTopology::Accurate,
        0.0,
        1337,
        0.5,
        0.0,
    );

    // Sample immediately after update_params
    let buf_imm: Vec<f32> = (0..4800).map(|_| v.tick()).collect();
    let hz_imm = realized_hz(&buf_imm, sr);
    let error_imm = (1200.0 * (hz_imm / target).log2()).abs();
    eprintln!(
        "Pitch immediately after live age tweak: {hz_imm:.2} Hz (error {error_imm:.1} cents)"
    );

    // Wait 1.0s for worker thread + thermal settling
    for _ in 0..48000 {
        v.tick();
    }

    let buf_settled: Vec<f32> = (0..4800).map(|_| v.tick()).collect();
    let hz_settled = realized_hz(&buf_settled, sr);
    let error_settled = (1200.0 * (hz_settled / target).log2()).abs();
    eprintln!("Pitch 1s after live age tweak: {hz_settled:.2} Hz (error {error_settled:.1} cents)");
}

/// OCTAVE/TRANSPOSE move a held note at once, on the polyBLEP oscillator
/// (Draft) and the circuit VCO (High) alike.
#[test]
fn transpose_moves_a_held_note() {
    let sr = 48000.0;
    for tier in [Tier::Draft, Tier::High] {
        let mut v = Voice::new(sr);
        v.set_tier_immediate(tier);
        v.set_wave(OscWave::Saw);
        v.set_cutoff(4000.0);
        v.set_reso(0.0);
        v.note_on(57); // A3, 220 Hz
        v.set_gate(true, true, false, false);
        for _ in 0..4800 {
            v.tick();
        }
        let base: Vec<f32> = (0..9600).map(|_| v.tick()).collect();
        let base_hz = realized_hz(&base, sr);

        for st in [12, -12, 7] {
            v.set_transpose(st);
            for _ in 0..2400 {
                v.tick();
            }
            let buf: Vec<f32> = (0..9600).map(|_| v.tick()).collect();
            let hz = realized_hz(&buf, sr);
            let off_ct = 1200.0 * (hz / base_hz).log2() - 100.0 * st as f32;
            assert!(
                off_ct.abs() < 10.0,
                "{tier:?}: {st:+} st moved {base_hz:.2} Hz to {hz:.2} Hz, {off_ct:+.1} ct off"
            );
        }
    }
}

/// 0.5 s of a FUN voice on `tier` holding `note` with PITCH1 at +24 st and
/// OCTAVE/TRANSPOSE at `transpose` semitones. The FUN VCO LUT is cached first,
/// so equal pitches render equal samples on the circuit tiers.
fn render_transposed(tier: Tier, note: u8, transpose: i32) -> Vec<f32> {
    let sr = 48000.0;
    Vco303::warm_cache_nominal(sr, true);
    let mut v = Voice::new(sr);
    v.set_tier_immediate(tier);
    v.update_params(
        0.0,  // tuning_cents
        24.0, // osc1_pitch_st
        0.0,  // osc2_pitch_st
        1.0,  // osc1_vol
        0.0,  // osc2_vol
        OscWave::Saw,
        0.5, // osc1_pw
        0.0, // sub_vol
        OscMixMode::Sum,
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
        0,   // comp_seed
        0.5, // glide
        0.0, // reso_comp
    );
    v.set_transpose(transpose);
    v.note_on(note);
    v.set_gate(true, true, false, false);
    (0..24000).map(|_| v.tick()).collect()
}

/// OCTAVE/TRANSPOSE stop at FUN's note range, MIDI 0 to 108. Past C8 the
/// circuit VCO has no pitch to play, and with PITCH1 on top the polyBLEP
/// oscillators ran past the sample rate, where their output grew without
/// bound.
#[test]
fn transpose_stops_at_the_note_range() {
    for tier in [Tier::Draft, Tier::Low, Tier::High] {
        for (note, st) in [(108, 36), (0, -36)] {
            assert!(
                render_transposed(tier, note, st) == render_transposed(tier, note, 0),
                "{tier:?}: note {note} at {st:+} st plays past the note range"
            );
        }
    }
}
