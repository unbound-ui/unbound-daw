use super::{
    CueTriggerSource, DMX_CUE_SCHEMA_VERSION, DMX_UNIVERSE_CHANNELS, DmxCueEntry, DmxCueTimeline,
    DmxCueTimelineError, DmxSceneSnapshot, DmxSlotTarget, FadeCurveKind,
};
use std::collections::BTreeMap;

fn sample_timeline() -> DmxCueTimeline {
    let mut scenes = BTreeMap::new();
    scenes.insert(
        1,
        DmxSceneSnapshot {
            scene_id: 1,
            label: String::from("开场暖光"),
            slots: vec![
                DmxSlotTarget {
                    universe_id: 0,
                    channel: 1,
                    value: 255,
                },
                DmxSlotTarget {
                    universe_id: 0,
                    channel: DMX_UNIVERSE_CHANNELS as u16,
                    value: 128,
                },
            ],
        },
    );
    scenes.insert(
        2,
        DmxSceneSnapshot {
            scene_id: 2,
            label: String::from("副歌频闪"),
            slots: vec![DmxSlotTarget {
                universe_id: 1,
                channel: 24,
                value: 200,
            }],
        },
    );

    DmxCueTimeline {
        schema_version: DMX_CUE_SCHEMA_VERSION,
        title: String::from("主舞台灯光秀"),
        ppqn: 480,
        scenes,
        cues: vec![
            DmxCueEntry {
                cue_id: 10,
                number_milli: 1000,
                name: String::from("开场渐亮"),
                start_tick: 480,
                fade_in_ms: 250,
                hold_ms: 500,
                fade_out_ms: 250,
                fade_curve: FadeCurveKind::SCurve,
                trigger: CueTriggerSource::TimelineBeat,
                scene_id: 1,
                pre_wait_ms: 0,
                follow_next: false,
            },
            DmxCueEntry {
                cue_id: 20,
                number_milli: 2000,
                name: String::from("瞬切爆闪"),
                start_tick: 1920,
                fade_in_ms: 0,
                hold_ms: 0,
                fade_out_ms: 0,
                fade_curve: FadeCurveKind::Snap,
                trigger: CueTriggerSource::AudioTransient,
                scene_id: 2,
                pre_wait_ms: 0,
                follow_next: true,
            },
        ],
    }
}

#[test]
fn roundtrip_deterministic_json_preserves_all_fields() {
    let timeline = sample_timeline();
    assert_eq!(timeline.validate(), Ok(()));

    let json_a = timeline.to_deterministic_json();
    let json_b = timeline.to_deterministic_json();
    assert_eq!(json_a, json_b);

    let decoded = DmxCueTimeline::from_deterministic_json(&json_a);
    assert_eq!(decoded, Ok(timeline));
}

#[test]
fn validate_rejects_invalid_channel_zero_and_513() {
    let mut tl_zero = sample_timeline();
    if let Some(scene) = tl_zero.scenes.get_mut(&1) {
        scene.slots.push(DmxSlotTarget {
            universe_id: 2,
            channel: 0,
            value: 64,
        });
    }
    assert_eq!(
        tl_zero.validate(),
        Err(DmxCueTimelineError::InvalidChannel {
            universe_id: 2,
            channel: 0,
        })
    );

    let mut tl_over = sample_timeline();
    if let Some(scene) = tl_over.scenes.get_mut(&1) {
        scene.slots.push(DmxSlotTarget {
            universe_id: 3,
            channel: 513,
            value: 192,
        });
    }
    assert_eq!(
        tl_over.validate(),
        Err(DmxCueTimelineError::InvalidChannel {
            universe_id: 3,
            channel: 513,
        })
    );
}

#[test]
fn validate_rejects_missing_scene_reference() {
    let mut timeline = sample_timeline();
    timeline.cues.push(DmxCueEntry {
        cue_id: 30,
        number_milli: 3000,
        name: String::from("缺失场景 Cue"),
        start_tick: 2400,
        fade_in_ms: 100,
        hold_ms: 200,
        fade_out_ms: 100,
        fade_curve: FadeCurveKind::Linear,
        trigger: CueTriggerSource::Manual,
        scene_id: 999,
        pre_wait_ms: 0,
        follow_next: false,
    });
    assert_eq!(
        timeline.validate(),
        Err(DmxCueTimelineError::MissingScene(999))
    );
}

#[test]
fn validate_rejects_duplicate_cue_id() {
    let mut timeline = sample_timeline();
    let dup = timeline.cues[0].clone();
    timeline.cues.push(dup);
    assert_eq!(
        timeline.validate(),
        Err(DmxCueTimelineError::DuplicateCueId(10))
    );
}

#[test]
fn validate_rejects_unsupported_schema_version() {
    let mut timeline = sample_timeline();
    timeline.schema_version = 99;
    assert_eq!(
        timeline.validate(),
        Err(DmxCueTimelineError::UnsupportedSchemaVersion(99))
    );
}

#[test]
fn from_deterministic_json_rejects_malformed_json() {
    let res = DmxCueTimeline::from_deterministic_json("{not-valid-json");
    assert!(matches!(res, Err(DmxCueTimelineError::InvalidJson(_))));
}

#[test]
fn active_cues_at_tick_hits_exact_boundaries() {
    let timeline = sample_timeline();

    assert!(timeline.active_cues_at_tick(479).is_empty());

    let at_start = timeline.active_cues_at_tick(480);
    assert_eq!(at_start.len(), 1);
    assert_eq!(at_start[0].cue_id, 10);

    let at_last = timeline.active_cues_at_tick(1439);
    assert_eq!(at_last.len(), 1);
    assert_eq!(at_last[0].cue_id, 10);

    assert!(timeline.active_cues_at_tick(1440).is_empty());

    assert!(timeline.active_cues_at_tick(1919).is_empty());
    let at_snap = timeline.active_cues_at_tick(1920);
    assert_eq!(at_snap.len(), 1);
    assert_eq!(at_snap[0].cue_id, 20);
    assert!(timeline.active_cues_at_tick(1921).is_empty());
}
