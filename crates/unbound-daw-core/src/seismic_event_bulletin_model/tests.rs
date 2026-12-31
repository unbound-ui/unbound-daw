use super::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn sample_nominal_entry(event_id: u64, kind: SourceEventKind) -> InfrasoundEventEntry {
    InfrasoundEventEntry {
        event_id,
        station_id: String::from("IS01"),
        arrival_timestamp_ms: 1_767_160_800_000 + event_id * 1000,
        duration_ms: 2500,
        back_azimuth_deg: 120.0,
        slowness_s_per_km: 2.9,
        apparent_velocity_mps: 1000.0 / 2.9,
        dominant_freq_hz: 1.5,
        peak_pressure_pa: 1.8,
        coherence_score: 0.45,
        stalta_peak_ratio: 2.8,
        kind,
        review_state: BulletinReviewState::PendingReview,
        reviewer_note_zh: String::from("待人工复核"),
    }
}

fn contains_identifier_token(source: &str, keyword: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = source[start..].find(keyword) {
        let abs_start = start + pos;
        let abs_end = abs_start + keyword.len();
        let prev_is_ident = source[..abs_start]
            .chars()
            .next_back()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        let next_is_ident = source[abs_end..]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        if !prev_is_ident && !next_is_ident {
            return true;
        }
        start = abs_end;
    }
    false
}

#[test]
fn slowness_and_azimuth_math() -> Result<(), BulletinError> {
    let velocity = slowness_to_apparent_velocity_mps(2.9)?;
    assert!((velocity - 344.83).abs() < 0.1);

    assert_eq!(angular_diff_deg(355.0, 5.0), 10.0);
    assert_eq!(angular_diff_deg(5.0, 355.0), 10.0);
    assert_eq!(angular_diff_deg(90.0, 90.0), 0.0);
    assert_eq!(angular_diff_deg(0.0, 180.0), 180.0);
    assert_eq!(angular_diff_deg(-10.0, 10.0), 20.0);

    for bad in [
        0.0_f32,
        -2.5_f32,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let err = slowness_to_apparent_velocity_mps(bad);
        assert!(err.is_err());
        if let Err(detail) = err {
            assert_eq!(detail.code, "INVALID_SLOWNESS");
            assert!(!detail.message_zh.is_empty());
            assert!(detail.message_zh.chars().any(|ch| !ch.is_ascii()));
        }
    }
    Ok(())
}

#[test]
fn bulletin_alert_and_summary() -> Result<(), BulletinError> {
    let threshold = BulletinAlertThreshold::default();

    let nominal = sample_nominal_entry(1, SourceEventKind::MicrobaromSwell);
    assert!(evaluate_bulletin_alerts(&nominal, &threshold).is_empty());

    let mut surge = sample_nominal_entry(2, SourceEventKind::BolideAirburst);
    surge.peak_pressure_pa = 8.4;
    let surge_alerts = evaluate_bulletin_alerts(&surge, &threshold);
    assert_eq!(surge_alerts.len(), 1);
    assert_eq!(surge_alerts[0].kind, BulletinAlertKind::HighAmplitudeSurge);

    let mut coherent = sample_nominal_entry(3, SourceEventKind::VolcanicEruption);
    coherent.coherence_score = 0.88;
    coherent.stalta_peak_ratio = 6.2;
    let coherent_alerts = evaluate_bulletin_alerts(&coherent, &threshold);
    assert_eq!(coherent_alerts.len(), 1);
    assert_eq!(
        coherent_alerts[0].kind,
        BulletinAlertKind::SustainedCoherentWave
    );

    let mut dropout = sample_nominal_entry(4, SourceEventKind::UnknownTransient);
    dropout.duration_ms = 0;
    let dropout_alerts = evaluate_bulletin_alerts(&dropout, &threshold);
    assert_eq!(dropout_alerts.len(), 1);
    assert_eq!(dropout_alerts[0].kind, BulletinAlertKind::StationDropout);

    let mut abnormal_slow = sample_nominal_entry(5, SourceEventKind::TectonicQuake);
    abnormal_slow.slowness_s_per_km = 1.1;
    let slow_alerts = evaluate_bulletin_alerts(&abnormal_slow, &threshold);
    assert_eq!(slow_alerts.len(), 1);
    assert_eq!(slow_alerts[0].kind, BulletinAlertKind::AbnormalSlowness);

    let mut entries = BTreeMap::new();
    entries.insert(1, nominal);
    entries.insert(2, surge);
    entries.insert(3, coherent);
    entries.insert(4, dropout);
    entries.insert(5, abnormal_slow);
    entries.insert(
        6,
        sample_nominal_entry(6, SourceEventKind::ControlledExplosion),
    );
    entries.insert(
        7,
        sample_nominal_entry(7, SourceEventKind::VolcanicEruption),
    );

    let summary = summarize_by_kind(&entries);
    let total: usize = summary.values().sum();
    assert_eq!(total, entries.len());
    assert_eq!(summary.get(&SourceEventKind::VolcanicEruption), Some(&2));
    assert_eq!(summary.get(&SourceEventKind::BolideAirburst), Some(&1));
    assert_eq!(summary.get(&SourceEventKind::ControlledExplosion), Some(&1));
    assert_eq!(summary.get(&SourceEventKind::TectonicQuake), Some(&1));
    assert_eq!(summary.get(&SourceEventKind::MicrobaromSwell), Some(&1));
    assert_eq!(summary.get(&SourceEventKind::UnknownTransient), Some(&1));

    let mut bulletin = SeismicEventBulletin::new(threshold);
    bulletin.upsert_entry(sample_nominal_entry(10, SourceEventKind::VolcanicEruption))?;
    let digest_before = bulletin.checksum_fnv1a64;
    assert_ne!(digest_before, 0);
    bulletin.update_review_state(
        10,
        BulletinReviewState::ConfirmedEvent,
        String::from("已确认符合火山喷发特征"),
    )?;
    assert_ne!(bulletin.checksum_fnv1a64, digest_before);
    assert_eq!(
        EVENT_BULLETIN_EXTRA_FIELD_KEY,
        "infrasound.event_bulletin.v1"
    );
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("seismic_event_bulletin_model");
    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "/", "/"),
        concat!("/", "/", "!"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ext", "ern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("exp", "ect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimp", "lemented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let reserved_kw = concat!("g", "en");

    let mut checked_files = 0usize;
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let content = fs::read_to_string(&path)?;
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "发现禁用片段 {token} 于文件 {}",
                path.display()
            );
        }
        assert!(
            !contains_identifier_token(&content, reserved_kw),
            "发现保留关键字标识符 {reserved_kw} 于文件 {}",
            path.display()
        );
    }
    assert_eq!(checked_files, 4);
    Ok(())
}
