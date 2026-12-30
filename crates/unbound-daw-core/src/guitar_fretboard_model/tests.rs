use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    BendPoint, ChordQuality, EnharmonicSpelling, FretPosition, FretboardMatrix,
    GUITAR_TAB_STUDIO_EXTRA_KEY, GUITAR_TAB_STUDIO_SCHEMA_VERSION, GuitarChordVoicing,
    GuitarModelError, GuitarTabStudioProjectState, GuitarTechnique, GuitarTuningPreset,
    HarmonicKind, InstrumentStringKind, MAX_CAPO_FRET, MAX_GUITAR_FRETS, NATURAL_HARMONIC_FRETS,
    ScaleType, SlideKind, StringTuningProfile, chord_quality_from_symbol,
    decode_guitar_tab_state_json, encode_guitar_tab_state_json, evaluate_bend_semitones,
    factory_chord_voicings, find_voicings_by_root, find_voicings_by_symbol,
    find_voicings_for_string_count, load_guitar_tab_state, midi_note_name, pitch_class_name,
    save_guitar_tab_state, scale_degree_label,
};

fn test_project() -> Result<Project, Box<dyn std::error::Error>> {
    let name = NonEmptyString::new("吉他指板测试工程")?;
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    Ok(Project::new(name, timebase))
}

#[test]
fn preset_standard_six_pitches_and_validation() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    profile.validate()?;
    assert_eq!(profile.kind, InstrumentStringKind::GuitarSix);
    assert_eq!(profile.open_midi_pitches, vec![40, 45, 50, 55, 59, 64]);
    assert_eq!(profile.fret_count, MAX_GUITAR_FRETS);
    assert_eq!(profile.capo_fret, 0);
    Ok(())
}

#[test]
fn preset_drop_d_pitches() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::DropD);
    profile.validate()?;
    assert_eq!(profile.open_midi_pitches, vec![38, 45, 50, 55, 59, 64]);
    assert_eq!(
        profile.pitch_at(FretPosition {
            string_index: 0,
            fret: 0
        }),
        Some(38)
    );
    Ok(())
}

#[test]
fn preset_dadgad_pitches() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::Dadgad);
    profile.validate()?;
    assert_eq!(profile.open_midi_pitches, vec![38, 45, 50, 55, 57, 62]);
    Ok(())
}

#[test]
fn preset_open_g_pitches() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::OpenG);
    profile.validate()?;
    assert_eq!(profile.open_midi_pitches, vec![38, 43, 50, 55, 59, 62]);
    Ok(())
}

#[test]
fn preset_open_d_pitches() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::OpenD);
    profile.validate()?;
    assert_eq!(profile.open_midi_pitches, vec![38, 45, 50, 54, 57, 62]);
    Ok(())
}

#[test]
fn preset_half_step_down_pitches() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::HalfStepDown);
    profile.validate()?;
    assert_eq!(profile.open_midi_pitches, vec![39, 44, 49, 54, 58, 63]);
    Ok(())
}

#[test]
fn preset_seven_string_standard_pitches() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::SevenStringStandard);
    profile.validate()?;
    assert_eq!(profile.kind, InstrumentStringKind::GuitarSeven);
    assert_eq!(profile.open_midi_pitches, vec![35, 40, 45, 50, 55, 59, 64]);
    Ok(())
}

#[test]
fn preset_seven_string_drop_a_pitches() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::SevenStringDropA);
    profile.validate()?;
    assert_eq!(profile.kind, InstrumentStringKind::GuitarSeven);
    assert_eq!(profile.open_midi_pitches, vec![33, 40, 45, 50, 55, 59, 64]);
    Ok(())
}

#[test]
fn preset_eight_string_standard_pitches() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::EightStringStandard);
    profile.validate()?;
    assert_eq!(profile.kind, InstrumentStringKind::GuitarEight);
    assert_eq!(
        profile.open_midi_pitches,
        vec![30, 35, 40, 45, 50, 55, 59, 64]
    );
    Ok(())
}

#[test]
fn preset_bass_four_standard_pitches() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::BassFourStandard);
    profile.validate()?;
    assert_eq!(profile.kind, InstrumentStringKind::BassFour);
    assert!(profile.kind.is_bass());
    assert_eq!(profile.open_midi_pitches, vec![28, 33, 38, 43]);
    Ok(())
}

