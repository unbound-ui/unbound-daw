pub mod meters;
pub mod tracks;
pub mod transport;
pub mod whitebox;

use unbound_app::prelude::{Dim, DividerDesc, RawNodeDesc, ui_key};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::theme::Token;

use crate::app::DawAppState;
use crate::bridge::SynthParamKey;

const fn daw_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_SHELL_ROOT: u64 = daw_key("daw_shell_root");
pub const KEY_TRANSPORT_BAR: u64 = daw_key("daw_transport_bar");
pub const KEY_PLAY_BTN: u64 = daw_key("daw_play_btn");
pub const KEY_STOP_BTN: u64 = daw_key("daw_stop_btn");
pub const KEY_LOOP_BTN: u64 = daw_key("daw_loop_btn");
pub const KEY_BPM_DOWN_BTN: u64 = daw_key("daw_bpm_down_btn");
pub const KEY_BPM_UP_BTN: u64 = daw_key("daw_bpm_up_btn");
pub const KEY_UNDO_BTN: u64 = daw_key("daw_undo_btn");
pub const KEY_REDO_BTN: u64 = daw_key("daw_redo_btn");
pub const KEY_EXPORT_BTN: u64 = daw_key("daw_export_btn");
pub const KEY_THEME_SEGMENTED: u64 = daw_key("daw_theme_segmented");

pub const KEY_WORKSPACE_ROW: u64 = daw_key("daw_workspace_row");
pub const KEY_TRACKS_CARD: u64 = daw_key("daw_tracks_card");
pub const KEY_PATTERN_CANVAS: u64 = daw_key("daw_pattern_canvas");
pub const KEY_WHITEBOX_CARD: u64 = daw_key("daw_whitebox_card");
pub const KEY_METERS_CARD: u64 = daw_key("daw_meters_card");
pub const KEY_METERS_CANVAS: u64 = daw_key("daw_meters_canvas");
pub const KEY_STATUS_BAR: u64 = daw_key("daw_status_bar");

pub const KEY_SYNTH_CUTOFF: u64 = daw_key("daw_synth_cutoff");
pub const KEY_SYNTH_RESONANCE: u64 = daw_key("daw_synth_resonance");
pub const KEY_SYNTH_ATTACK: u64 = daw_key("daw_synth_attack");
pub const KEY_SYNTH_DECAY: u64 = daw_key("daw_synth_decay");
pub const KEY_SYNTH_SUSTAIN: u64 = daw_key("daw_synth_sustain");
pub const KEY_SYNTH_RELEASE: u64 = daw_key("daw_synth_release");

#[derive(Debug, Clone, PartialEq)]
pub enum DawAction {
    TogglePlay,
    Stop,
    ToggleLoop,
    AdjustBpmMilli(i32),
    Undo,
    Redo,
    ExportWav,
    SetThemeIndex(usize),
    SelectTrack(usize),
    ToggleTrackMute(usize),
    ToggleTrackSolo(usize),
    SetSynthParam { key: SynthParamKey, value: f32 },
}

pub fn build_daw_shell(state: &DawAppState, view: &mut ViewBuilder<'_>) {
    let root_desc = RawNodeDesc::container()
        .fill(Token::SURFACE.raw())
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(8.0)
        .padding(Edges::all(8.0));
    view.container(KEY_SHELL_ROOT, root_desc, |root| {
        transport::build_title_and_transport(state, root);
        root.divider(ui_key!("daw_div_top"), DividerDesc::rule());

        let workspace_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(8.0);
        root.container(KEY_WORKSPACE_ROW, workspace_desc, |row| {
            tracks::build_tracks_panel(state, row);
            whitebox::build_whitebox_panel(state, row);
            meters::build_meters_panel(state, row);
        });

        root.divider(ui_key!("daw_div_bottom"), DividerDesc::rule());
        meters::build_status_bar(state, root);
    });
}
