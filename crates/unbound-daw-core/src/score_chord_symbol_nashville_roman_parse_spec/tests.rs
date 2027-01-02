use super::*;
use std::collections::BTreeSet;

fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "预期成功但返回错误：{e}");
            loop {}
        }
    }
}

fn c_major() -> KeySignature {
    must_ok(KeySignature::new(
        PitchClassSpelling::new(PitchLetter::C, Accidental::Natural),
        KeyMode::Major,
    ))
}

fn d_major() -> KeySignature {
    must_ok(KeySignature::new(
        PitchClassSpelling::new(PitchLetter::D, Accidental::Natural),
        KeyMode::Major,
    ))
}

fn f_major() -> KeySignature {
    must_ok(KeySignature::new(
        PitchClassSpelling::new(PitchLetter::F, Accidental::Natural),
        KeyMode::Major,
    ))
}

fn g_major() -> KeySignature {
    must_ok(KeySignature::new(
        PitchClassSpelling::new(PitchLetter::G, Accidental::Natural),
        KeyMode::Major,
    ))
}

fn e_flat_major() -> KeySignature {
    must_ok(KeySignature::new(
        PitchClassSpelling::new(PitchLetter::E, Accidental::Flat),
        KeyMode::Major,
    ))
}

#[test]
fn parse_basic_pop_and_jazz_chords() {
    let cmaj7 = must_ok(parse_chord_symbol("Cmaj7"));
    assert_eq!(cmaj7.root.format_ascii(), "C");
    assert_eq!(cmaj7.quality, ChordQuality::Major7);
    assert_eq!(cmaj7.pitch_classes(), BTreeSet::from([0, 4, 7, 11]));

    let g13 = must_ok(parse_chord_symbol("G13"));
    assert_eq!(g13.root.format_ascii(), "G");
    assert_eq!(g13.quality, ChordQuality::Dominant);
    assert_eq!(g13.highest_extension, Some(ExtensionDegree::Thirteenth));
    assert_eq!(g13.pitch_classes(), BTreeSet::from([0, 2, 4, 5, 7, 9, 11]));

    let dm9 = must_ok(parse_chord_symbol("Dm9"));
    assert_eq!(dm9.root.format_ascii(), "D");
    assert_eq!(dm9.quality, ChordQuality::Minor7);
    assert_eq!(dm9.highest_extension, Some(ExtensionDegree::Ninth));
    assert_eq!(dm9.pitch_classes(), BTreeSet::from([0, 2, 4, 5, 9]));

    let fm11 = must_ok(parse_chord_symbol("F#m11"));
    assert_eq!(fm11.root.format_ascii(), "F#");
    assert_eq!(fm11.highest_extension, Some(ExtensionDegree::Eleventh));
}

#[test]
fn parse_alterations_suspensions_and_slash_bass() {
    let altered = must_ok(parse_chord_symbol("G7#5b9"));
    assert_eq!(altered.quality, ChordQuality::Dominant);
    assert!(
        altered
            .alterations
            .contains(&Alteration::new(5, Accidental::Sharp))
    );
    assert!(
        altered
            .alterations
            .contains(&Alteration::new(9, Accidental::Flat))
    );
    assert!(altered.pitch_classes().contains(&3));
    assert!(altered.pitch_classes().contains(&8));
    assert!(!altered.pitch_classes().contains(&2));

    let sus4 = must_ok(parse_chord_symbol("D7sus4/A"));
    assert_eq!(sus4.suspension, Some(Suspension::Sus4));
    assert_eq!(
        sus4.bass,
        Some(PitchClassSpelling::new(PitchLetter::A, Accidental::Natural))
    );
    assert_eq!(sus4.pitch_classes(), BTreeSet::from([0, 2, 7, 9]));

    let sus2 = must_ok(parse_chord_symbol("Csus2"));
    assert_eq!(sus2.suspension, Some(Suspension::Sus2));
    assert_eq!(sus2.pitch_classes(), BTreeSet::from([0, 2, 7]));

    let slash = must_ok(parse_chord_symbol("Cmaj9/E"));
    assert_eq!(slash.format_canonical(), "Cmaj9/E");
    assert_eq!(
        slash.bass,
        Some(PitchClassSpelling::new(PitchLetter::E, Accidental::Natural))
    );
}

#[test]
fn parse_parenthesized_alterations_and_add_tones() {
    let chord = must_ok(parse_chord_symbol("C7(#9,b13)"));
    assert!(
        chord
            .alterations
            .contains(&Alteration::new(9, Accidental::Sharp))
    );
    assert!(
        chord
            .alterations
            .contains(&Alteration::new(13, Accidental::Flat))
    );

    let added = must_ok(parse_chord_symbol("Cadd9"));
    assert!(
        added
            .added_tones
            .contains(&AddedTone::new(9, Accidental::Natural))
    );
    assert_eq!(added.pitch_classes(), BTreeSet::from([0, 2, 4, 7]));

    let omit = must_ok(parse_chord_symbol("C(no3)"));
    assert_eq!(omit.pitch_classes(), BTreeSet::from([0, 7]));
}