#[test]
fn preset_bass_five_standard_pitches() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::BassFiveStandard);
    profile.validate()?;
    assert_eq!(profile.kind, InstrumentStringKind::BassFive);
    assert!(profile.kind.is_bass());
    assert_eq!(profile.open_midi_pitches, vec![23, 28, 33, 38, 43]);
    Ok(())
}

#[test]
fn preset_bass_six_standard_pitches() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::BassSixStandard);
    profile.validate()?;
    assert_eq!(profile.kind, InstrumentStringKind::BassSix);
    assert!(profile.kind.is_bass());
    assert_eq!(profile.open_midi_pitches, vec![23, 28, 33, 38, 43, 48]);
    Ok(())
}

#[test]
fn all_twelve_presets_validate_and_have_unique_names() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(GuitarTuningPreset::ALL.len(), 12);
    let mut names = BTreeSet::new();
    for preset in GuitarTuningPreset::ALL {
        let profile = StringTuningProfile::from_preset(preset);
        profile.validate()?;
        assert_eq!(profile.string_count(), preset.kind().string_count());
        assert!(names.insert(profile.name_zh.clone()));
        assert!(!preset.kind().display_name_zh().is_empty());
    }
    Ok(())
}

#[test]
fn custom_tuning_valid_and_invalid_boundaries() -> Result<(), Box<dyn std::error::Error>> {
    let valid = StringTuningProfile::custom(
        InstrumentStringKind::GuitarSix,
        "降 C 定制调弦",
        vec![36, 43, 48, 53, 57, 62],
        22,
        2,
    )?;
    assert_eq!(valid.preset, None);
    assert_eq!(valid.effective_open_pitch(0), Some(38));

    assert!(matches!(
        StringTuningProfile::custom(
            InstrumentStringKind::GuitarSix,
            "   ",
            vec![40, 45, 50, 55, 59, 64],
            24,
            0
        ),
        Err(GuitarModelError::EmptyTuningName)
    ));
    assert!(matches!(
        StringTuningProfile::custom(
            InstrumentStringKind::BassFour,
            "三弦",
            vec![28, 33, 38],
            24,
            0
        ),
        Err(GuitarModelError::InvalidStringCount { count: 3, .. })
    ));
    assert!(matches!(
        StringTuningProfile::custom(
            InstrumentStringKind::GuitarSeven,
            "弦数不匹配",
            vec![40, 45, 50, 55, 59, 64],
            24,
            0
        ),
        Err(GuitarModelError::StringCountKindMismatch { .. })
    ));
    assert!(matches!(
        StringTuningProfile::custom(
            InstrumentStringKind::BassFour,
            "越界音高",
            vec![28, 33, 38, 128],
            24,
            0
        ),
        Err(GuitarModelError::InvalidOpenPitch { .. })
    ));
    assert!(matches!(
        StringTuningProfile::custom(
            InstrumentStringKind::BassFour,
            "零品",
            vec![28, 33, 38, 43],
            0,
            0
        ),
        Err(GuitarModelError::InvalidFretCount { .. })
    ));
    assert!(matches!(
        StringTuningProfile::custom(
            InstrumentStringKind::BassFour,
            "超品",
            vec![28, 33, 38, 43],
            25,
            0
        ),
        Err(GuitarModelError::InvalidFretCount { .. })
    ));
    assert!(matches!(
        StringTuningProfile::custom(
            InstrumentStringKind::BassFour,
            "超变调夹",
            vec![28, 33, 38, 43],
            24,
            13
        ),
        Err(GuitarModelError::InvalidCapoFret { .. })
    ));
    Ok(())
}

#[test]
fn capo_sweep_zero_through_twelve_pitch_matrix() -> Result<(), Box<dyn std::error::Error>> {
    let base = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    for capo in 0..=MAX_CAPO_FRET {
        let profile = base.with_capo(capo)?;
        for s in 0u8..6 {
            let expected_open = base.open_midi_pitches[usize::from(s)] + capo;
            assert_eq!(
                profile.pitch_at(FretPosition {
                    string_index: s,
                    fret: 0
                }),
                Some(expected_open)
            );
            for blocked_fret in 1..capo {
                assert_eq!(
                    profile.pitch_at(FretPosition {
                        string_index: s,
                        fret: blocked_fret
                    }),
                    None
                );
            }
            for fret in capo.max(1)..=profile.fret_count {
                let expected = base.open_midi_pitches[usize::from(s)] + fret;
                assert_eq!(
                    profile.pitch_at(FretPosition {
                        string_index: s,
                        fret
                    }),
                    Some(expected)
                );
            }
        }
    }
    Ok(())
}

