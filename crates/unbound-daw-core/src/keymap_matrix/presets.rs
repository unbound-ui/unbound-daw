use std::collections::BTreeMap;

use crate::keymap_matrix::types::{
    MatrixBindingEntry, MatrixCommandId, MatrixKeyChord, MatrixKeyCode, MatrixModifiers,
    MatrixPresetId, MatrixScope,
};

fn bind(
    map: &mut BTreeMap<MatrixCommandId, MatrixBindingEntry>,
    command: MatrixCommandId,
    scope: MatrixScope,
    chord: MatrixKeyChord,
) {
    map.insert(
        command,
        MatrixBindingEntry {
            command,
            scope,
            chord: Some(chord),
        },
    );
}

pub fn build_preset_matrix(
    preset: MatrixPresetId,
) -> BTreeMap<MatrixCommandId, MatrixBindingEntry> {
    let mut map = build_standard_preset();
    match preset {
        MatrixPresetId::Standard => {}
        MatrixPresetId::AbletonStyle => apply_ableton_style_overrides(&mut map),
        MatrixPresetId::LogicStyle => apply_logic_style_overrides(&mut map),
        MatrixPresetId::ProToolsStyle => apply_pro_tools_style_overrides(&mut map),
    }
    map
}

fn build_standard_preset() -> BTreeMap<MatrixCommandId, MatrixBindingEntry> {
    let mut map = BTreeMap::new();

    bind(
        &mut map,
        MatrixCommandId::Undo,
        MatrixScope::Global,
        MatrixKeyChord::new(MatrixKeyCode::KeyZ, MatrixModifiers::PRIMARY),
    );
    bind(
        &mut map,
        MatrixCommandId::Redo,
        MatrixScope::Global,
        MatrixKeyChord::new(MatrixKeyCode::KeyZ, MatrixModifiers::PRIMARY_SHIFT),
    );
    bind(
        &mut map,
        MatrixCommandId::OpenCommandPalette,
        MatrixScope::Global,
        MatrixKeyChord::new(MatrixKeyCode::KeyK, MatrixModifiers::PRIMARY),
    );
    bind(
        &mut map,
        MatrixCommandId::OpenShortcutCheatsheet,
        MatrixScope::Global,
        MatrixKeyChord::bare(MatrixKeyCode::F1),
    );
    bind(
        &mut map,
        MatrixCommandId::OpenProject,
        MatrixScope::Global,
        MatrixKeyChord::new(MatrixKeyCode::KeyO, MatrixModifiers::PRIMARY),
    );
    bind(
        &mut map,
        MatrixCommandId::SaveProject,
        MatrixScope::Global,
        MatrixKeyChord::new(MatrixKeyCode::KeyS, MatrixModifiers::PRIMARY),
    );
    bind(
        &mut map,
        MatrixCommandId::ImportMidi,
        MatrixScope::Global,
        MatrixKeyChord::new(MatrixKeyCode::KeyM, MatrixModifiers::PRIMARY_SHIFT),
    );
    bind(
        &mut map,
        MatrixCommandId::ImportAudio,
        MatrixScope::Global,
        MatrixKeyChord::new(MatrixKeyCode::KeyI, MatrixModifiers::PRIMARY_SHIFT),
    );
    bind(
        &mut map,
        MatrixCommandId::ExportWav,
        MatrixScope::Global,
        MatrixKeyChord::new(MatrixKeyCode::KeyE, MatrixModifiers::PRIMARY_SHIFT),
    );
    bind(
        &mut map,
        MatrixCommandId::RenameSelection,
        MatrixScope::Global,
        MatrixKeyChord::bare(MatrixKeyCode::F2),
    );
    bind(
        &mut map,
        MatrixCommandId::DeleteSelection,
        MatrixScope::Global,
        MatrixKeyChord::bare(MatrixKeyCode::Delete),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleWorkspaceViewMode,
        MatrixScope::Global,
        MatrixKeyChord::new(MatrixKeyCode::Backquote, MatrixModifiers::PRIMARY),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleMetronome,
        MatrixScope::Global,
        MatrixKeyChord::new(MatrixKeyCode::KeyC, MatrixModifiers::PRIMARY_SHIFT),
    );

    bind(
        &mut map,
        MatrixCommandId::TogglePlayStop,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::Space),
    );
    bind(
        &mut map,
        MatrixCommandId::StopTransport,
        MatrixScope::Transport,
        MatrixKeyChord::new(MatrixKeyCode::Space, MatrixModifiers::SHIFT),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleRecord,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::KeyR),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleLoop,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::KeyL),
    );
    bind(
        &mut map,
        MatrixCommandId::ReturnToZero,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::Home),
    );
    bind(
        &mut map,
        MatrixCommandId::TapTempo,
        MatrixScope::Transport,
        MatrixKeyChord::new(MatrixKeyCode::KeyT, MatrixModifiers::ALT),
    );
    bind(
        &mut map,
        MatrixCommandId::JumpPreviousMarker,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::Comma),
    );
    bind(
        &mut map,
        MatrixCommandId::JumpNextMarker,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::Period),
    );
    bind(
        &mut map,
        MatrixCommandId::TogglePreRoll,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::NumpadMultiply),
    );

    bind(
        &mut map,
        MatrixCommandId::FocusBrowserSearch,
        MatrixScope::Browser,
        MatrixKeyChord::new(MatrixKeyCode::KeyF, MatrixModifiers::PRIMARY),
    );
    bind(
        &mut map,
        MatrixCommandId::PreviewSelectedAsset,
        MatrixScope::Browser,
        MatrixKeyChord::bare(MatrixKeyCode::Space),
    );
    bind(
        &mut map,
        MatrixCommandId::InsertSelectedAsset,
        MatrixScope::Browser,
        MatrixKeyChord::new(MatrixKeyCode::Enter, MatrixModifiers::PRIMARY),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleFavoriteAsset,
        MatrixScope::Browser,
        MatrixKeyChord::bare(MatrixKeyCode::KeyF),
    );

    bind(
        &mut map,
        MatrixCommandId::SplitAtPlayhead,
        MatrixScope::Timeline,
        MatrixKeyChord::bare(MatrixKeyCode::KeyS),
    );
    bind(
        &mut map,
        MatrixCommandId::DuplicateSelection,
        MatrixScope::Timeline,
        MatrixKeyChord::new(MatrixKeyCode::KeyD, MatrixModifiers::PRIMARY),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleAutomationOverlay,
        MatrixScope::Timeline,
        MatrixKeyChord::bare(MatrixKeyCode::KeyA),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleAutomationLaneVisibility,
        MatrixScope::Timeline,
        MatrixKeyChord::new(MatrixKeyCode::KeyA, MatrixModifiers::ALT),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleSnapGrid,
        MatrixScope::Timeline,
        MatrixKeyChord::bare(MatrixKeyCode::KeyG),
    );
    bind(
        &mut map,
        MatrixCommandId::QuantizeSelection,
        MatrixScope::Timeline,
        MatrixKeyChord::bare(MatrixKeyCode::KeyQ),
    );
    bind(
        &mut map,
        MatrixCommandId::ZoomInHorizontal,
        MatrixScope::Timeline,
        MatrixKeyChord::bare(MatrixKeyCode::Equal),
    );
    bind(
        &mut map,
        MatrixCommandId::ZoomOutHorizontal,
        MatrixScope::Timeline,
        MatrixKeyChord::bare(MatrixKeyCode::Minus),
    );
    bind(
        &mut map,
        MatrixCommandId::ZoomFitProject,
        MatrixScope::Timeline,
        MatrixKeyChord::new(MatrixKeyCode::Digit0, MatrixModifiers::PRIMARY),
    );
    bind(
        &mut map,
        MatrixCommandId::AddAudioTrack,
        MatrixScope::Timeline,
        MatrixKeyChord::new(MatrixKeyCode::KeyT, MatrixModifiers::PRIMARY_SHIFT),
    );
    bind(
        &mut map,
        MatrixCommandId::AddMidiTrack,
        MatrixScope::Timeline,
        MatrixKeyChord::new(MatrixKeyCode::KeyT, MatrixModifiers::PRIMARY_ALT),
    );
    bind(
        &mut map,
        MatrixCommandId::MuteSelectedClip,
        MatrixScope::Timeline,
        MatrixKeyChord::bare(MatrixKeyCode::KeyM),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleToolSelector,
        MatrixScope::Timeline,
        MatrixKeyChord::bare(MatrixKeyCode::Semicolon),
    );

    bind(
        &mut map,
        MatrixCommandId::QuantizeNotes,
        MatrixScope::PianoRoll,
        MatrixKeyChord::bare(MatrixKeyCode::KeyQ),
    );
    bind(
        &mut map,
        MatrixCommandId::TransposeUpSemitone,
        MatrixScope::PianoRoll,
        MatrixKeyChord::bare(MatrixKeyCode::ArrowUp),
    );
    bind(
        &mut map,
        MatrixCommandId::TransposeDownSemitone,
        MatrixScope::PianoRoll,
        MatrixKeyChord::bare(MatrixKeyCode::ArrowDown),
    );
    bind(
        &mut map,
        MatrixCommandId::TransposeUpOctave,
        MatrixScope::PianoRoll,
        MatrixKeyChord::new(MatrixKeyCode::ArrowUp, MatrixModifiers::SHIFT),
    );
    bind(
        &mut map,
        MatrixCommandId::TransposeDownOctave,
        MatrixScope::PianoRoll,
        MatrixKeyChord::new(MatrixKeyCode::ArrowDown, MatrixModifiers::SHIFT),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleNoteVelocityLane,
        MatrixScope::PianoRoll,
        MatrixKeyChord::bare(MatrixKeyCode::KeyV),
    );
    bind(
        &mut map,
        MatrixCommandId::LegatoSelectedNotes,
        MatrixScope::PianoRoll,
        MatrixKeyChord::new(MatrixKeyCode::KeyL, MatrixModifiers::ALT),
    );

    bind(
        &mut map,
        MatrixCommandId::ToggleTrackMute,
        MatrixScope::Mixer,
        MatrixKeyChord::bare(MatrixKeyCode::KeyM),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleTrackSolo,
        MatrixScope::Mixer,
        MatrixKeyChord::bare(MatrixKeyCode::KeyS),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleTrackRecordArm,
        MatrixScope::Mixer,
        MatrixKeyChord::bare(MatrixKeyCode::KeyR),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleMixerSendView,
        MatrixScope::Mixer,
        MatrixKeyChord::new(MatrixKeyCode::KeyS, MatrixModifiers::PRIMARY_ALT),
    );
    bind(
        &mut map,
        MatrixCommandId::ResetSelectedFader,
        MatrixScope::Mixer,
        MatrixKeyChord::bare(MatrixKeyCode::Backspace),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleControlRoomDim,
        MatrixScope::Mixer,
        MatrixKeyChord::bare(MatrixKeyCode::F8),
    );

    bind(
        &mut map,
        MatrixCommandId::ToggleInspectorPanel,
        MatrixScope::Inspector,
        MatrixKeyChord::bare(MatrixKeyCode::KeyI),
    );
    bind(
        &mut map,
        MatrixCommandId::FocusInspectorName,
        MatrixScope::Inspector,
        MatrixKeyChord::new(MatrixKeyCode::KeyR, MatrixModifiers::ALT),
    );
    bind(
        &mut map,
        MatrixCommandId::ResetInspectorParameter,
        MatrixScope::Inspector,
        MatrixKeyChord::bare(MatrixKeyCode::Backspace),
    );

    bind(
        &mut map,
        MatrixCommandId::ConfirmModalAction,
        MatrixScope::Modal,
        MatrixKeyChord::new(MatrixKeyCode::Enter, MatrixModifiers::PRIMARY),
    );
    bind(
        &mut map,
        MatrixCommandId::DismissModalDialog,
        MatrixScope::Modal,
        MatrixKeyChord::bare(MatrixKeyCode::Escape),
    );
    bind(
        &mut map,
        MatrixCommandId::NextModalStep,
        MatrixScope::Modal,
        MatrixKeyChord::new(MatrixKeyCode::ArrowRight, MatrixModifiers::ALT),
    );

    bind(
        &mut map,
        MatrixCommandId::ToggleNotationOverlay,
        MatrixScope::Notation,
        MatrixKeyChord::bare(MatrixKeyCode::F10),
    );
    bind(
        &mut map,
        MatrixCommandId::InsertQuarterNote,
        MatrixScope::Notation,
        MatrixKeyChord::bare(MatrixKeyCode::Digit4),
    );
    bind(
        &mut map,
        MatrixCommandId::InsertEighthNote,
        MatrixScope::Notation,
        MatrixKeyChord::bare(MatrixKeyCode::Digit8),
    );
    bind(
        &mut map,
        MatrixCommandId::ToggleRestMode,
        MatrixScope::Notation,
        MatrixKeyChord::bare(MatrixKeyCode::Digit0),
    );
    bind(
        &mut map,
        MatrixCommandId::FlipStemDirection,
        MatrixScope::Notation,
        MatrixKeyChord::bare(MatrixKeyCode::KeyX),
    );

    map
}

