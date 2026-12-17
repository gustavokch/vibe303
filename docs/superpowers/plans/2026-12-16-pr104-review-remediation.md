# PR #104 remediation: OCTAVE/TRANSPOSE knobs and pitch range

**Goal:** Fix the four findings of the PR #104 review: OCTAVE/TRANSPOSE cannot be dragged at normal speed, transposed pitch runs past what the oscillators can play, hosts see the two knobs as continuous, and the README narrows the topology note range to the sequencer.

**Architecture:** `Knob303` keeps its own unsnapped drag position for the whole gesture. `Voice::update_pitch` clamps the transposed note to FUN's range (MIDI 0..108, the circuit VCO's LUT span) before PITCH1/TUNING/drift, so the oscillator frequency ceiling is the one the branch started from. OCTAVE/TRANSPOSE become `IntParam`s, and `Knob303` draws any parameter whose plain type is ordered and has a zero. README wording only for the last finding.

**Tech Stack:** Rust (`plugin303`, nih-plug, egui 0.31), `cargo test -p plugin303`.

**Spec reference:** PR #104 review comment, https://github.com/gustavokch/vibe303/pull/104#issuecomment-7791528454

## Task 1: Knob drag accumulates across the gesture

**Target files:** Modify `plugin303/src/gui/widgets/knob.rs`. Create `plugin303/tests/gui_knob_drag.rs`.

**Consumes / Produces:** consumes `Knob303::new`, `gui_common::Rig::{press, shapes_at, widgets}`. Produces no new API.

- Step 1: Write the failing test `plugin303/tests/gui_knob_drag.rs`. A `GuiContext` that records the last normalized value and leaves the parameter unchanged (like a host applying the change after the frame). The `drag_up` helper presses the knob and drags it up in 2 pt moves:

  ```rust
  #[test]
  fn slow_drag_steps_octave_and_transpose() {
      let params = Plugin303Params::default();
      // 60 pt at 0.005 per point: +0.3 of the range, past OCTAVE's +1 at +0.25.
      assert_eq!(drag_up(&params.octave, 60.0), "+1 oct");
      // 30 pt: +0.15 of the range, +3.6 st.
      let transpose = drag_up(&params.transpose, 30.0);
      assert!(
          transpose == "+3 st" || transpose == "+4 st",
          "TRANSPOSE after 30 pt: {transpose}"
      );
  }
  ```

- Step 2: `cargo test -p plugin303 --test gui_knob_drag`. Expect a FAIL with `left: "+0 oct"`.
- Step 3: In `Knob303::ui`, store the normalized value in egui temp memory (`response.id.with("drag")`) on `drag_started`. On each `dragged` frame, add the delta to that stored value, clamp it to 0..1, store it, and set it. Remove it on `drag_stopped`.
- Step 4: `cargo test -p plugin303 --test gui_knob_drag --test gui_layout_test --test gui_tooltips`. Expect PASS.
- Step 5: `git add plugin303/src/gui/widgets/knob.rs plugin303/tests/gui_knob_drag.rs && git commit -m "fix(gui): let a slow drag step OCTAVE and TRANSPOSE"`

## Task 2: Transposed notes stop at FUN's note range

**Target files:** Modify `plugin303/src/dsp/voice.rs`. Test `plugin303/tests/live_tweak_pitch.rs`.

**Consumes / Produces:** consumes `Voice::{update_params, set_transpose}` and `Vco303::warm_cache_nominal`. Produces the private constants `FUN_NOTE_MIN` and `FUN_NOTE_MAX` (0.0, 108.0), shared by the FUN note clamp in `update_params` and by `update_pitch`.

- Step 1: Write the failing test in `live_tweak_pitch.rs`. `render_transposed(tier, note, st)` builds a FUN voice with PITCH1 at +24 st, the VCO LUT cache warm, and OCTAVE/TRANSPOSE at `st`, then renders 0.5 s:

  ```rust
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
  ```

