//! A knob drag moves a stepped parameter (OCTAVE, TRANSPOSE) however slowly
//! the pointer travels.

mod gui_common;

use gui_common::Rig;
use nih_plug::prelude::{GuiContext, Param, ParamPtr, ParamSetter, PluginApi, PluginState};
use nih_plug_egui::egui::{vec2, Ui};
use plugin303::gui::theme;
use plugin303::gui::widgets::knob::Knob303;
use plugin303::params::Plugin303Params;
use std::sync::Mutex;

/// Keeps the last normalized value the editor sets. The parameter itself does
/// not move, as in a host that applies the change after the frame: a stepped
/// parameter reads back its old step until a set crosses half a step.
#[derive(Default)]
struct LastSet(Mutex<Option<f32>>);

impl GuiContext for LastSet {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Standalone
    }
    fn request_resize(&self) -> bool {
        false
    }
    unsafe fn raw_begin_set_parameter(&self, _param: ParamPtr) {}
    unsafe fn raw_set_parameter_normalized(&self, _param: ParamPtr, normalized: f32) {
        *self.0.lock().unwrap() = Some(normalized);
    }
    unsafe fn raw_end_set_parameter(&self, _param: ParamPtr) {}
    fn get_state(&self) -> PluginState {
        unimplemented!("state query not exercised by knob tests")
    }
    fn set_state(&self, _state: PluginState) {}
}

/// Press `param`'s knob and drag it up `travel` points in 2-point moves, each
/// less than half a TRANSPOSE step (4.2 pt) or an OCTAVE step (25 pt).
/// Returns the value the knob last set, as the parameter shows it.
fn drag_up<P>(param: &P, travel: f32) -> String
where
    P: Param,
    for<'a> Knob303<'a, P>: nih_plug_egui::egui::Widget,
{
    let host = LastSet::default();
    let setter = ParamSetter::new(&host);
    let mut add = |ui: &mut Ui| {
        ui.add(Knob303::new(
            param,
            &setter,
            "KNOB",
            theme::KNOB_RADIUS_LARGE,
        ));
    };
    let mut rig = Rig::new(vec2(120.0, 120.0));
    rig.shapes(&mut add);
    let knob = rig
        .widgets()
        .into_iter()
        .find(|w| w.sense.senses_drag())
        .expect("the knob senses a drag")
        .rect
        .center();

    rig.press(knob, &mut add);
    let mut dy = 0.0;
    while dy < travel {
        dy += 2.0;
        rig.shapes_at(Some(knob - vec2(0.0, dy)), &mut add);
    }
    let last = host.0.lock().unwrap().expect("the drag set the parameter");
    param.normalized_value_to_string(last, true)
}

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