#[test]
fn capo_exceeding_fret_count_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let short_neck =
        StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix).with_fret_count(5)?;
    assert!(matches!(
        short_neck.with_capo(6),
        Err(GuitarModelError::InvalidCapoFret { .. })
    ));
    Ok(())
}

#[test]
fn positions_for_pitch_cross_string_unison_lookup() {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let e4_positions = profile.positions_for_pitch(64);
    assert_eq!(
        e4_positions,
        vec![
            FretPosition {
                string_index: 0,
                fret: 24
            },
            FretPosition {
                string_index: 1,
                fret: 19
            },
            FretPosition {
                string_index: 2,
                fret: 14
            },
            FretPosition {
                string_index: 3,
                fret: 9
            },
            FretPosition {
                string_index: 4,
                fret: 5
            },
            FretPosition {
                string_index: 5,
                fret: 0
            },
        ]
    );
    for pos in e4_positions {
        assert_eq!(profile.pitch_at(pos), Some(64));
    }
}

#[test]
fn positions_for_pitch_respects_capo_and_out_of_range() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix).with_capo(5)?;
    assert!(profile.positions_for_pitch(40).is_empty());
    assert!(profile.positions_for_pitch(128).is_empty());
    let a2_positions = profile.positions_for_pitch(45);
    assert_eq!(
        a2_positions,
        vec![FretPosition {
            string_index: 0,
            fret: 0
        }]
    );
    Ok(())
}

#[test]
fn fretboard_matrix_builds_exact_cell_counts_with_and_without_capo()
-> Result<(), Box<dyn std::error::Error>> {
    let std6 = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let matrix_no_capo = FretboardMatrix::build_with_scale(&std6, 4, ScaleType::MinorPentatonic)?;
    assert_eq!(matrix_no_capo.playable_cell_count(), 6 * 25);

    let std6_capo5 = std6.with_capo(5)?;
    let matrix_capo5 =
        FretboardMatrix::build_with_scale(&std6_capo5, 9, ScaleType::MinorPentatonic)?;
    assert_eq!(matrix_capo5.playable_cell_count(), 6 * 20);
    assert!(
        matrix_capo5
            .cell(FretPosition {
                string_index: 0,
                fret: 3
            })
            .is_none()
    );
    let open_cell = matrix_capo5
        .cell(FretPosition {
            string_index: 0,
            fret: 0,
        })
        .ok_or("missing open cell")?;
    assert_eq!(open_cell.midi_pitch, 45);
    assert!(open_cell.is_root);
    assert!(open_cell.is_open_effective);
    Ok(())
}

#[test]
fn fretboard_matrix_enharmonic_names_and_scale_degrees() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(pitch_class_name(1, EnharmonicSpelling::Sharp), "C#");
    assert_eq!(pitch_class_name(1, EnharmonicSpelling::Flat), "Db");
    assert_eq!(midi_note_name(60, EnharmonicSpelling::Sharp), "C4");
    assert_eq!(midi_note_name(46, EnharmonicSpelling::Flat), "Bb2");
    assert_eq!(scale_degree_label(0), "1");
    assert_eq!(scale_degree_label(3), "b3");
    assert_eq!(scale_degree_label(7), "5");
    assert_eq!(scale_degree_label(10), "b7");

    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let matrix = FretboardMatrix::build_with_scale(&profile, 0, ScaleType::Major)?;
    let c3 = matrix
        .cell(FretPosition {
            string_index: 1,
            fret: 3,
        })
        .ok_or("missing C3 cell")?;
    assert_eq!(c3.note_name_sharp, "C3");
    assert_eq!(c3.note_name_flat, "C3");
    assert_eq!(c3.degree_label, "1");
    assert!(c3.is_root);
    assert!(c3.is_in_scale);
    Ok(())
}

