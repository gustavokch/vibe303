---
title: "OCTAVE/TRANSPOSE clamp to FUN's note range and are IntParams"
author: Gustavo
date: 2026-12-17
branch: feat/transpose-osc-mixer
id: l-be855a5c
scope: repo
status: active
src: agent
touches:
  - README.md
  - plugin303/src/dsp/voice.rs
  - plugin303/src/gui/panels/top_controls.rs
  - plugin303/src/gui/widgets/knob.rs
  - plugin303/src/lib.rs
  - plugin303/src/params.rs
  - plugin303/src/value_text.rs
  - plugin303/tests/gui_knob_drag.rs
  - plugin303/tests/live_tweak_pitch.rs
---

## Decided
- The transposed note (`current_pitch_st + transpose_st`) clamps to MIDI 0..108 (`FUN_NOTE_MIN`/`FUN_NOTE_MAX` in plugin303/src/dsp/voice.rs) before PITCH1, TUNING and drift are added, in both topologies. ACCURATE's 24..72 clamp still applies before the shift. MIDI out keeps its own 0..127 clamp.
- OCTAVE and TRANSPOSE are `IntParam`s, so hosts see them stepped. `Knob303` implements `Widget` for any `P::Plain: PartialOrd + Default`.

## Tried and ruled out
- Leaving the shift unclamped, as TUNING is. Note 108 with PITCH1 +24 and +36 st asks for 134 kHz. `BlepOsc::tick` subtracts one cycle per sample, so past the sample rate the phase ran away (1 s peaks of 759 on Draft and 18239 on Low). The circuit VCO's LUT stops at C8, so High and Best held about 4 kHz while Draft kept rising.

## Watch out
- A stepped parameter snaps on every set. A knob that adds each frame's delta to the parameter's value never moves it on a slow drag. `Knob303` keeps the unsnapped drag position in egui temp memory for the whole gesture (plugin303/tests/gui_knob_drag.rs).
- nih-plug's `FloatParam::step_count()` is always `None`. A `FloatParam` with a step size still looks continuous to VST3 and CLAP hosts.