fn apply_ableton_style_overrides(map: &mut BTreeMap<MatrixCommandId, MatrixBindingEntry>) {
    bind(
        map,
        MatrixCommandId::ToggleMixerSendView,
        MatrixScope::Mixer,
        MatrixKeyChord::new(MatrixKeyCode::Tab, MatrixModifiers::PRIMARY),
    );
    bind(
        map,
        MatrixCommandId::MuteSelectedClip,
        MatrixScope::Timeline,
        MatrixKeyChord::bare(MatrixKeyCode::Digit0),
    );
    bind(
        map,
        MatrixCommandId::ToggleTrackMute,
        MatrixScope::Mixer,
        MatrixKeyChord::bare(MatrixKeyCode::Digit0),
    );
    bind(
        map,
        MatrixCommandId::DuplicateSelection,
        MatrixScope::Timeline,
        MatrixKeyChord::new(MatrixKeyCode::KeyD, MatrixModifiers::PRIMARY),
    );
    bind(
        map,
        MatrixCommandId::SplitAtPlayhead,
        MatrixScope::Timeline,
        MatrixKeyChord::new(MatrixKeyCode::KeyE, MatrixModifiers::PRIMARY),
    );
    bind(
        map,
        MatrixCommandId::ToggleLoop,
        MatrixScope::Transport,
        MatrixKeyChord::new(MatrixKeyCode::KeyL, MatrixModifiers::PRIMARY),
    );
    bind(
        map,
        MatrixCommandId::ToggleRecord,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::F9),
    );
}

