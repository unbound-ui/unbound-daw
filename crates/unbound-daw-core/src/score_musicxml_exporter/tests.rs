use super::*;

fn sample_score() -> MusicXmlScore {
    let mut extra_credits = BTreeMap::new();
    extra_credits.insert("edition".to_string(), "总谱出版版 & 校对 <v1>".to_string());

    let mut m1_dynamics = BTreeMap::new();
    m1_dynamics.insert(0, MusicXmlDynamic::Mf);

    let mut m2_dynamics = BTreeMap::new();
    m2_dynamics.insert(0, MusicXmlDynamic::F);

    let violin = MusicXmlPart {
        part_id: "P1".to_string(),
        part_name: "第一小提琴".to_string(),
        part_abbreviation: "Vln. I".to_string(),
        instrument_name: "Violin".to_string(),
        midi_channel: 1,
        midi_program: 41,
        transpose: None,
        measures: vec![
            MusicXmlMeasure {
                number: 1,
                implicit: false,
                divisions: Some(4),
                key_signature: Some(MusicXmlKeySignature {
                    fifths: 2,
                    mode: MusicXmlKeyMode::Major,
                }),
                time_signature: Some(MusicXmlTimeSignature {
                    beats: 4,
                    beat_type: 4,
                }),
                clef: Some(MusicXmlClef::treble()),
                transpose: None,
                dynamics: m1_dynamics,
                notes: vec![
                    MusicXmlNote {
                        pitch: Some(MusicXmlPitch {
                            step: MusicXmlStep::D,
                            alter: 0,
                            octave: 5,
                        }),
                        duration: 4,
                        voice: 1,
                        staff: 1,
                        note_type: MusicXmlNoteType::Quarter,
                        dots: 0,
                        is_chord: false,
                        accidental: None,
                        stem: Some(MusicXmlStem::Down),
                        tie: None,
                        slurs: vec![MusicXmlSlurMark {
                            kind: MusicXmlSlurKind::Start,
                            number: 1,
                        }],
                        lyric_text: Some("晨光 & 微风".to_string()),
                    },
                    MusicXmlNote {
                        pitch: Some(MusicXmlPitch {
                            step: MusicXmlStep::F,
                            alter: 1,
                            octave: 5,
                        }),
                        duration: 4,
                        voice: 1,
                        staff: 1,
                        note_type: MusicXmlNoteType::Quarter,
                        dots: 0,
                        is_chord: true,
                        accidental: Some(MusicXmlAccidental::Sharp),
                        stem: Some(MusicXmlStem::Down),
                        tie: None,
                        slurs: Vec::new(),
                        lyric_text: None,
                    },
                    MusicXmlNote {
                        pitch: Some(MusicXmlPitch {
                            step: MusicXmlStep::A,
                            alter: 0,
                            octave: 5,
                        }),
                        duration: 8,
                        voice: 1,
                        staff: 1,
                        note_type: MusicXmlNoteType::Half,
                        dots: 0,
                        is_chord: false,
                        accidental: None,
                        stem: Some(MusicXmlStem::Down),
                        tie: Some(MusicXmlTieMark::Start),
                        slurs: vec![MusicXmlSlurMark {
                            kind: MusicXmlSlurKind::Stop,
                            number: 1,
                        }],
                        lyric_text: None,
                    },
                ],
            },
            MusicXmlMeasure {
                number: 2,
                implicit: false,
                divisions: None,
                key_signature: None,
                time_signature: None,
                clef: None,
                transpose: None,
                dynamics: m2_dynamics,
                notes: vec![
                    MusicXmlNote {
                        pitch: Some(MusicXmlPitch {
                            step: MusicXmlStep::A,
                            alter: 0,
                            octave: 5,
                        }),
                        duration: 8,
                        voice: 1,
                        staff: 1,
                        note_type: MusicXmlNoteType::Half,
                        dots: 0,
                        is_chord: false,
                        accidental: None,
                        stem: Some(MusicXmlStem::Down),
                        tie: Some(MusicXmlTieMark::Stop),
                        slurs: Vec::new(),
                        lyric_text: None,
                    },
                    MusicXmlNote {
                        pitch: None,
                        duration: 8,
                        voice: 1,
                        staff: 1,
                        note_type: MusicXmlNoteType::Half,
                        dots: 0,
                        is_chord: false,
                        accidental: None,
                        stem: None,
                        tie: None,
                        slurs: Vec::new(),
                        lyric_text: None,
                    },
                ],
            },
        ],
    };

    let clarinet = MusicXmlPart {
        part_id: "P2".to_string(),
        part_name: "降B调单簧管".to_string(),
        part_abbreviation: "Cl. (Bb)".to_string(),
        instrument_name: "Clarinet in Bb".to_string(),
        midi_channel: 2,
        midi_program: 72,
        transpose: Some(MusicXmlTranspose {
            diatonic: -1,
            chromatic: -2,
            octave_change: 0,
        }),
        measures: vec![MusicXmlMeasure {
            number: 1,
            implicit: true,
            divisions: Some(4),
            key_signature: Some(MusicXmlKeySignature {
                fifths: 4,
                mode: MusicXmlKeyMode::Major,
            }),
            time_signature: Some(MusicXmlTimeSignature {
                beats: 3,
                beat_type: 4,
            }),
            clef: Some(MusicXmlClef {
                sign: MusicXmlClefSign::G,
                line: 2,
                octave_change: -1,
            }),
            transpose: None,
            dynamics: BTreeMap::new(),
            notes: vec![MusicXmlNote {
                pitch: Some(MusicXmlPitch {
                    step: MusicXmlStep::C,
                    alter: 0,
                    octave: 4,
                }),
                duration: 12,
                voice: 1,
                staff: 1,
                note_type: MusicXmlNoteType::Half,
                dots: 1,
                is_chord: false,
                accidental: Some(MusicXmlAccidental::Natural),
                stem: Some(MusicXmlStem::Up),
                tie: None,
                slurs: Vec::new(),
                lyric_text: None,
            }],
        }],
    };

    MusicXmlScore {
        metadata: MusicXmlScoreMetadata {
            work_title: "春日序曲 <D大调>".to_string(),
            movement_title: "第一乐章".to_string(),
            composer: "作曲家 A & B".to_string(),
            arranger: "编曲者".to_string(),
            copyright: "Copyright © 2027".to_string(),
            encoding_software: "Unbound-DAW".to_string(),
            encoding_date: "2027-01-01".to_string(),
            divisions_per_quarter: 4,
            tempo_bpm: Some(120),
            extra_credits,
        },
        parts: vec![violin, clarinet],
    }
}