#[test]
fn fretboard_matrix_heatmap_and_pitch_class_queries() -> Result<(), Box<dyn std::error::Error>> {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::EightStringStandard);
    let matrix = FretboardMatrix::build_with_scale(&profile, 6, ScaleType::NaturalMinor)?;
    assert_eq!(matrix.playable_cell_count(), 8 * 25);
    let heatmap = matrix.scale_heatmap();
    let root_pos = FretPosition {
        string_index: 0,
        fret: 0,
    };
    assert_eq!(heatmap.get(&root_pos), Some(&1.0));
    let non_scale_pos = FretPosition {
        string_index: 0,
        fret: 1,
    };
    assert_eq!(heatmap.get(&non_scale_pos), Some(&0.0));
    assert!(!matrix.positions_for_pitch(64).is_empty());
    assert!(!matrix.positions_for_pitch_class(6).is_empty());
    Ok(())
}

#[test]
fn fretboard_matrix_rejects_invalid_root_pitch_class() {
    let profile = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    assert!(matches!(
        FretboardMatrix::build(&profile, 12, 0x0FFF),
        Err(GuitarModelError::InvalidRootPitchClass {
            root_pitch_class: 12
        })
    ));
}

#[test]
fn all_scale_types_have_valid_masks() {
    let scales = [
        ScaleType::Major,
        ScaleType::NaturalMinor,
        ScaleType::HarmonicMinor,
        ScaleType::MelodicMinor,
        ScaleType::Dorian,
        ScaleType::Phrygian,
        ScaleType::Lydian,
        ScaleType::Mixolydian,
        ScaleType::Locrian,
        ScaleType::MajorPentatonic,
        ScaleType::MinorPentatonic,
        ScaleType::Blues,
        ScaleType::Chromatic,
    ];
    for scale in scales {
        for root in 0u8..12 {
            let mask = scale.pitch_class_mask(root);
            assert_eq!(mask.count_ones() as usize, scale.intervals().len());
            assert_ne!(mask & (1u16 << root), 0);
        }
    }
}

#[test]
fn technique_simple_variants_validate_and_have_zh_names() -> Result<(), Box<dyn std::error::Error>>
{
    let simple = [
        GuitarTechnique::HammerOn,
        GuitarTechnique::PullOff,
        GuitarTechnique::Slide(SlideKind::LegatoUp),
        GuitarTechnique::Slide(SlideKind::LegatoDown),
        GuitarTechnique::Slide(SlideKind::ShiftUp),
        GuitarTechnique::Slide(SlideKind::ShiftDown),
        GuitarTechnique::Slide(SlideKind::IntoFromBelow),
        GuitarTechnique::Slide(SlideKind::OutDownward),
        GuitarTechnique::Tap,
        GuitarTechnique::LetRing,
    ];
    for tech in simple {
        tech.validate()?;
        assert!(!tech.technique_name_zh().is_empty());
    }
    Ok(())
}

#[test]
fn technique_bend_validation_and_evaluation() -> Result<(), Box<dyn std::error::Error>> {
    let bend = GuitarTechnique::Bend {
        points: vec![
            BendPoint {
                normalized_time: 0.0,
                semitone_offset: 0.0,
            },
            BendPoint {
                normalized_time: 0.5,
                semitone_offset: 2.0,
            },
            BendPoint {
                normalized_time: 1.0,
                semitone_offset: 0.0,
            },
        ],
        pre_bend: false,
    };
    bend.validate()?;
    if let GuitarTechnique::Bend { ref points, .. } = bend {
        let mid = evaluate_bend_semitones(points, 0.25).ok_or("missing bend sample")?;
        assert!((mid - 1.0).abs() < 1e-6);
        let peak = evaluate_bend_semitones(points, 0.5).ok_or("missing bend peak")?;
        assert!((peak - 2.0).abs() < 1e-6);
    }

    assert!(matches!(
        GuitarTechnique::Bend {
            points: vec![],
            pre_bend: false
        }
        .validate(),
        Err(GuitarModelError::EmptyBendPoints)
    ));
    assert!(matches!(
        GuitarTechnique::Bend {
            points: vec![BendPoint {
                normalized_time: f32::NAN,
                semitone_offset: 1.0
            }],
            pre_bend: false
        }
        .validate(),
        Err(GuitarModelError::NonFiniteBendValue { index: 0 })
    ));
    assert!(matches!(
        GuitarTechnique::Bend {
            points: vec![BendPoint {
                normalized_time: 1.2,
                semitone_offset: 1.0
            }],
            pre_bend: false
        }
        .validate(),
        Err(GuitarModelError::InvalidBendTime { index: 0 })
    ));
    assert!(matches!(
        GuitarTechnique::Bend {
            points: vec![
                BendPoint {
                    normalized_time: 0.5,
                    semitone_offset: 1.0
                },
                BendPoint {
                    normalized_time: 0.5,
                    semitone_offset: 2.0
                }
            ],
            pre_bend: false
        }
        .validate(),
        Err(GuitarModelError::NonMonotonicBendTime { index: 1 })
    ));
    assert!(matches!(
        GuitarTechnique::Bend {
            points: vec![BendPoint {
                normalized_time: 0.5,
                semitone_offset: 5.0
            }],
            pre_bend: false
        }
        .validate(),
        Err(GuitarModelError::BendSemitoneOutOfRange { index: 0 })
    ));
    Ok(())
}