- Step 2: `cargo test -p plugin303 --test live_tweak_pitch`. Expect a FAIL on Draft (its phase runs away at 134 kHz).
- Step 3: In `update_pitch`, compute `note_st = (current_pitch_st + transpose_st).clamp(FUN_NOTE_MIN, FUN_NOTE_MAX)`. Use it for both VCOs in place of `current_pitch_st`, and keep TUNING as its own term. Switch the FUN clamp in `update_params` to the same constants.
- Step 4: `cargo test -p plugin303 --test live_tweak_pitch --test osc_mixer --test vco_pitch --test topology`. Expect PASS.
- Step 5: `git add plugin303/src/dsp/voice.rs plugin303/tests/live_tweak_pitch.rs && git commit -m "fix(dsp): stop OCTAVE and TRANSPOSE at the FUN note range"`

## Task 3: OCTAVE and TRANSPOSE are IntParams

**Target files:** Modify `plugin303/src/params.rs`, `plugin303/src/value_text.rs`, `plugin303/src/lib.rs`, `plugin303/src/gui/widgets/knob.rs`. Test `plugin303/tests/params_tier.rs` and `plugin303/tests/osc_mixer.rs`.

**Consumes / Produces:** `Plugin303Params::{octave, transpose}: IntParam`. `value_text::signed_int(i32)`. `Knob303` implements `Widget` for every `P: Param` with `P::Plain: PartialOrd + Default`, and `Knob303::neutral` takes `P::Plain`. `filter_state` inserts `ParamValue::I32(0)` for both.

- Step 1: Write the failing test in `params_tier.rs`:

  ```rust
  /// Hosts see OCTAVE and TRANSPOSE as stepped (VST3 step count, CLAP stepped
  /// flag), so automation moves them a whole step at a time.
  #[test]
  fn octave_and_transpose_are_stepped_for_hosts() {
      let params = Plugin303Params::default();
      assert_eq!(params.octave.step_count(), Some(4));
      assert_eq!(params.transpose.step_count(), Some(24));
  }
  ```

  In `osc_mixer.rs`, assert `ParamValue::I32(0)` for the migrated `octave`/`transpose`. Save `transpose` as `ParamValue::I32(5)` in `mixer_sessions_load_unchanged`.
- Step 2: `cargo test -p plugin303 --test params_tier --test osc_mixer`. Expect a FAIL (`step_count` is `None`, and the migration inserts `F32`).
- Step 3: Declare both as `IntParam` (`IntRange::Linear` −2..2 and −12..12, units ` oct`/` st`, `signed_int` text). Make `transpose_semitones` `octave * 12 + transpose`, have `filter_state` insert `I32(0)`, and change `signed_int` to take `i32`. Generalise the `Knob303` `Widget` impl. `neutral` stores the normalized value, and the bipolar check compares against `P::Plain::default()`.
- Step 4: `cargo test -p plugin303 --test params_tier --test osc_mixer --test midi_out --test gui_knob_drag --test gui_layout_test --test gui_tooltips`. Expect PASS.
- Step 5: `git add plugin303/src/params.rs plugin303/src/value_text.rs plugin303/src/lib.rs plugin303/src/gui/widgets/knob.rs plugin303/tests/params_tier.rs plugin303/tests/osc_mixer.rs && git commit -m "fix(params): make OCTAVE and TRANSPOSE stepped for hosts"`

## Task 4: README note range

**Target files:** Modify `README.md`.

**Consumes / Produces:** none.

- Step 1: No behavioural test applies (docs only).
- Step 2: Accurate: "notes limited to MIDI 24 to 72 before OCTAVE and TRANSPOSE". Fun: "widens the note range to MIDI 0 to 108". Pitch bullet: the synth stops at MIDI 0 and 108 (C8), and the sequencer's MIDI out at 0 and 127.
- Step 3: Re-read the edited lines.
- Step 4: `git add README.md && git commit -m "docs(readme): state the note range for MIDI input too"`

## Verification

Full gate, run once after all tasks: `cargo test -p plugin303 --no-fail-fast`, plus `cargo clippy -p plugin303 --all-targets` and `cargo fmt --check`. Then push `feat/transpose-osc-mixer`.