fn apply_logic_style_overrides(map: &mut BTreeMap<MatrixCommandId, MatrixBindingEntry>) {
    bind(
        map,
        MatrixCommandId::ToggleLoop,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::KeyC),
    );
    bind(
        map,
        MatrixCommandId::ToggleRecord,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::KeyR),
    );
    bind(
        map,
        MatrixCommandId::ToggleAutomationOverlay,
        MatrixScope::Timeline,
        MatrixKeyChord::bare(MatrixKeyCode::KeyA),
    );
    bind(
        map,
        MatrixCommandId::ToggleToolSelector,
        MatrixScope::Timeline,
        MatrixKeyChord::bare(MatrixKeyCode::KeyT),
    );
    bind(
        map,
        MatrixCommandId::ReturnToZero,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::NumpadEnter),
    );
    bind(
        map,
        MatrixCommandId::DuplicateSelection,
        MatrixScope::Timeline,
        MatrixKeyChord::new(MatrixKeyCode::KeyR, MatrixModifiers::PRIMARY),
    );
    bind(
        map,
        MatrixCommandId::SplitAtPlayhead,
        MatrixScope::Timeline,
        MatrixKeyChord::new(MatrixKeyCode::KeyT, MatrixModifiers::PRIMARY),
    );
}

fn apply_pro_tools_style_overrides(map: &mut BTreeMap<MatrixCommandId, MatrixBindingEntry>) {
    bind(
        map,
        MatrixCommandId::ToggleAutomationOverlay,
        MatrixScope::Timeline,
        MatrixKeyChord::new(MatrixKeyCode::KeyA, MatrixModifiers::ALT),
    );
    bind(
        map,
        MatrixCommandId::ToggleAutomationLaneVisibility,
        MatrixScope::Timeline,
        MatrixKeyChord::new(MatrixKeyCode::KeyV, MatrixModifiers::PRIMARY_ALT),
    );
    bind(
        map,
        MatrixCommandId::ToggleRecord,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::Numpad3),
    );
    bind(
        map,
        MatrixCommandId::SplitAtPlayhead,
        MatrixScope::Timeline,
        MatrixKeyChord::bare(MatrixKeyCode::KeyB),
    );
    bind(
        map,
        MatrixCommandId::ToggleLoop,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::Numpad4),
    );
    bind(
        map,
        MatrixCommandId::ReturnToZero,
        MatrixScope::Transport,
        MatrixKeyChord::bare(MatrixKeyCode::NumpadEnter),
    );
}