#[test]
fn technique_vibrato_palm_mute_and_harmonic_validation() -> Result<(), Box<dyn std::error::Error>> {
    GuitarTechnique::Vibrato {
        depth_cents: 35.0,
        rate_hz: 5.5,
    }
    .validate()?;
    assert!(matches!(
        GuitarTechnique::Vibrato {
            depth_cents: f32::INFINITY,
            rate_hz: 5.0
        }
        .validate(),
        Err(GuitarModelError::NonFiniteVibrato)
    ));
    assert!(matches!(
        GuitarTechnique::Vibrato {
            depth_cents: 250.0,
            rate_hz: 5.0
        }
        .validate(),
        Err(GuitarModelError::VibratoDepthOutOfRange)
    ));
    assert!(matches!(
        GuitarTechnique::Vibrato {
            depth_cents: 25.0,
            rate_hz: 0.05
        }
        .validate(),
        Err(GuitarModelError::VibratoRateOutOfRange)
    ));

    GuitarTechnique::PalmMute { depth: 0.75 }.validate()?;
    assert!(matches!(
        GuitarTechnique::PalmMute { depth: -0.1 }.validate(),
        Err(GuitarModelError::PalmMuteDepthOutOfRange)
    ));
    assert!(matches!(
        GuitarTechnique::PalmMute { depth: f32::NAN }.validate(),
        Err(GuitarModelError::NonFinitePalmMute)
    ));
    let clamped = GuitarTechnique::PalmMute { depth: 1.8 }.normalized()?;
    assert_eq!(clamped, GuitarTechnique::PalmMute { depth: 1.0 });

    for fret in NATURAL_HARMONIC_FRETS {
        GuitarTechnique::Harmonic {
            kind: HarmonicKind::Natural,
            touch_fret: fret,
        }
        .validate()?;
    }
    assert!(matches!(
        GuitarTechnique::Harmonic {
            kind: HarmonicKind::Natural,
            touch_fret: 2
        }
        .validate(),
        Err(GuitarModelError::InvalidHarmonicTouchFret { touch_fret: 2, .. })
    ));
    GuitarTechnique::Harmonic {
        kind: HarmonicKind::Artificial,
        touch_fret: 14,
    }
    .validate()?;
    GuitarTechnique::Harmonic {
        kind: HarmonicKind::Pinch,
        touch_fret: 7,
    }
    .validate()?;
    assert!(matches!(
        GuitarTechnique::Harmonic {
            kind: HarmonicKind::Pinch,
            touch_fret: 0
        }
        .validate(),
        Err(GuitarModelError::InvalidHarmonicTouchFret { touch_fret: 0, .. })
    ));
    assert!(matches!(
        GuitarTechnique::Harmonic {
            kind: HarmonicKind::Artificial,
            touch_fret: 25
        }
        .validate(),
        Err(GuitarModelError::InvalidHarmonicTouchFret { touch_fret: 25, .. })
    ));
    Ok(())
}

#[test]
fn factory_chord_library_exceeds_150_and_passes_100_percent_pitch_verification()
-> Result<(), Box<dyn std::error::Error>> {
    let voicings = factory_chord_voicings();
    assert!(
        voicings.len() >= 150,
        "expected >= 150 voicings, got {}",
        voicings.len()
    );

    let guitar6 = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let bass4 = StringTuningProfile::from_preset(GuitarTuningPreset::BassFourStandard);
    let mut ids = BTreeSet::new();

    for voicing in &voicings {
        assert!(
            ids.insert(voicing.id.clone()),
            "duplicate id {}",
            voicing.id
        );
        voicing.validate()?;
        let quality = chord_quality_from_symbol(&voicing.symbol)
            .ok_or_else(|| format!("unrecognized symbol {}", voicing.symbol))?;
        let tuning = if voicing.frets.len() == 4 {
            &bass4
        } else {
            &guitar6
        };
        voicing.verify_against_quality(tuning, quality)?;
    }

    assert!(!find_voicings_by_symbol("C").is_empty());
    assert!(!find_voicings_by_root(7).is_empty());
    assert!(find_voicings_for_string_count(4).len() >= 36);
    assert!(find_voicings_for_string_count(6).len() >= 150);
    Ok(())
}

