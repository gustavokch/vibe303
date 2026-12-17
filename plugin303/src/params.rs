use crate::dsp::filter::Tier;
use nih_plug::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Enum, Serialize, Deserialize)]
pub enum CompTolerance {
    #[default]
    #[name = "0%"]
    Zero,
    #[name = "0.5%"]
    PointFive,
    #[name = "2%"]
    Two,
    #[name = "5%"]
    Five,
    #[name = "10%"]
    Ten,
}

impl CompTolerance {
    pub fn as_f64(&self) -> f64 {
        match self {
            CompTolerance::Zero => 0.0,
            CompTolerance::PointFive => 0.005,
            CompTolerance::Two => 0.02,
            CompTolerance::Five => 0.05,
            CompTolerance::Ten => 0.10,
        }
    }
}

/// The analog settings the last CALIBRATE trimmed the circuit VCOs for. The
/// live components follow AGE / TOL / SEED at once; the VCO pitch LUTs follow
/// this snapshot. The gap between the two is the audible component pitch
/// error, until the next CALIBRATE. Saved with the project, so a reload plays
/// the same trim.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct VcoTrim {
    pub age: i32,
    pub tolerance: CompTolerance,
    pub seed: i32,
    /// RECAL: the share of the component pitch error the trim removes.
    pub recal: f32,
}

impl VcoTrim {
    /// Factory trim: nominal components, fully trimmed.
    pub const NEUTRAL: Self = Self {
        age: 0,
        tolerance: CompTolerance::Zero,
        seed: 0,
        recal: 1.0,
    };

    /// The trim the current parameters ask for.
    pub fn from_params(p: &Plugin303Params) -> Self {
        Self {
            age: p.comp_age.value(),
            tolerance: p.tolerance.value(),
            seed: p.comp_seed.value(),
            recal: p.recalibration_scale.value(),
        }
        .normalized()
    }

    /// Clears the fields that cannot change the LUTs, so trims with equal LUTs
    /// compare equal: the seed only draws tolerance deviations, and RECAL only
    /// scales a component error.
    pub fn normalized(self) -> Self {
        let nominal = self.age == 0 && self.tolerance == CompTolerance::Zero;
        Self {
            seed: if self.tolerance == CompTolerance::Zero {
                0
            } else {
                self.seed
            },
            recal: if nominal { 1.0 } else { self.recal },
            ..self
        }
    }
}

impl Default for VcoTrim {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Enum)]
pub enum CircuitTopology {
    #[name = "Accurate"]
    Accurate,
    #[default]
    #[name = "Fun"]
    Fun,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Enum)]
pub enum OscWave {
    #[default]
    #[name = "Saw"]
    Saw,
    #[name = "Square"]
    Square,
    #[name = "Sweep"]
    Sweep,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Enum)]
pub enum VcfTaps {
    #[name = "2-pole (12 dB/oct)"]
    TwoPole,
    #[name = "3-pole (18 dB/oct)"]
    ThreePole,
    #[default]
    #[name = "4-pole (24 dB/oct)"]
    FourPole,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Enum)]
pub enum VcaEnvMode {
    #[name = "Gate"]
    Gate,
    #[default]
    #[name = "Envelope"]
    Envelope,
}

/// How the souped-up mixer combines the VCO1, VCO2 and SUB levels.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Enum)]
pub enum OscMixMode {
    /// The levels add, like a hardware mixer: stacking oscillators drives the
    /// filter harder.
    #[default]
    #[name = "Sum"]
    Sum,
    /// Levels that add past 100% are scaled down, so stacking oscillators
    /// never drives the filter harder than one oscillator at full level.
    #[name = "Normalized"]
    Normalized,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Enum)]
pub enum ClipperOversampling {
    #[default]
    #[name = "2x"]
    X2,
    #[name = "4x"]
    X4,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Enum)]