#[test]
fn export_full_score_serializes_metadata_and_elements() -> Result<(), Box<dyn Error>> {
    let score = sample_score();
    let bundle = export_full_score(&score)?;
    verify_export_bundle(&bundle)?;

    assert!(
        bundle
            .xml
            .starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>")
    );
    assert!(bundle.xml.contains("<score-partwise version=\"4.0\">"));
    assert!(
        bundle
            .xml
            .contains("<work-title>春日序曲 &lt;D大调&gt;</work-title>")
    );
    assert!(
        bundle
            .xml
            .contains("<creator type=\"composer\">作曲家 A &amp; B</creator>")
    );
    assert!(bundle.xml.contains("<per-minute>120</per-minute>"));
    assert!(bundle.xml.contains("<score-part id=\"P1\">"));
    assert!(bundle.xml.contains("<score-part id=\"P2\">"));
    assert!(bundle.xml.contains("<chord/>"));
    assert!(bundle.xml.contains("<tie type=\"start\"/>"));
    assert!(bundle.xml.contains("<tie type=\"stop\"/>"));
    assert!(bundle.xml.contains("<slur type=\"start\" number=\"1\"/>"));
    assert!(bundle.xml.contains("<slur type=\"stop\" number=\"1\"/>"));
    assert!(bundle.xml.contains("<mf/>"));
    assert!(bundle.xml.contains("<f/>"));
    assert!(bundle.xml.contains("<text>晨光 &amp; 微风</text>"));
    assert!(bundle.xml.contains("<chromatic>-2</chromatic>"));
    assert!(bundle.xml.contains("implicit=\"yes\""));
    assert!(
        bundle
            .xml
            .contains("<clef-octave-change>-1</clef-octave-change>")
    );
    assert!(bundle.xml.contains("<dot/>"));
    assert!(bundle.xml.contains("<rest/>"));

    assert_eq!(bundle.digest.part_count, 2);
    assert_eq!(bundle.digest.measure_count, 3);
    assert_eq!(bundle.digest.note_count, 5);
    assert_eq!(bundle.digest.rest_count, 1);
    assert_eq!(bundle.digest.tie_pair_count, 1);
    assert_eq!(bundle.digest.slur_pair_count, 1);
    assert_eq!(bundle.digest.dynamic_count, 2);
    assert_eq!(bundle.digest.algorithm, "SHA-256");
    assert_eq!(bundle.digest.sha256_hex.len(), 64);
    assert_eq!(bundle.digest.fnv1a64_hex.len(), 16);
    Ok(())
}

#[test]
fn export_is_byte_deterministic() -> Result<(), Box<dyn Error>> {
    let score = sample_score();
    let first = export_full_score(&score)?;
    let second = export_full_score(&score)?;
    assert_eq!(first.xml, second.xml);
    assert_eq!(first.digest, second.digest);
    Ok(())
}

