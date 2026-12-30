use std::error::Error;
use std::fs;
use std::path::Path;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    AutoLoopLength, AutoLoopState, BeatFxSlotState, BeatFxType, Beatgrid, BeatgridAnchor,
    ColorFilterState, CrossfaderAssign, CrossfaderCurve, DJ_STEM_EXTRA_FIELD_KEY,
    DJ_STEM_SCHEMA_VERSION, DeckSlot, DeckTransportState, DjDeckModelError, DjDeckState,
    DjStemStudioState, HotCueSlot, IsolatorEqBand, LoopRollState, MAX_DJ_BPM_MILLI, MAX_DJ_DECKS,
    MAX_HOT_CUES_PER_DECK, MAX_MEMORY_CUES_PER_DECK, MIN_DJ_BPM_MILLI, MemoryCuePoint, PlatterMode,
    QuantizeGrid, StemKind, TempoRangeMode, compute_dj_stem_fingerprint_fnv1a64,
    decode_dj_stem_state_json, encode_dj_stem_state_json, load_dj_stem_state, save_dj_stem_state,
};

type TestResult = Result<(), Box<dyn Error>>;

fn default_timebase() -> Result<Timebase, Box<dyn Error>> {
    Ok(Timebase::new(
        BpmMilli::new(128_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    ))
}

fn make_test_project() -> TestResult {
    let name = NonEmptyString::new("DJ Studio Test")?;
    let project = Project::new(name, default_timebase()?);
    assert!(project.extra_fields.is_empty());
    Ok(())
}

fn new_project() -> Result<Project, Box<dyn Error>> {
    let name = NonEmptyString::new("DJ Stem Session")?;
    Ok(Project::new(name, default_timebase()?))
}

fn build_rich_studio_state() -> Result<DjStemStudioState, Box<dyn Error>> {
    let mut state = DjStemStudioState {
        master_deck: Some(DeckSlot::B),
        master_bpm_milli: 132_500,
        crossfader_position: 0.35,
        crossfader_curve: CrossfaderCurve::FastCutScratch,
        cue_master_mix: 0.65,
        ..DjStemStudioState::default()
    };

    let deck_a = state.deck_mut(DeckSlot::A).ok_or("missing deck A")?;
    deck_a.transport = DeckTransportState::Playing;
    deck_a.playhead_sample = 96_000;
    deck_a.cue_sample = 24_000;
    deck_a.pitch_fader_normalized = 0.25;
    deck_a.tempo_range = TempoRangeMode::Pct16;
    deck_a.key_lock_enabled = true;
    deck_a.key_shift_semitones = 2;
    deck_a.slip.enabled = true;
    deck_a.slip.background_sample = 120_000;
    deck_a.quantize_enabled = true;
    deck_a.quantize_grid = QuantizeGrid::Beat1Over2;
    deck_a.platter_mode = PlatterMode::Vinyl;
    deck_a.crossfader_assign = CrossfaderAssign::SideA;
    deck_a.sync_enabled = true;
    deck_a.beatgrid = Beatgrid::new(
        48_000,
        128,
        vec![
            BeatgridAnchor::new(0, 128_000, 4, 0),
            BeatgridAnchor::new(360_000, 134_000, 4, 0),
            BeatgridAnchor::new(720_000, 126_500, 4, 0),
        ],
    )?;
    deck_a.cues_loops.set_hot_cue(HotCueSlot {
        index: 0,
        label: "Intro Drop".to_owned(),
        start_sample: 48_000,
        loop_end_sample: Some(240_000),
        color_role_index: 3,
    })?;
    deck_a.cues_loops.set_hot_cue(HotCueSlot {
        index: 7,
        label: "Outro".to_owned(),
        start_sample: 960_000,
        loop_end_sample: None,
        color_role_index: 12,
    })?;
    deck_a.cues_loops.set_memory_cue(MemoryCuePoint {
        index: 2,
        label: "Breakdown".to_owned(),
        sample_frame: 480_000,
        color_role_index: 5,
    })?;
    deck_a.cues_loops.auto_loop = AutoLoopState {
        active: true,
        length: AutoLoopLength::Bars4,
        start_sample: 48_000,
        end_sample: 408_000,
    };
    deck_a.cues_loops.loop_roll = LoopRollState {
        active: true,
        length: AutoLoopLength::Beat1Over4,
        roll_start_sample: 96_000,
        roll_end_sample: 101_625,
        return_slip_sample: 120_000,
    };
    deck_a.mixer.trim_db = 1.5;
    deck_a.mixer.channel_fader = 0.9;
    deck_a.mixer.pfl_cue_enabled = true;
    deck_a.mixer.isolator_eq.low = IsolatorEqBand {
        gain_db: -12.0,
        full_kill: true,
    };
    deck_a.mixer.color_filter = ColorFilterState {
        bipolar_amount: -0.4,
        resonance: 0.5,
        enabled: true,
    };
    deck_a.mixer.beat_fx = BeatFxSlotState {
        effect: BeatFxType::BeatEcho,
        enabled: true,
        beat_division_numerator: 3,
        beat_division_denominator: 4,
        wet_mix: 0.45,
        depth: 0.7,
    };
    if let Some(vocals) = deck_a.mixer.stems.get_mut(&StemKind::Vocals) {
        vocals.gain = 1.25;
        vocals.fx_send_enabled = true;
    }
    if let Some(drums) = deck_a.mixer.stems.get_mut(&StemKind::Drums) {
        drums.kill = true;
    }

    state.validate()?;
    Ok(state)
}

#[test]
fn default_studio_state_has_four_valid_decks() -> TestResult {
    make_test_project()?;
    let state = DjStemStudioState::default();
    state.validate()?;
    assert_eq!(state.schema_version, DJ_STEM_SCHEMA_VERSION);
    assert_eq!(state.decks.len(), MAX_DJ_DECKS);
    assert_eq!(state.master_deck, Some(DeckSlot::A));
    for slot in DeckSlot::ALL {
        let deck = state.deck(slot).ok_or("missing default deck")?;
        assert_eq!(deck.slot, slot);
        assert_eq!(deck.crossfader_assign, slot.default_crossfader_assign());
        assert_eq!(deck.mixer.stems.len(), StemKind::ALL.len());
    }
    Ok(())
}

#[test]
fn missing_extra_field_falls_back_to_default_four_deck_state() -> TestResult {
    let project = new_project()?;
    assert!(!project.extra_fields.contains_key(DJ_STEM_EXTRA_FIELD_KEY));
    let loaded = load_dj_stem_state(&project)?;
    assert_eq!(loaded, DjStemStudioState::default());
    assert_eq!(loaded.decks.len(), MAX_DJ_DECKS);
    Ok(())
}

#[test]
fn project_extra_fields_roundtrip_is_lossless() -> TestResult {
    let mut project = new_project()?;
    let original = build_rich_studio_state()?;
    save_dj_stem_state(&mut project, &original)?;
    assert!(project.extra_fields.contains_key(DJ_STEM_EXTRA_FIELD_KEY));
    let restored = load_dj_stem_state(&project)?;
    assert_eq!(original, restored);
    Ok(())
}

#[test]
fn deterministic_json_and_fnv1a_fingerprint_across_ten_runs() -> TestResult {
    let state = build_rich_studio_state()?;
    let expected_json = encode_dj_stem_state_json(&state)?;
    let expected_fp = compute_dj_stem_fingerprint_fnv1a64(&state);
    assert_ne!(expected_fp, 0);

    for _ in 0..10 {
        let mut project = new_project()?;
        save_dj_stem_state(&mut project, &state)?;
        let reloaded = load_dj_stem_state(&project)?;
        let json = encode_dj_stem_state_json(&reloaded)?;
        let fp = compute_dj_stem_fingerprint_fnv1a64(&reloaded);
        assert_eq!(json, expected_json);
        assert_eq!(fp, expected_fp);
    }
    Ok(())
}

#[test]
fn fingerprint_changes_when_state_mutates() -> TestResult {
    let mut state_a = build_rich_studio_state()?;
    let fp_a = compute_dj_stem_fingerprint_fnv1a64(&state_a);
    state_a.crossfader_position = 0.8;
    let fp_b = compute_dj_stem_fingerprint_fnv1a64(&state_a);
    assert_ne!(fp_a, fp_b);
    Ok(())
}

#[test]
fn corrupted_json_in_project_extra_field_returns_error() -> TestResult {
    let mut project = new_project()?;
    project.extra_fields.insert(
        DJ_STEM_EXTRA_FIELD_KEY.to_owned(),
        serde_json::json!({ "not_a_valid_schema": true }),
    );
    let err = load_dj_stem_state(&project);
    assert!(matches!(err, Err(DjDeckModelError::InvalidJson { .. })));

    let raw_err = decode_dj_stem_state_json("{corrupted json");
    assert!(matches!(raw_err, Err(DjDeckModelError::InvalidJson { .. })));
    Ok(())
}

#[test]
fn schema_version_mismatch_is_rejected() -> TestResult {
    let state = DjStemStudioState {
        schema_version: DJ_STEM_SCHEMA_VERSION + 1,
        ..DjStemStudioState::default()
    };
    let mut project = new_project()?;
    let err = save_dj_stem_state(&mut project, &state);
    assert!(matches!(
        err,
        Err(DjDeckModelError::SchemaVersionMismatch {
            expected: 1,
            actual: 2
        })
    ));
    Ok(())
}

#[test]
fn non_finite_floats_are_rejected_without_panic() -> TestResult {
    let state = DjStemStudioState {
        crossfader_position: f32::NAN,
        ..DjStemStudioState::default()
    };
    assert!(matches!(
        state.validate(),
        Err(DjDeckModelError::NonFiniteFloat { .. })
    ));

    let state_inf = DjStemStudioState {
        cue_master_mix: f32::INFINITY,
        ..DjStemStudioState::default()
    };
    assert!(matches!(
        state_inf.validate(),
        Err(DjDeckModelError::NonFiniteFloat { .. })
    ));

    let mut state_neg_inf = DjStemStudioState::default();
    let deck_c = state_neg_inf
        .deck_mut(DeckSlot::C)
        .ok_or("missing deck C")?;
    deck_c.pitch_fader_normalized = f32::NEG_INFINITY;
    assert!(matches!(
        state_neg_inf.validate(),
        Err(DjDeckModelError::NonFiniteFloat { .. })
    ));
    assert_eq!(compute_dj_stem_fingerprint_fnv1a64(&state_neg_inf), 0);
    Ok(())
}

#[test]
fn master_bpm_bounds_are_enforced() -> TestResult {
    let low = DjStemStudioState {
        master_bpm_milli: MIN_DJ_BPM_MILLI - 1,
        ..DjStemStudioState::default()
    };
    assert!(matches!(
        low.validate(),
        Err(DjDeckModelError::BpmOutOfRange { .. })
    ));

    let high = DjStemStudioState {
        master_bpm_milli: MAX_DJ_BPM_MILLI + 1,
        ..DjStemStudioState::default()
    };
    assert!(matches!(
        high.validate(),
        Err(DjDeckModelError::BpmOutOfRange { .. })
    ));

    let exact_min = DjStemStudioState {
        master_bpm_milli: MIN_DJ_BPM_MILLI,
        ..DjStemStudioState::default()
    };
    exact_min.validate()?;

    let exact_max = DjStemStudioState {
        master_bpm_milli: MAX_DJ_BPM_MILLI,
        ..DjStemStudioState::default()
    };
    exact_max.validate()?;
    Ok(())
}

#[test]
fn hot_cue_index_out_of_range_is_rejected() -> TestResult {
    let mut deck = DjDeckState::default_for_slot(DeckSlot::A);
    let invalid = HotCueSlot {
        index: MAX_HOT_CUES_PER_DECK as u8,
        label: "Out of range".to_owned(),
        start_sample: 1000,
        loop_end_sample: None,
        color_role_index: 1,
    };
    let err = deck.cues_loops.set_hot_cue(invalid);
    assert!(matches!(
        err,
        Err(DjDeckModelError::HotCueIndexOutOfRange {
            index: 8,
            max_exclusive: 8
        })
    ));
    Ok(())
}

#[test]
fn memory_cue_index_out_of_range_is_rejected() -> TestResult {
    let mut deck = DjDeckState::default_for_slot(DeckSlot::B);
    let invalid = MemoryCuePoint {
        index: MAX_MEMORY_CUES_PER_DECK as u8,
        label: "Invalid Memory".to_owned(),
        sample_frame: 500,
        color_role_index: 0,
    };
    let err = deck.cues_loops.set_memory_cue(invalid);
    assert!(matches!(
        err,
        Err(DjDeckModelError::MemoryCueIndexOutOfRange {
            index: 8,
            max_exclusive: 8
        })
    ));
    Ok(())
}

#[test]
fn invalid_cue_and_loop_ranges_are_rejected() -> TestResult {
    let bad_hot_cue = HotCueSlot {
        index: 1,
        label: "Bad Loop".to_owned(),
        start_sample: 10_000,
        loop_end_sample: Some(10_000),
        color_role_index: 2,
    };
    assert!(matches!(
        bad_hot_cue.validate(),
        Err(DjDeckModelError::InvalidCueLoopRange { .. })
    ));

    let bad_auto_loop = AutoLoopState {
        active: true,
        length: AutoLoopLength::Beats2,
        start_sample: 5_000,
        end_sample: 4_000,
    };
    assert!(matches!(
        bad_auto_loop.validate(),
        Err(DjDeckModelError::InvalidCueLoopRange { .. })
    ));

    let bad_roll = LoopRollState {
        active: true,
        length: AutoLoopLength::Beat1Over8,
        roll_start_sample: 8_000,
        roll_end_sample: 8_000,
        return_slip_sample: 9_000,
    };
    assert!(matches!(
        bad_roll.validate(),
        Err(DjDeckModelError::InvalidCueLoopRange { .. })
    ));
    Ok(())
}

#[test]
fn cue_map_key_mismatch_is_rejected() -> TestResult {
    let mut deck = DjDeckState::default_for_slot(DeckSlot::D);
    deck.cues_loops.hot_cues.insert(
        3,
        HotCueSlot {
            index: 2,
            label: "Mismatched".to_owned(),
            start_sample: 100,
            loop_end_sample: None,
            color_role_index: 0,
        },
    );
    assert!(matches!(
        deck.validate(),
        Err(DjDeckModelError::CueKeyMismatch {
            key: 3,
            slot_index: 2
        })
    ));
    Ok(())
}

#[test]
fn multi_anchor_variable_bpm_beatgrid_roundtrip_within_one_sample() -> TestResult {
    let grid = Beatgrid::new(
        48_000,
        256,
        vec![
            BeatgridAnchor::new(0, 120_000, 4, 0),
            BeatgridAnchor::new(192_000, 128_000, 4, 0),
            BeatgridAnchor::new(462_000, 140_500, 4, 0),
            BeatgridAnchor::new(900_000, 96_000, 3, 0),
        ],
    )?;

    let probe_samples: [u64; 12] = [
        0, 256, 12_345, 96_000, 192_256, 250_000, 462_256, 612_345, 900_256, 1_234_567, 2_400_000,
        4_800_000,
    ];

    for sample in probe_samples {
        let beat = grid.sample_to_beat(sample)?;
        let reconstructed = grid.beat_to_sample(beat)?;
        let diff = sample.abs_diff(reconstructed);
        assert!(
            diff <= 1,
            "roundtrip error {diff} exceeded 1 sample for input {sample} (beat={beat}, reconstructed={reconstructed})"
        );
    }
    Ok(())
}

#[test]
fn beatgrid_rejects_non_monotonic_and_empty_anchors() -> TestResult {
    let empty = Beatgrid::new(48_000, 0, Vec::new());
    assert!(matches!(
        empty,
        Err(DjDeckModelError::InvalidBeatgridAnchor { .. })
    ));

    let duplicate = Beatgrid::new(
        48_000,
        0,
        vec![
            BeatgridAnchor::new(1000, 124_000, 4, 0),
            BeatgridAnchor::new(1000, 128_000, 4, 0),
        ],
    );
    assert!(matches!(
        duplicate,
        Err(DjDeckModelError::NonMonotonicBeatgridAnchor {
            previous_sample: 1000,
            current_sample: 1000
        })
    ));

    let decreasing = Beatgrid::new(
        48_000,
        0,
        vec![
            BeatgridAnchor::new(5000, 124_000, 4, 0),
            BeatgridAnchor::new(4000, 128_000, 4, 0),
        ],
    );
    assert!(matches!(
        decreasing,
        Err(DjDeckModelError::NonMonotonicBeatgridAnchor {
            previous_sample: 5000,
            current_sample: 4000
        })
    ));
    Ok(())
}

#[test]
fn beatgrid_rejects_invalid_anchor_bpm_and_bar_fields() -> TestResult {
    let bad_bpm = BeatgridAnchor::new(0, 19_999, 4, 0);
    assert!(matches!(
        bad_bpm.validate(),
        Err(DjDeckModelError::BpmOutOfRange { .. })
    ));

    let bad_bar = BeatgridAnchor::new(0, 128_000, 0, 0);
    assert!(matches!(
        bad_bar.validate(),
        Err(DjDeckModelError::InvalidBeatgridAnchor { .. })
    ));

    let bad_index = BeatgridAnchor::new(0, 128_000, 4, 4);
    assert!(matches!(
        bad_index.validate(),
        Err(DjDeckModelError::InvalidBeatgridAnchor { .. })
    ));

    let grid = Beatgrid::default();
    assert!(matches!(
        grid.beat_to_sample(f64::NAN),
        Err(DjDeckModelError::NonFiniteFloat { .. })
    ));
    Ok(())
}

#[test]
fn beatgrid_quantize_snaps_to_nearest_subdivision() -> TestResult {
    let grid = Beatgrid::new(48_000, 0, vec![BeatgridAnchor::new(0, 120_000, 4, 0)])?;
    let snapped = grid.quantize_sample(25_200, 1.0)?;
    assert_eq!(snapped, 24_000);
    let snapped_half = grid.quantize_sample(35_000, 0.5)?;
    assert_eq!(snapped_half, 36_000);
    Ok(())
}

#[test]
fn deck_pitch_fader_and_tempo_range_compute_effective_bpm() -> TestResult {
    let mut deck = DjDeckState::default_for_slot(DeckSlot::A);
    deck.beatgrid = Beatgrid::new(48_000, 0, vec![BeatgridAnchor::new(0, 125_000, 4, 0)])?;
    deck.tempo_range = TempoRangeMode::Pct8;
    deck.pitch_fader_normalized = 0.5;
    assert!((deck.effective_playback_rate() - 1.04).abs() < 1e-6);
    assert_eq!(deck.effective_bpm_milli()?, 130_000);

    deck.tempo_range = TempoRangeMode::Wide;
    deck.pitch_fader_normalized = -1.0;
    assert!((deck.effective_playback_rate() - 0.0).abs() < 1e-6);
    assert_eq!(deck.effective_bpm_milli()?, 0);
    Ok(())
}

#[test]
fn deck_slip_mode_advances_background_and_releases_playhead() -> TestResult {
    let mut deck = DjDeckState::default_for_slot(DeckSlot::B);
    deck.playhead_sample = 48_000;
    deck.slip.enabled = true;
    deck.slip.background_sample = 48_000;
    deck.advance_slip_background(12_000);
    assert_eq!(deck.playhead_sample, 48_000);
    assert_eq!(deck.slip.background_sample, 60_000);
    deck.release_slip_to_playhead();
    assert_eq!(deck.playhead_sample, 60_000);

    deck.slip.enabled = false;
    deck.playhead_sample = 72_000;
    deck.advance_slip_background(1000);
    assert_eq!(deck.slip.background_sample, 72_000);
    Ok(())
}

#[test]
fn deck_quantize_snap_respects_enabled_flag() -> TestResult {
    let mut deck = DjDeckState::default_for_slot(DeckSlot::C);
    deck.beatgrid = Beatgrid::new(48_000, 0, vec![BeatgridAnchor::new(0, 120_000, 4, 0)])?;
    deck.quantize_enabled = true;
    deck.quantize_grid = QuantizeGrid::Beat1;
    assert_eq!(deck.snap_sample_if_quantized(23_500)?, 24_000);

    deck.quantize_enabled = false;
    assert_eq!(deck.snap_sample_if_quantized(23_500)?, 23_500);
    Ok(())
}

#[test]
fn auto_loop_length_halve_and_double_cover_full_range() -> TestResult {
    let mut len = AutoLoopLength::Beat1Over32;
    assert_eq!(len.halve(), AutoLoopLength::Beat1Over32);
    assert!((len.beats(4) - 0.03125).abs() < 1e-9);

    for _ in 0..20 {
        len = len.double();
    }
    assert_eq!(len, AutoLoopLength::Bars32);
    assert!((len.beats(4) - 128.0).abs() < 1e-9);
    assert_eq!(len.double(), AutoLoopLength::Bars32);
    Ok(())
}

#[test]
fn stem_channel_effective_gain_and_validation() -> TestResult {
    let mut state = DjStemStudioState::default();
    let deck_a = state.deck_mut(DeckSlot::A).ok_or("missing deck A")?;
    let bass = deck_a
        .mixer
        .stems
        .get_mut(&StemKind::Bass)
        .ok_or("missing bass stem")?;
    bass.gain = 1.4;
    assert!((bass.effective_gain() - 1.4).abs() < 1e-6);
    bass.muted = true;
    assert_eq!(bass.effective_gain(), 0.0);
    bass.muted = false;
    bass.kill = true;
    assert_eq!(bass.effective_gain(), 0.0);

    bass.gain = 2.5;
    assert!(matches!(
        state.validate(),
        Err(DjDeckModelError::FloatOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn mixer_validation_rejects_missing_stem_and_bad_beat_fx_division() -> TestResult {
    let mut state = DjStemStudioState::default();
    if let Some(deck_b) = state.deck_mut(DeckSlot::B) {
        deck_b.mixer.stems.remove(&StemKind::Other);
    }
    assert!(matches!(
        state.validate(),
        Err(DjDeckModelError::InvalidStemSet { deck: DeckSlot::B })
    ));

    let mut fx_state = DjStemStudioState::default();
    if let Some(deck_d) = fx_state.deck_mut(DeckSlot::D) {
        deck_d.mixer.beat_fx.beat_division_denominator = 0;
    }
    assert!(matches!(
        fx_state.validate(),
        Err(DjDeckModelError::InvalidBeatFxDivision {
            numerator: 1,
            denominator: 0
        })
    ));
    Ok(())
}

#[test]
fn studio_state_rejects_missing_deck_and_key_shift_overflow() -> TestResult {
    let mut missing = DjStemStudioState::default();
    missing.decks.remove(&DeckSlot::D);
    assert!(matches!(
        missing.validate(),
        Err(DjDeckModelError::InvalidDeckCount {
            count: 3,
            expected: 4
        })
    ));

    let mut key_err = DjStemStudioState::default();
    if let Some(deck_a) = key_err.deck_mut(DeckSlot::A) {
        deck_a.key_shift_semitones = 13;
    }
    assert!(matches!(
        key_err.validate(),
        Err(DjDeckModelError::KeyShiftOutOfRange {
            semitones: 13,
            min: -12,
            max: 12
        })
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> TestResult {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dj_deck_model");
    let slash_comment = concat!("/", "/");
    let block_comment_open = concat!("/", "*");
    let block_comment_close = concat!("*", "/");
    let pat_u = concat!("un", "safe");
    let pat_e = concat!("ex", "tern");
    let pat_hm = concat!("Hash", "Map");
    let pat_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let call_pn = concat!("pa", "nic!(");
    let call_td = concat!("to", "do!(");
    let call_ui = concat!("unimple", "mented!(");

    let mut checked_files = 0usize;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        let content = fs::read_to_string(&path)?;

        assert!(
            !content.contains(slash_comment),
            "{file_name} contains line comment"
        );
        assert!(
            !content.contains(block_comment_open) && !content.contains(block_comment_close),
            "{file_name} contains block comment"
        );
        assert!(
            !content.contains(pat_u),
            "{file_name} violates memory-safety policy"
        );
        assert!(
            !content.contains(pat_e),
            "{file_name} violates pure-rust policy"
        );
        assert!(
            !content.contains(pat_hm),
            "{file_name} violates determinism map policy"
        );
        assert!(
            !content.contains(pat_hs),
            "{file_name} violates determinism set policy"
        );
        assert!(
            !content.contains(call_uw),
            "{file_name} violates no-abort policy (u)"
        );
        assert!(
            !content.contains(call_ex),
            "{file_name} violates no-abort policy (e)"
        );
        assert!(
            !content.contains(call_pn),
            "{file_name} violates no-abort policy (p)"
        );
        assert!(
            !content.contains(call_td),
            "{file_name} violates no-placeholder policy (t)"
        );
        assert!(
            !content.contains(call_ui),
            "{file_name} violates no-placeholder policy (ui)"
        );
    }

    assert_eq!(checked_files, 7);
    Ok(())
}