pub enum SequencerMode {
    #[default]
    #[name = "Direct Grid"]
    DirectGrid,
    #[name = "Decoupled (Roland 303)"]
    DecoupledHardware,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Enum)]
pub enum Timebase {
    #[default]
    #[name = "16th (Straight)"]
    Straight,
    #[name = "12th (Triplet)"]
    Triplet,
}

impl Timebase {
    pub fn ticks_per_step(self) -> f64 {
        match self {
            Self::Straight => 6.0,
            Self::Triplet => 8.0,
        }
    }
    pub fn gate_on_ticks(self) -> f64 {
        match self {
            Self::Straight => 3.0,
            Self::Triplet => 5.0,
        }
    }
    /// Steps per quarter note. Derived from `ticks_per_step` on the 24-tick
    /// beat, so the step rate and the gate ticks cannot disagree.
    pub fn steps_per_beat(self) -> f64 {
        24.0 / self.ticks_per_step()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum StepGate {
    Rest,
    Note,
    Tie,
}

impl Default for StepGate {
    fn default() -> Self {
        Self::Note
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SequencerStep {
    pub semitone: i8, // 0..12
    pub octave: i8,   // -2..2
    pub gate: StepGate,
    pub accent: bool,
    pub slide: bool,
    pub gate_len: f32, // 0.0..1.0
    pub velocity: f32, // 0.0..1.0
}

impl Default for SequencerStep {
    fn default() -> Self {
        Self {
            semitone: 0,
            octave: 0,
            gate: StepGate::Note,
            accent: false,
            slide: false,
            gate_len: 0.5,
            velocity: 0.7,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SequencerPattern {
    pub steps: [SequencerStep; 16],
}

impl Default for SequencerPattern {
    fn default() -> Self {
        let mut steps = [SequencerStep::default(); 16];
        // Classic acid baseline initial pattern with NOTE, TIE, REST variation
        steps[0].accent = true;
        steps[1].gate = StepGate::Tie;
        steps[2].semitone = 3; // D#
        steps[2].slide = true;
        steps[3].gate = StepGate::Rest;
        steps[4].accent = true;
        steps[5].gate = StepGate::Tie;
        steps[6].semitone = 7; // G
        steps[6].slide = true;
        steps[7].gate = StepGate::Rest;
        steps[8].semitone = 10; // A#
        steps[8].accent = true;
        steps[9].gate = StepGate::Tie;
        steps[10].semitone = 12; // C4
        steps[10].slide = true;
        steps[11].gate = StepGate::Rest;
        steps[12].accent = true;
        steps[13].gate = StepGate::Tie;
        steps[14].semitone = 7; // G
        steps[14].slide = true;
        steps[15].gate = StepGate::Rest;

        Self { steps }
    }
}

impl SequencerPattern {
    pub fn compile(&self, num_steps: u8, mode: SequencerMode) -> crate::dsp::sequencer::Pattern {
        let num_steps = num_steps.clamp(1, 16);
        let mut pitches = [crate::dsp::sequencer::PitchEntry::default(); 16];
        let mut timing = [crate::dsp::sequencer::TimeEntry::Rest; 16];

        match mode {
            SequencerMode::DirectGrid => {
                for i in 0..16 {
                    timing[i] = match self.steps[i].gate {
                        StepGate::Note => crate::dsp::sequencer::TimeEntry::Note,
                        StepGate::Tie => crate::dsp::sequencer::TimeEntry::Tie,
                        StepGate::Rest => crate::dsp::sequencer::TimeEntry::Rest,
                    };
                    pitches[i] = crate::dsp::sequencer::PitchEntry {
                        key: self.steps[i].semitone,
                        octave: self.steps[i].octave,
                        accent: self.steps[i].accent,
                        slide: self.steps[i].slide,
                    };
                }
            }
            SequencerMode::DecoupledHardware => {
                let mut note_count = 0;
                for i in 0..num_steps as usize {
                    timing[i] = match self.steps[i].gate {
                        StepGate::Note => {
                            pitches[note_count] = crate::dsp::sequencer::PitchEntry {
                                key: self.steps[i].semitone,
                                octave: self.steps[i].octave,
                                accent: self.steps[i].accent,
                                slide: self.steps[i].slide,
                            };
                            note_count += 1;
                            crate::dsp::sequencer::TimeEntry::Note
                        }
                        StepGate::Tie => crate::dsp::sequencer::TimeEntry::Tie,
                        StepGate::Rest => crate::dsp::sequencer::TimeEntry::Rest,
                    };
                }
            }
        }

        let decoupled = match mode {
            SequencerMode::DirectGrid => false,
            SequencerMode::DecoupledHardware => true,
        };

        crate::dsp::sequencer::Pattern {
            pitches,
            timing,
            num_steps,
            decoupled,
        }
    }
}

#[derive(Params)]
pub struct Plugin303Params {
    #[id = "tier"]
    pub tier: EnumParam<Tier>,

    #[id = "topology"]
    pub topology: EnumParam<CircuitTopology>,

    // --- Classic Front Panel ---
    #[id = "tuning"]
    pub tuning: FloatParam,
    #[id = "octave"]
    pub octave: FloatParam,
    #[id = "transpose"]
    pub transpose: FloatParam,
    #[id = "cutoff"]
    pub cutoff: FloatParam,
    #[id = "resonance"]
    pub resonance: FloatParam,
    #[id = "env_mod"]
    pub env_mod: FloatParam,
    #[id = "decay"]
    pub decay: FloatParam,
    #[id = "accent"]
    pub accent: FloatParam,
    #[id = "waveform"]
    pub waveform: EnumParam<OscWave>,
    #[id = "volume"]
    pub volume: FloatParam,

    // --- Sequencer ---
    #[id = "seq_run"]
    pub seq_run: BoolParam,
    #[id = "seq_sync"]
    pub seq_sync: BoolParam,
    #[id = "seq_tempo"]
    pub seq_tempo: FloatParam,
    #[id = "seq_length"]
    pub seq_length: IntParam,
    #[id = "seq_mode"]
    pub seq_mode: EnumParam<SequencerMode>,
    #[id = "seq_timebase"]
    pub seq_timebase: EnumParam<Timebase>,
    #[id = "seq_jitter"]
    pub seq_jitter: BoolParam,
    #[id = "midi_out"]
    pub midi_out: BoolParam,
    #[id = "midi_out_channel"]
    pub midi_out_channel: IntParam,
    #[id = "synth_bypass"]
    pub synth_bypass: BoolParam,

    // --- Souped-up ---
    #[id = "osc1_pitch"]
    pub osc1_pitch: FloatParam,
    #[id = "osc2_pitch"]
    pub osc2_pitch: FloatParam,
    #[id = "osc1_vol"]
    pub osc1_vol: FloatParam,
    #[id = "osc2_vol"]
    pub osc2_vol: FloatParam,
    #[id = "osc1_pw"]
    pub osc1_pw: FloatParam,
    #[id = "sub_vol"]
    pub sub_vol: FloatParam,
    #[id = "osc_mix_mode"]
    pub osc_mix_mode: EnumParam<OscMixMode>,
    #[id = "sweep_pos"]
    pub sweep_pos: FloatParam,
    #[id = "vcf_taps"]
    pub vcf_taps: EnumParam<VcfTaps>,
    #[id = "vcf_drive"]
    pub vcf_drive: FloatParam,
    #[id = "reso_comp"]
    pub reso_comp: FloatParam,
    #[id = "glide"]
    pub glide: FloatParam,
    #[id = "advanced_env"]
    pub advanced_env: BoolParam,

    // MEG ADSR
    #[id = "meg_attack"]
    pub meg_attack: FloatParam,
    #[id = "meg_decay_adj"]
    pub meg_decay_adj: FloatParam,
    #[id = "meg_sustain"]
    pub meg_sustain: FloatParam,
    #[id = "meg_release"]
    pub meg_release: FloatParam,

    // VEG ADSR
    #[id = "veg_attack"]
    pub veg_attack: FloatParam,
    #[id = "veg_decay_adj"]
    pub veg_decay_adj: FloatParam,
    #[id = "veg_sustain"]
    pub veg_sustain: FloatParam,
    #[id = "veg_release"]
    pub veg_release: FloatParam,

    // VCA Env Mode
    #[id = "vca_env_mode"]
    pub vca_env_mode: EnumParam<VcaEnvMode>,

    // Analog
    #[id = "comp_age"]
    pub comp_age: IntParam,
    #[id = "comp_drift"]
    pub comp_drift: FloatParam,
    #[id = "recalibration_scale"]
    pub recalibration_scale: FloatParam,
    /// FUN-only filter brightness: scales each tier's calibrated corner.
    #[id = "vcf_brightness"]
    pub vcf_brightness: FloatParam,

    #[id = "tolerance"]
    pub tolerance: EnumParam<CompTolerance>,
    #[id = "thermal_noise"]
    pub thermal_noise: IntParam,

    #[id = "comp_seed"]
    pub comp_seed: IntParam,

    // Global WARMCLIPPER output stage; intentionally active in both topologies.
    #[id = "clipper_bypass"]
    pub clipper_bypass: BoolParam,
    #[id = "clipper_os"]
    pub clipper_os: EnumParam<ClipperOversampling>,
    #[id = "clipper_drive"]
    pub clipper_drive: FloatParam,
    #[id = "clipper_threshold"]
    pub clipper_threshold: FloatParam,
    #[id = "clipper_bass"]
    pub clipper_bass: FloatParam,
    #[id = "clipper_tone"]
    pub clipper_tone: FloatParam,
    #[id = "clipper_asym"]
    pub clipper_asym: BoolParam,
    /// POLARITY: `true` (−) has the clipper play the voice inverted.
    #[id = "clipper_invert"]
    pub clipper_invert: BoolParam,
    #[id = "clipper_mix"]
    pub clipper_mix: FloatParam,
    #[id = "clipper_in_gain"]
    pub clipper_in_gain: FloatParam,
    #[id = "clipper_out_gain"]
    pub clipper_out_gain: FloatParam,
    #[id = "clipper_gain_link"]
    pub clipper_gain_link: BoolParam,
    #[id = "clipper_tilt"]
    pub clipper_tilt: FloatParam,
    #[id = "clipper_dynamics"]
    pub clipper_dynamics: FloatParam,
    // Sequencer pattern persistence
    #[persist = "pattern"]
    pub pattern: std::sync::RwLock<SequencerPattern>,
    /// Settings of the last CALIBRATE; written by the editor, read by the
    /// audio thread with `try_read`.
    #[persist = "vco_trim"]
    pub vco_trim: std::sync::RwLock<VcoTrim>,
    /// Audio thread to editor: a VCO trim is still being computed.
    pub vco_trim_busy: std::sync::atomic::AtomicBool,
}

impl Plugin303Params {
    /// OCTAVE and TRANSPOSE in semitones: the shift of every played note, in
    /// the voice and in the sequencer's MIDI out.
    pub fn transpose_semitones(&self) -> i32 {
        (self.octave.value() * 12.0 + self.transpose.value()).round() as i32
    }

    pub fn is_param_active(&self, param_id: &str) -> bool {
        match self.topology.value() {
            CircuitTopology::Accurate => match param_id {
                "osc1_pitch"
                | "osc2_pitch"
                | "osc1_vol"
                | "osc2_vol"
                | "osc1_pw"
                | "sub_vol"
                | "osc_mix_mode"
                | "sweep_pos"
                | "vcf_taps"
                | "vcf_drive"
                | "advanced_env"
                | "meg_attack"
                | "meg_decay_adj"
                | "meg_sustain"
                | "meg_release"
                | "veg_attack"
                | "veg_decay_adj"
                | "veg_sustain"
                | "veg_release"
                | "vca_env_mode"
                | "reso_comp"
                | "comp_age"
                | "comp_drift"
                | "recalibration_scale"
                | "vcf_brightness"
                | "tolerance"
                | "thermal_noise"
                | "comp_seed" => false,
                _ => true,
            },
            CircuitTopology::Fun => match param_id {
                "waveform" => false,
                "osc1_pw" => matches!(self.tier.value(), Tier::Draft | Tier::Low),
                _ => true,
            },
        }
    }
}

/// QA capture states that drive parameter defaults. The string contract is
/// shared with `scripts/capture_standalone_gui.sh`, which sets
/// `VIBE303_QA_STATE`. The state names are also hand-listed in `tools/gui_render`
/// (`STATES`), `scripts/crop_gui_sections.py`, and `tests/test_crop_gui_sections.py`.
/// All five places (including `QaState::parse`) must stay in sync.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum QaState {
    Accurate,
    Advanced,
    ClipperOff,
    Generator,
    Knobs,
    KnobExtremes,
    Len12,
    QualityBest,
    QualityHigh,
    QualityLow,
    Running,
    RunningNote,
}

impl QaState {
    /// `None` for an unknown name.
    pub(crate) fn parse(var: &str) -> Option<Self> {
        Some(match var {
            "accurate" => Self::Accurate,
            "advanced" => Self::Advanced,
            "clipper_off" => Self::ClipperOff,
            "generator" => Self::Generator,
            "knobs" => Self::Knobs,
            "knob_extremes" => Self::KnobExtremes,
            "len12" => Self::Len12,
            "quality_best" => Self::QualityBest,
            "quality_high" => Self::QualityHigh,
            "quality_low" => Self::QualityLow,
            "running" => Self::Running,
            "running_note" => Self::RunningNote,
            _ => return None,
        })
    }

    /// The state named by `VIBE303_QA_STATE`; `None` if unset or unknown.
    pub(crate) fn from_env() -> Option<Self> {
        std::env::var("VIBE303_QA_STATE")
            .ok()
            .as_deref()
            .and_then(Self::parse)
    }

    /// States that start the sequencer. The playhead is pinned in exactly
    /// these (`qa_playhead_pin`), so the two cannot drift.
    pub(crate) fn runs_sequencer(self) -> bool {
        matches!(self, Self::Running | Self::RunningNote)
    }
}

/// Text of a 0..=1 amount: "50%". Typed host input "50" or "50%" parses back.
fn percent(param: FloatParam) -> FloatParam {
    param
        .with_unit("%")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

impl Default for Plugin303Params {
    fn default() -> Self {
        // `QaState::from_env` is the one read of VIBE303_QA_STATE for the
        // defaults below; they match on the enum, never on a bare string.
        let qa_state = QaState::from_env();

        let default_topology = if qa_state == Some(QaState::Accurate) {
            CircuitTopology::Accurate
        } else {
            CircuitTopology::Fun
        };

        let default_seq_run = qa_state.is_some_and(QaState::runs_sequencer);

        // QA capture state only: `advanced` starts with the ADV ENV tier
        // engaged so the MEG/VEG ADSR banks render enabled for screenshots.
        // Shipped default stays false.
        let default_advanced_env = qa_state == Some(QaState::Advanced);

        // QA capture state only: `knobs` starts with one bipolar knob off its
        // centre detent, one unipolar knob off its default and BRIGHT off its
        // neutral 100%, so the arc's origin (round-13 issue 1, round-23 #4) is
        // verifiable in a screenshot. `knob_extremes` puts the knobs with the
        // longest readouts at a limit. Shipped defaults stay 0.0 ct / 0.5 /
        // 100%.
        let qa_knobs = qa_state == Some(QaState::Knobs);
        let qa_knob_extremes = qa_state == Some(QaState::KnobExtremes);
        let default_vcf_brightness = if qa_knob_extremes {
            1.5
        } else if qa_knobs {
            0.75
        } else {
            1.0
        };
        let default_tuning = if qa_knob_extremes {
            -100.0
        } else if qa_knobs {
            25.0
        } else {
            0.0
        };
        let (default_octave, default_transpose) = if qa_knob_extremes {
            (-2.0, -12.0)
        } else {
            (0.0, 0.0)
        };
        let default_cutoff = if qa_knobs { 0.75 } else { 0.5 };

        let (default_osc1_pitch, default_osc2_pitch) = if qa_knob_extremes {
            (-24.0, 24.0)
        } else {
            (0.0, 0.0)
        };

        let (default_clipper_in_gain, default_clipper_out_gain, default_clipper_tilt) =
            if qa_knob_extremes {
                (-18.0, 18.0, -6.0)
            } else {
                (0.0, 0.0, 0.0)
            };

        // QA capture state only: `len12` ends the loop at step 12, so steps
        // 13-16 render as steps past LEN (round-23 #3).
        let default_seq_length = if qa_state == Some(QaState::Len12) {
            12
        } else {
            16
        };

        let default_clipper_bypass = qa_state == Some(QaState::ClipperOff);
        let default_tier = match qa_state {
            Some(QaState::QualityLow) => Tier::Low,
            Some(QaState::QualityHigh) => Tier::High,
            Some(QaState::QualityBest) => Tier::Best,
            _ => Tier::Draft,
        };

        Self {
            tier: EnumParam::new("Tier", default_tier),
            topology: EnumParam::new("Circuit Topology", default_topology),

            tuning: FloatParam::new(
                "Tuning",
                default_tuning,
                FloatRange::Linear {
                    min: -100.0,
                    max: 100.0,
                },
            )
            .with_unit(" ct")
            .with_value_to_string(Arc::new(crate::value_text::signed)),

            octave: FloatParam::new(
                "Octave",
                default_octave,
                FloatRange::Linear {
                    min: -2.0,
                    max: 2.0,
                },
            )
            .with_step_size(1.0)
            .with_unit(" oct")
            .with_value_to_string(Arc::new(crate::value_text::signed_int)),

            transpose: FloatParam::new(
                "Transpose",
                default_transpose,
                FloatRange::Linear {
                    min: -12.0,
                    max: 12.0,
                },
            )
            .with_step_size(1.0)
            .with_unit(" st")
            .with_value_to_string(Arc::new(crate::value_text::signed_int)),

            cutoff: percent(FloatParam::new(
                "Cutoff",
                default_cutoff,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            resonance: percent(FloatParam::new(
                "Resonance",
                0.5,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            env_mod: percent(FloatParam::new(
                "Env Mod",
                0.5,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            decay: FloatParam::new("Decay", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(Arc::new(|v| {
                    crate::value_text::ms_or_s(crate::dsp::voice::decay_ms(v))
                })),

            accent: percent(FloatParam::new(
                "Accent",
                0.5,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            waveform: EnumParam::new("Waveform", OscWave::Saw),

            volume: FloatParam::new(
                "Volume",
                0.0,
                FloatRange::SymmetricalSkewed {
                    min: -90.0,
                    max: 6.0,
                    factor: FloatRange::skew_factor(-2.0),
                    center: 0.0,
                },
            )
            .with_unit(" dB")
            .with_value_to_string(Arc::new(crate::value_text::signed)),

            seq_run: BoolParam::new("Seq Run", default_seq_run),
            seq_sync: BoolParam::new("Seq Sync", true),

            seq_tempo: FloatParam::new(
                "Seq Tempo",
                120.0,
                FloatRange::Linear {
                    min: 40.0,
                    max: 300.0,
                },
            )
            .with_unit(" BPM"),

            seq_length: IntParam::new(
                "Seq Length",
                default_seq_length,
                IntRange::Linear { min: 1, max: 16 },
            ),

            seq_mode: EnumParam::new("Seq Mode", SequencerMode::DirectGrid),
            seq_timebase: EnumParam::new("Seq Timebase", Timebase::Straight),
            seq_jitter: BoolParam::new("Seq Jitter", false),
            midi_out: BoolParam::new("MIDI Out", false),
            midi_out_channel: IntParam::new("MIDI Out Ch", 1, IntRange::Linear { min: 1, max: 16 }),
            synth_bypass: BoolParam::new("Synth Bypass", false),

            osc1_pitch: FloatParam::new(
                "Osc 1 Pitch",
                default_osc1_pitch,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" st")
            .with_value_to_string(Arc::new(crate::value_text::signed)),

            osc2_pitch: FloatParam::new(
                "Osc 2 Pitch",
                default_osc2_pitch,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" st")
            .with_value_to_string(Arc::new(crate::value_text::signed)),

            osc1_vol: percent(FloatParam::new(
                "Osc 1 Volume",
                1.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            osc2_vol: percent(FloatParam::new(
                "Osc 2 Volume",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            osc1_pw: percent(FloatParam::new(
                "Osc 1 PW",
                0.5,
                FloatRange::Linear { min: 0.1, max: 0.9 },
            )),

            sub_vol: percent(FloatParam::new(
                "Sub Vol",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            osc_mix_mode: EnumParam::new("Osc Mix Mode", OscMixMode::Sum),

            sweep_pos: percent(FloatParam::new(
                "Sweep Morph",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            vcf_taps: EnumParam::new("VCF Taps", VcfTaps::FourPole),

            vcf_drive: FloatParam::new(
                "VCF Drive",
                0.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 24.0,
                },
            )
            .with_unit(" dB")
            .with_value_to_string(Arc::new(|v| format!("{v:.1}"))),

            reso_comp: percent(FloatParam::new(
                "Reso Gain Comp",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            glide: percent(FloatParam::new(
                "Glide",
                0.4,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            advanced_env: BoolParam::new("Advanced Env", default_advanced_env),

            meg_attack: FloatParam::new(
                "MEG Attack",
                3.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 1000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" ms"),

            meg_decay_adj: FloatParam::new(
                "MEG Decay Adj",
                200.0,
                FloatRange::Skewed {
                    min: 10.0,
                    max: 3000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" ms"),

            meg_sustain: FloatParam::new(
                "MEG Sustain",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            ),

            meg_release: FloatParam::new(
                "MEG Release",
                200.0,
                FloatRange::Skewed {
                    min: 10.0,
                    max: 3000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" ms"),

            veg_attack: FloatParam::new(
                "VEG Attack",
                3.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 1000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" ms"),

            veg_decay_adj: FloatParam::new(
                "VEG Decay Adj",
                200.0,
                FloatRange::Skewed {
                    min: 10.0,
                    max: 3000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" ms"),

            veg_sustain: FloatParam::new(
                "VEG Sustain",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            ),

            veg_release: FloatParam::new(
                "VEG Release",
                200.0,
                FloatRange::Skewed {
                    min: 10.0,
                    max: 3000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" ms"),

            vca_env_mode: EnumParam::new("VCA Env Mode", VcaEnvMode::Envelope),

            comp_age: IntParam::new(
                "Comp Age",
                0,
                IntRange::Linear {
                    min: (0),
                    max: (100),
                },
            )
            .with_value_to_string(std::sync::Arc::new(|v| format!("{v} yrs"))),

            comp_drift: percent(FloatParam::new(
                "Comp Drift",
                0.1,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            recalibration_scale: percent(FloatParam::new(
                "Recalibration Scale",
                1.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            vcf_brightness: percent(FloatParam::new(
                "VCF Brightness",
                default_vcf_brightness,
                FloatRange::Linear { min: 0.5, max: 1.5 },
            )),

            tolerance: EnumParam::new("Tolerance", CompTolerance::Zero),

            thermal_noise: IntParam::new("Thermal Noise", 0, IntRange::Linear { min: 0, max: 100 })
                .with_value_to_string(std::sync::Arc::new(|v| {
                    if v == 0 {
                        "Off".to_string()
                    } else {
                        format!("{:.1}°C", crate::dsp::voice::ambient_temp_c(v))
                    }
                })),

            comp_seed: IntParam::new(
                "Component Seed",
                1337,
                IntRange::Linear {
                    min: 0,
                    max: 999_999,
                },
            ),

            clipper_bypass: BoolParam::new("Clipper Bypass", default_clipper_bypass),
            clipper_os: EnumParam::new("Clipper OS", ClipperOversampling::X2),
            clipper_drive: percent(FloatParam::new(
                "Clipper Drive",
                0.5,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),
            clipper_threshold: percent(FloatParam::new(
                "Clipper Threshold",
                0.5,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),
            clipper_bass: percent(FloatParam::new(
                "Clipper Bass",
                0.5,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),
            clipper_tone: percent(FloatParam::new(
                "Clipper Tone",
                0.5,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),
            clipper_asym: BoolParam::new("Clipper Asym", false),
            clipper_invert: BoolParam::new("Clipper Polarity", false)
                .with_value_to_string(Arc::new(|inv| if inv { "−" } else { "+" }.to_string()))
                .with_string_to_value(Arc::new(|s| match s.trim() {
                    "+" => Some(false),
                    "−" | "-" => Some(true),
                    _ => None,
                })),
            clipper_mix: percent(FloatParam::new(
                "Clipper Mix",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),
            clipper_in_gain: FloatParam::new(
                "Clipper In",
                default_clipper_in_gain,
                FloatRange::Linear {
                    min: -18.0,
                    max: 18.0,
                },
            )
            .with_unit(" dB")
            .with_value_to_string(Arc::new(crate::value_text::signed)),
            clipper_out_gain: FloatParam::new(
                "Clipper Out",
                default_clipper_out_gain,
                FloatRange::Linear {
                    min: -18.0,
                    max: 18.0,
                },
            )
            .with_unit(" dB")
            .with_value_to_string(Arc::new(crate::value_text::signed)),
            clipper_gain_link: BoolParam::new("Clipper Gain Link", true),
            clipper_tilt: FloatParam::new(
                "Clipper Tilt",
                default_clipper_tilt,
                FloatRange::Linear {
                    min: -6.0,
                    max: 6.0,
                },
            )
            .with_unit(" dB")
            .with_value_to_string(Arc::new(crate::value_text::signed)),
            clipper_dynamics: percent(FloatParam::new(
                "Clipper Dynamics",
                0.0,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )),

            pattern: std::sync::RwLock::new({
                let mut p = SequencerPattern::default();
                // QA capture state only: `running_note` runs the sequencer
                // with every step set to NOTE. `qa_playhead_pin` fixes the
                // playhead at step 3, a REST in the default pattern, so the
                // default pattern leaves the playhead frame on an empty cell
                // and round-19 issue 9 — does the playhead frame read on a
                // bright step? — cannot be checked from a capture. Shipped
                // default is unchanged.
                if qa_state == Some(QaState::RunningNote) {
                    for step in p.steps.iter_mut() {
                        step.gate = StepGate::Note;
                    }
                }
                p
            }),
            vco_trim: std::sync::RwLock::new(VcoTrim::NEUTRAL),
            vco_trim_busy: std::sync::atomic::AtomicBool::new(false),
        }
    }
}