#[test]
fn export_single_part_filters_correctly() -> Result<(), Box<dyn Error>> {
    let score = sample_score();
    let bundle = export_single_part(&score, "P2")?;
    verify_export_bundle(&bundle)?;

    assert_eq!(bundle.digest.part_count, 1);
    assert!(bundle.xml.contains("<score-part id=\"P2\">"));
    assert!(!bundle.xml.contains("<score-part id=\"P1\">"));
    assert!(bundle.suggested_filename.ends_with("_P2.musicxml"));
    Ok(())
}

#[test]
fn export_single_part_missing_returns_chinese_error() {
    let score = sample_score();
    let err = export_single_part(&score, "P99");
    assert_eq!(err, Err(MusicXmlError::PartNotFound("P99".to_string())));
    if let Err(e) = err {
        assert!(e.to_string().contains("未找到指定的分谱声部"));
    }
}

#[test]
fn escaping_and_control_char_guard() -> Result<(), Box<dyn Error>> {
    let escaped = escape_xml_attr("a & b < c > d \"e\" 'f'")?;
    assert_eq!(
        escaped,
        "a &amp; b &lt; c &gt; d &quot;e&quot; &apos;f&apos;"
    );

    let text = escape_xml_text("a & b < c > d \"e\"")?;
    assert_eq!(text, "a &amp; b &lt; c &gt; d \"e\"");

    let bad = escape_xml_text("bad\u{0007}char");
    assert_eq!(bad, Err(MusicXmlError::ForbiddenControlChar(0x07)));
    Ok(())
}

#[test]
fn sanitize_filename_blocks_path_traversal() {
    let safe = sanitize_export_filename("../../etc/passwd: 协奏曲?", "P1/../");
    assert!(!safe.contains('/'));
    assert!(!safe.contains('\\'));
    assert!(!safe.contains(".."));
    assert!(safe.ends_with(".musicxml"));
}

#[test]
fn validate_rejects_unclosed_tie_and_dangling_slur() {
    let mut score = sample_score();
    score.parts[0].measures[1].notes[0].tie = None;
    let tie_err = export_full_score(&score);
    assert_eq!(
        tie_err,
        Err(MusicXmlError::UnclosedTie {
            part_id: "P1".to_string(),
            voice: 1
        })
    );

    let mut score2 = sample_score();
    score2.parts[0].measures[0].notes[0].slurs.clear();
    let slur_err = export_full_score(&score2);
    assert_eq!(
        slur_err,
        Err(MusicXmlError::UnexpectedSlurStop {
            part_id: "P1".to_string(),
            number: 1
        })
    );
}

#[test]
fn validate_rejects_invalid_metadata_and_harmony_bounds() {
    let mut empty_title = sample_score();
    empty_title.metadata.work_title = "   ".to_string();
    assert_eq!(validate_score(&empty_title), Err(MusicXmlError::EmptyTitle));

    let mut bad_tempo = sample_score();
    bad_tempo.metadata.tempo_bpm = Some(400);
    assert_eq!(
        validate_score(&bad_tempo),
        Err(MusicXmlError::InvalidTempo(400))
    );

    let mut bad_ts = sample_score();
    bad_ts.parts[0].measures[0].time_signature = Some(MusicXmlTimeSignature {
        beats: 4,
        beat_type: 3,
    });
    assert_eq!(
        validate_score(&bad_ts),
        Err(MusicXmlError::InvalidTimeSignature {
            beats: 4,
            beat_type: 3
        })
    );

    let mut bad_key = sample_score();
    bad_key.parts[0].measures[0].key_signature = Some(MusicXmlKeySignature {
        fifths: 9,
        mode: MusicXmlKeyMode::Major,
    });
    assert_eq!(
        validate_score(&bad_key),
        Err(MusicXmlError::InvalidKeyFifths(9))
    );
}

#[test]
fn sha256_matches_standard_vector() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn verify_export_bundle_detects_tampering() -> Result<(), Box<dyn Error>> {
    let score = sample_score();
    let mut bundle = export_full_score(&score)?;
    bundle.xml = bundle.xml.replace("<mf/>", "<ff/>");
    let res = verify_export_bundle(&bundle);
    assert!(matches!(res, Err(MusicXmlError::DigestMismatch { .. })));
    Ok(())
}

#[test]
fn verify_musicxml_well_formed_rejects_broken_tags() {
    let bad = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><score-partwise version=\"4.0\"><work></score-partwise>";
    assert!(matches!(
        verify_musicxml_well_formed(bad),
        Err(MusicXmlError::MalformedXml(_))
    ));
}