#[test]
fn parse_error_diagnostics_in_chinese() {
    assert!(parse_chord_symbol("").is_err());
    assert!(parse_chord_symbol("H7").is_err());
    assert!(parse_chord_symbol("C/Z").is_err());
    assert!(parse_chord_symbol("C7#5b5").is_err());
    assert!(parse_chord_symbol("C7(#9").is_err());
    assert!(parse_chord_symbol("C/E/G").is_err());

    if let Err(err) = parse_chord_symbol("C7#5b5") {
        assert_eq!(err.kind, ChordSpecErrorKind::ConflictingAlteration);
        assert!(err.message.contains("冲突"));
    }
    if let Err(err) = parse_chord_symbol("") {
        assert_eq!(err.kind, ChordSpecErrorKind::EmptyInput);
        assert!(err.message.contains("不能为空"));
    }
}

#[test]
fn roman_numeral_analysis_and_secondary_dominant() {
    let c = c_major();

    let d7 = must_ok(parse_chord_symbol("D7"));
    let roman_d7 = must_ok(analyze_roman_numeral(&d7, c));
    assert_eq!(roman_d7.format_canonical(), "V7/V");
    assert_eq!(roman_d7.secondary_target, Some(RomanDegree::Five));

    let e7 = must_ok(parse_chord_symbol("E7"));
    let roman_e7 = must_ok(analyze_roman_numeral(&e7, c));
    assert_eq!(roman_e7.format_canonical(), "V7/vi");

    let dm7 = must_ok(parse_chord_symbol("Dm7"));
    let roman_dm7 = must_ok(analyze_roman_numeral(&dm7, c));
    assert_eq!(roman_dm7.format_canonical(), "ii7");

    let cmaj7 = must_ok(parse_chord_symbol("Cmaj7"));
    let roman_cmaj7 = must_ok(analyze_roman_numeral(&cmaj7, c));
    assert_eq!(roman_cmaj7.format_canonical(), "Imaj7");

    let roundtrip = must_ok(roman_to_chord(&roman_d7, c));
    assert_eq!(roundtrip.format_canonical(), "D7");

    let parsed_roman = must_ok(parse_roman_numeral("V7/V"));
    assert_eq!(parsed_roman.secondary_target, Some(RomanDegree::Five));
    let resolved = must_ok(roman_to_chord(&parsed_roman, g_major()));
    assert_eq!(resolved.format_canonical(), "A7");
}

#[test]
fn nashville_bidirectional_conversion() {
    let c = c_major();
    let f = f_major();

    let dm7 = must_ok(parse_chord_symbol("Dm7"));
    let nns = must_ok(chord_to_nashville(&dm7, c));
    assert_eq!(nns.format_canonical(), "2m7");

    let resolved_in_f = must_ok(nashville_to_chord(&nns, f));
    assert_eq!(resolved_in_f.format_canonical(), "Gm7");

    let parsed_nns = must_ok(parse_nashville("1maj7"));
    let c_maj7 = must_ok(nashville_to_chord(&parsed_nns, c));
    assert_eq!(c_maj7.format_canonical(), "Cmaj7");

    let nns_slash = must_ok(parse_nashville("1/3"));
    let c_over_e = must_ok(nashville_to_chord(&nns_slash, c));
    assert_eq!(c_over_e.format_canonical(), "C/E");

    let nns_sec = must_ok(parse_nashville("57/5"));
    assert_eq!(nns_sec.secondary_target, Some(5));
    let d7_in_c = must_ok(nashville_to_chord(&nns_sec, c));
    assert_eq!(d7_in_c.format_canonical(), "D7");
}

#[test]
fn lossless_cross_key_transposition_and_respelling() {
    let c = c_major();
    let d = d_major();
    let eb = e_flat_major();

    let prog = ["Cmaj7", "Am7", "Dm9", "G13", "F/A", "D7"];
    let in_d = must_ok(transpose_progression(&prog, c, d));
    let labels_d: Vec<String> = in_d.iter().map(ChordSymbol::format_canonical).collect();
    assert_eq!(labels_d, vec!["Dmaj7", "Bm7", "Em9", "A13", "G/B", "E7"]);

    let in_eb = must_ok(transpose_progression(&prog, c, eb));
    let labels_eb: Vec<String> = in_eb.iter().map(ChordSymbol::format_canonical).collect();
    assert_eq!(
        labels_eb,
        vec!["Ebmaj7", "Cm7", "Fm9", "Bb13", "Ab/C", "F7"]
    );

    let back_to_c = in_eb
        .iter()
        .map(|ch| must_ok(ch.transpose_between_keys(eb, c)).format_canonical())
        .collect::<Vec<_>>();
    assert_eq!(back_to_c, prog);
}

#[test]
fn key_signature_and_progression_inventory() {
    let ks = must_ok(KeySignature::from_fifths(-3, KeyMode::Major));
    assert_eq!(ks.tonic.format_ascii(), "Eb");
    assert_eq!(ks.fifths(), Some(-3));
    assert!(ks.prefer_flats);
    assert!(KeySignature::from_fifths(8, KeyMode::Major).is_err());

    let analysis = must_ok(analyze_progression(
        &["Cmaj7", "D7", "G7", "Cmaj7"],
        c_major(),
    ));
    assert_eq!(analysis.len(), 4);
    assert_eq!(analysis[1].1.format_canonical(), "V7/V");
    assert_eq!(analysis[1].2.format_canonical(), "57/5");

    let chords: Vec<ChordSymbol> = analysis.into_iter().map(|(ch, _, _)| ch).collect();
    let inv = build_chord_inventory(&chords);
    assert_eq!(inv.get("Cmaj7"), Some(&2));
    assert_eq!(inv.get("D7"), Some(&1));
    assert_eq!(inv.get("G7"), Some(&1));
}