#[test]
fn chord_barre_span_and_capo_transposition() -> Result<(), Box<dyn std::error::Error>> {
    let f_barre = factory_chord_voicings()
        .into_iter()
        .find(|v| v.id == "caged_e_f_maj")
        .ok_or("missing caged_e_f_maj")?;
    let span = f_barre.barre_span().ok_or("missing barre span")?;
    assert_eq!(span.fret, 1);
    assert_eq!(span.from_string, 0);
    assert_eq!(span.to_string, 5);
    assert_eq!(span.finger, 1);

    let open_c = factory_chord_voicings()
        .into_iter()
        .find(|v| v.id == "open_c_maj")
        .ok_or("missing open_c_maj")?;
    let transposed_d = open_c.transpose_for_capo(2)?;
    assert_eq!(transposed_d.symbol, "D");
    assert_eq!(transposed_d.root_pitch_class, 2);
    let capo2_tuning =
        StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix).with_capo(2)?;
    transposed_d.verify_against_quality(&capo2_tuning, ChordQuality::Major)?;
    Ok(())
}

#[test]
fn chord_voicing_rejects_invalid_shapes() {
    let bad_finger = GuitarChordVoicing {
        id: "bad_fng".to_string(),
        symbol: "C".to_string(),
        root_pitch_class: 0,
        base_fret: 0,
        frets: vec![None, Some(3), Some(2), Some(0), Some(1), Some(0)],
        fingers: vec![0, 5, 2, 0, 1, 0],
        barre_fret: None,
    };
    assert!(matches!(
        bad_finger.validate(),
        Err(GuitarModelError::InvalidFingerNumber { .. })
    ));

    let single_note = GuitarChordVoicing {
        id: "single".to_string(),
        symbol: "E".to_string(),
        root_pitch_class: 4,
        base_fret: 0,
        frets: vec![Some(0), None, None, None, None, None],
        fingers: vec![0, 0, 0, 0, 0, 0],
        barre_fret: None,
    };
    assert!(matches!(
        single_note.validate(),
        Err(GuitarModelError::EmptyVoicingSoundingStrings)
    ));
}

#[test]
fn persistence_legacy_project_fallback_and_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let mut project = test_project()?;
    let default_loaded = load_guitar_tab_state(&project)?;
    assert_eq!(default_loaded, GuitarTabStudioProjectState::default());
    assert_eq!(
        default_loaded.schema_version,
        GUITAR_TAB_STUDIO_SCHEMA_VERSION
    );

    let mut state = GuitarTabStudioProjectState::default();
    state.track_configs.insert(
        "lead_guitar".to_string(),
        StringTuningProfile::from_preset(GuitarTuningPreset::SevenStringDropA).with_capo(2)?,
    );
    state.track_configs.insert(
        "bass_track".to_string(),
        StringTuningProfile::from_preset(GuitarTuningPreset::BassFiveStandard),
    );
    let custom_v = GuitarChordVoicing {
        id: "custom_em9".to_string(),
        symbol: "Em7".to_string(),
        root_pitch_class: 4,
        base_fret: 0,
        frets: vec![Some(0), Some(2), Some(0), Some(0), Some(0), Some(0)],
        fingers: vec![0, 2, 0, 0, 0, 0],
        barre_fret: None,
    };
    state.custom_voicings.insert(custom_v.id.clone(), custom_v);

    save_guitar_tab_state(&mut project, &state)?;
    assert!(
        project
            .extra_fields
            .contains_key(GUITAR_TAB_STUDIO_EXTRA_KEY)
    );
    let reloaded = load_guitar_tab_state(&project)?;
    assert_eq!(reloaded, state);

    let encoded = encode_guitar_tab_state_json(&state)?;
    let decoded = decode_guitar_tab_state_json(&encoded)?;
    assert_eq!(decoded, state);
    Ok(())
}

#[test]
fn persistence_corrupt_json_and_invalid_state_return_err_without_panic()
-> Result<(), Box<dyn std::error::Error>> {
    let mut project = test_project()?;
    project.extra_fields.insert(
        GUITAR_TAB_STUDIO_EXTRA_KEY.to_string(),
        serde_json::json!({ "schema_version": "not_a_number" }),
    );
    assert!(matches!(
        load_guitar_tab_state(&project),
        Err(GuitarModelError::SerializationFailed { .. })
    ));

    project.extra_fields.insert(
        GUITAR_TAB_STUDIO_EXTRA_KEY.to_string(),
        serde_json::json!({
            "schema_version": 99,
            "track_configs": {},
            "custom_voicings": {}
        }),
    );
    assert!(matches!(
        load_guitar_tab_state(&project),
        Err(GuitarModelError::UnsupportedSchemaVersion { version: 99 })
    ));

    assert!(matches!(
        decode_guitar_tab_state_json("{corrupt json"),
        Err(GuitarModelError::SerializationFailed { .. })
    ));

    let mut mismatched = GuitarTabStudioProjectState::default();
    let voicing = GuitarChordVoicing {
        id: "actual_id".to_string(),
        symbol: "C".to_string(),
        root_pitch_class: 0,
        base_fret: 0,
        frets: vec![None, Some(3), Some(2), Some(0), Some(1), Some(0)],
        fingers: vec![0, 3, 2, 0, 1, 0],
        barre_fret: None,
    };
    mismatched
        .custom_voicings
        .insert("wrong_key".to_string(), voicing);
    assert!(matches!(
        save_guitar_tab_state(&mut project, &mismatched),
        Err(GuitarModelError::CustomVoicingKeyMismatch { .. })
    ));
    Ok(())
}

#[test]
fn persistence_canonical_hash_deterministic_across_ten_runs()
-> Result<(), Box<dyn std::error::Error>> {
    let build_state = |reverse: bool| -> Result<GuitarTabStudioProjectState, GuitarModelError> {
        let mut tracks = BTreeMap::new();
        let pairs = [
            (
                "track_a",
                StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix),
            ),
            (
                "track_b",
                StringTuningProfile::from_preset(GuitarTuningPreset::EightStringStandard),
            ),
            (
                "track_c",
                StringTuningProfile::from_preset(GuitarTuningPreset::BassSixStandard),
            ),
        ];
        if reverse {
            for (k, v) in pairs.into_iter().rev() {
                tracks.insert(k.to_string(), v);
            }
        } else {
            for (k, v) in pairs {
                tracks.insert(k.to_string(), v);
            }
        }
        Ok(GuitarTabStudioProjectState {
            schema_version: GUITAR_TAB_STUDIO_SCHEMA_VERSION,
            track_configs: tracks,
            custom_voicings: BTreeMap::new(),
        })
    };

    let reference = build_state(false)?;
    let expected_fnv = reference.canonical_fnv1a_64()?;
    let expected_sha = reference.canonical_sha256_hex()?;
    assert_eq!(expected_sha.len(), 64);

    for run in 0..10 {
        let state = build_state(run % 2 == 1)?;
        assert_eq!(state.canonical_fnv1a_64()?, expected_fnv);
        assert_eq!(state.canonical_sha256_hex()?, expected_sha);
    }
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/guitar_fretboard_model");
    let slash_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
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
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let content = fs::read_to_string(&path)?;
        assert!(
            !content.contains(slash_comment),
            "{file_name} contains line comment"
        );
        assert!(
            !content.contains(block_comment),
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
            "{file_name} violates determinism policy"
        );
        assert!(
            !content.contains(pat_hs),
            "{file_name} violates determinism policy"
        );
        assert!(
            !content.contains(call_uw),
            "{file_name} violates zero-unwrap policy"
        );
        assert!(
            !content.contains(call_ex),
            "{file_name} violates zero-expect policy"
        );
        assert!(
            !content.contains(call_pn),
            "{file_name} violates zero-panic policy"
        );
        assert!(
            !content.contains(call_td),
            "{file_name} violates zero-todo policy"
        );
        assert!(
            !content.contains(call_ui),
            "{file_name} violates zero-unimplemented policy"
        );
    }
    assert_eq!(checked_files, 7);
    Ok(())
}
