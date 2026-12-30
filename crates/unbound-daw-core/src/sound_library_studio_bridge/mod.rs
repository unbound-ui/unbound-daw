use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::sample_feature_analyzer::{
    FeatureAnalysisConfig, SampleAudioFeatures, analyze_interleaved_pcm,
};
use crate::sound_library_index::{
    ContentHash, LibraryQuery, MusicalKey, MusicalMode, SOUND_LIBRARY_EXTRA_KEY,
    SOUND_LIBRARY_SCHEMA_VERSION, SampleId, SampleLoopKind, SampleRecord, SampleSortOrder,
    SmartCollection, SoundLibraryError, SoundLibraryState,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundLibraryHealthReport {
    pub valid: bool,
    pub present_in_project: bool,
    pub extra_key: String,
    pub schema_version: u32,
    pub record_count: usize,
    pub smart_collection_count: usize,
    pub favorite_count: usize,
    pub missing_count: usize,
    pub fnv1a_checksum: u64,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnalyzedIngestResult {
    pub sample_id: SampleId,
    pub features: SampleAudioFeatures,
    pub content_hash: ContentHash,
}

#[must_use]
pub fn compute_pcm_content_hash(relative_path: &str, pcm: &[f32]) -> ContentHash {
    let mut out = [0_u8; 32];
    let path_bytes = relative_path.as_bytes();
    for lane in 0..4usize {
        let mut h = 0xcbf2_9ce4_8422_2325_u64 ^ ((lane as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        for &b in path_bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        let step = (pcm.len() / 256).max(1);
        let mut idx = lane;
        while idx < pcm.len() {
            let bits = pcm[idx].to_bits();
            h ^= u64::from(bits);
            h = h.wrapping_mul(0x0100_0000_01b3);
            idx = idx.saturating_add(step);
        }
        let bytes = h.to_le_bytes();
        let base = lane * 8;
        out[base..base + 8].copy_from_slice(&bytes);
    }
    ContentHash::new(out)
}

pub fn compute_sound_library_checksum(state: &SoundLibraryState) -> Result<u64, SoundLibraryError> {
    state.validate()?;
    let payload = serde_json::to_string(state)?;
    Ok(fnv1a_64(payload.as_bytes()))
}

pub fn load_project_sound_library(
    project: &Project,
) -> Result<Option<SoundLibraryState>, SoundLibraryError> {
    if !project.extra_fields.contains_key(SOUND_LIBRARY_EXTRA_KEY) {
        return Ok(None);
    }
    SoundLibraryState::load_from_project_extra(&project.extra_fields).map(Some)
}

#[must_use]
pub fn load_project_sound_library_with_fallback(
    project: &Project,
) -> (SoundLibraryState, Option<SoundLibraryError>) {
    match load_project_sound_library(project) {
        Ok(Some(state)) => (state, None),
        Ok(None) => (SoundLibraryState::new(), None),
        Err(err) => (SoundLibraryState::new(), Some(err)),
    }
}

pub fn save_project_sound_library(
    project: &mut Project,
    state: &SoundLibraryState,
) -> Result<u64, SoundLibraryError> {
    state.validate()?;
    let checksum = compute_sound_library_checksum(state)?;
    state.save_to_project_extra(&mut project.extra_fields)?;
    Ok(checksum)
}

pub fn store_project_sound_library_optional(
    project: &mut Project,
    state: Option<&SoundLibraryState>,
) -> Result<(), SoundLibraryError> {
    match state {
        Some(lib) => {
            lib.validate()?;
            lib.save_to_project_extra(&mut project.extra_fields)
        }
        None => {
            project.extra_fields.remove(SOUND_LIBRARY_EXTRA_KEY);
            Ok(())
        }
    }
}

pub fn project_sound_library_checksum(project: &Project) -> Result<Option<u64>, SoundLibraryError> {
    match load_project_sound_library(project)? {
        Some(state) => Ok(Some(compute_sound_library_checksum(&state)?)),
        None => Ok(None),
    }
}

#[must_use]
pub fn sound_library_health_check(project: &Project) -> SoundLibraryHealthReport {
    let present_in_project = project.extra_fields.contains_key(SOUND_LIBRARY_EXTRA_KEY);
    match load_project_sound_library(project) {
        Ok(Some(state)) => {
            let checksum = compute_sound_library_checksum(&state).unwrap_or(0);
            let missing_count = state.records.values().filter(|r| r.missing).count();
            SoundLibraryHealthReport {
                valid: checksum != 0,
                present_in_project,
                extra_key: SOUND_LIBRARY_EXTRA_KEY.to_owned(),
                schema_version: state.schema_version,
                record_count: state.records.len(),
                smart_collection_count: state.smart_collections.len(),
                favorite_count: state.favorites.len(),
                missing_count,
                fnv1a_checksum: checksum,
                error_message: None,
            }
        }
        Ok(None) => SoundLibraryHealthReport {
            valid: true,
            present_in_project: false,
            extra_key: SOUND_LIBRARY_EXTRA_KEY.to_owned(),
            schema_version: SOUND_LIBRARY_SCHEMA_VERSION,
            record_count: 0,
            smart_collection_count: 0,
            favorite_count: 0,
            missing_count: 0,
            fnv1a_checksum: 0,
            error_message: None,
        },
        Err(err) => SoundLibraryHealthReport {
            valid: false,
            present_in_project,
            extra_key: SOUND_LIBRARY_EXTRA_KEY.to_owned(),
            schema_version: SOUND_LIBRARY_SCHEMA_VERSION,
            record_count: 0,
            smart_collection_count: 0,
            favorite_count: 0,
            missing_count: 0,
            fnv1a_checksum: 0,
            error_message: Some(err.to_string()),
        },
    }
}

#[derive(Debug, Clone)]
pub struct SampleIngestRequest<'a> {
    pub relative_path: &'a str,
    pub display_name: &'a str,
    pub pcm: &'a [f32],
    pub config: &'a FeatureAnalysisConfig,
    pub modified_epoch_ms: u64,
    pub instruments: BTreeSet<String>,
    pub genres: BTreeSet<String>,
    pub moods: BTreeSet<String>,
}

pub fn ingest_analyzed_sample(
    state: &mut SoundLibraryState,
    request: &SampleIngestRequest<'_>,
) -> Result<AnalyzedIngestResult, SoundLibraryError> {
    let features = analyze_interleaved_pcm(request.pcm, request.config).map_err(|err| {
        SoundLibraryError::InvalidPayload {
            reason: err.to_string(),
        }
    })?;
    let content_hash = compute_pcm_content_hash(request.relative_path, request.pcm);
    let sample_id = state.allocate_sample_id();
    let key = MusicalKey::new(
        features.key_pitch_class % 12,
        if features.key_is_minor {
            MusicalMode::Minor
        } else {
            MusicalMode::Major
        },
    )
    .ok();
    let bpm = if features.bpm.is_finite() && (20.0..=400.0).contains(&features.bpm) {
        Some(features.bpm)
    } else {
        None
    };
    let integrated_lufs = if features.integrated_lufs.is_finite() {
        Some(features.integrated_lufs)
    } else {
        None
    };
    let peak_dbfs = if features.peak_dbfs.is_finite() {
        Some(features.peak_dbfs)
    } else {
        None
    };
    let record = SampleRecord {
        id: sample_id,
        content_hash,
        relative_path: request.relative_path.to_owned(),
        display_name: request.display_name.to_owned(),
        file_size_bytes: (request.pcm.len() as u64).saturating_mul(4),
        modified_epoch_ms: request.modified_epoch_ms,
        sample_rate_hz: request.config.sample_rate_hz,
        channels: request.config.channels,
        duration_ms: features.duration_ms.max(1),
        loop_kind: if features.is_loop {
            SampleLoopKind::Loop
        } else {
            SampleLoopKind::OneShot
        },
        bpm,
        key,
        integrated_lufs,
        peak_dbfs,
        rating: 4,
        favorite: false,
        missing: false,
        instruments: request.instruments.clone(),
        genres: request.genres.clone(),
        moods: request.moods.clone(),
        custom_tags: features.auto_tags.clone(),
    };
    state.upsert_record(record)?;
    Ok(AnalyzedIngestResult {
        sample_id,
        features,
        content_hash,
    })
}

fn tag_set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn deterministic_hash(seed: u8) -> ContentHash {
    let mut bytes = [0_u8; 32];
    let mut h = 0xcbf2_9ce4_8422_2325_u64 ^ u64::from(seed);
    for chunk in bytes.as_chunks_mut::<8>().0 {
        h = h.wrapping_mul(0x0100_0000_01b3) ^ 0x9e37_79b9_7f4a_7c15;
        chunk.copy_from_slice(&h.to_le_bytes());
    }
    ContentHash::new(bytes)
}

type ShowcaseSampleSpec<'a> = (
    &'a str,
    &'a str,
    u32,
    SampleLoopKind,
    Option<f32>,
    Option<(u8, MusicalMode)>,
    f32,
    f32,
    u8,
    bool,
    bool,
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
);

#[must_use]
pub fn showcase_sound_library_state() -> SoundLibraryState {
    let mut state = SoundLibraryState::new();
    let specs: [ShowcaseSampleSpec<'_>; 12] = [
        (
            "drums/vintage_break_124_am.wav",
            "复古碎拍鼓组_124拍_A小调.wav",
            7_742,
            SampleLoopKind::Loop,
            Some(124.0),
            Some((9, MusicalMode::Minor)),
            -11.6,
            -0.8,
            5,
            true,
            false,
            &["鼓组"],
            &["电子舞曲", "碎拍"],
            &["动感", "复古"],
            &["高频清晰", "瞬态强劲"],
        ),
        (
            "bass/sub_roller_124_am.wav",
            "深潜滚动低音_124拍_A小调.wav",
            7_742,
            SampleLoopKind::Loop,
            Some(124.0),
            Some((9, MusicalMode::Minor)),
            -10.4,
            -0.6,
            5,
            true,
            false,
            &["贝斯"],
            &["电子舞曲", "浩室"],
            &["深沉", "律动"],
            &["低频扎实"],
        ),
        (
            "synth/analog_arp_124_cmaj.wav",
            "模拟琶音合成器_124拍_C大调.wav",
            7_742,
            SampleLoopKind::Loop,
            Some(124.0),
            Some((0, MusicalMode::Major)),
            -13.2,
            -1.4,
            4,
            true,
            false,
            &["合成器"],
            &["合成波", "电子舞曲"],
            &["明亮", "温暖"],
            &["模拟饱和"],
        ),
        (
            "drums/punch_kick_oneshot.wav",
            "重击底鼓单发_G大调.wav",
            480,
            SampleLoopKind::OneShot,
            None,
            Some((7, MusicalMode::Major)),
            -9.1,
            -0.3,
            5,
            true,
            false,
            &["鼓组"],
            &["浩室", "流行"],
            &["冲击", "厚实"],
            &["单发底鼓"],
        ),
        (
            "drums/crisp_snare_oneshot.wav",
            "清脆军鼓单发_D小调.wav",
            360,
            SampleLoopKind::OneShot,
            None,
            Some((2, MusicalMode::Minor)),
            -10.2,
            -0.5,
            4,
            false,
            false,
            &["鼓组"],
            &["嘻哈", "流行"],
            &["清脆", "干爽"],
            &["单发军鼓"],
        ),
        (
            "keys/rhodes_chords_120_am.wav",
            "暖色调电钢和弦_120拍_A小调.wav",
            8_000,
            SampleLoopKind::Loop,
            Some(120.0),
            Some((9, MusicalMode::Minor)),
            -15.4,
            -2.1,
            5,
            true,
            false,
            &["键盘"],
            &["低保真", "爵士"],
            &["温暖", "松弛"],
            &["磁带质感"],
        ),
        (
            "vocal/chop_hook_128_fmin.wav",
            "人声切片旋律_128拍_F小调.wav",
            7_500,
            SampleLoopKind::Loop,
            Some(128.0),
            Some((5, MusicalMode::Minor)),
            -12.8,
            -1.2,
            4,
            false,
            false,
            &["人声"],
            &["流行", "电子舞曲"],
            &["空灵", "动感"],
            &["人声切片"],
        ),
        (
            "perc/afro_shaker_124.wav",
            "热带沙锤律动_124拍.wav",
            3_871,
            SampleLoopKind::Loop,
            Some(124.0),
            None,
            -16.5,
            -3.0,
            4,
            false,
            false,
            &["打击乐"],
            &["浩室", "融合"],
            &["轻快", "律动"],
            &["高频点缀"],
        ),
        (
            "synth/wide_pad_118_cmaj.wav",
            "宽广电影铺底_118拍_C大调.wav",
            16_271,
            SampleLoopKind::Loop,
            Some(118.0),
            Some((0, MusicalMode::Major)),
            -17.8,
            -3.5,
            4,
            false,
            false,
            &["合成器"],
            &["氛围", "配乐"],
            &["空灵", "深沉"],
            &["立体声宽广"],
        ),
        (
            "fx/tape_riser_128.wav",
            "磁带上扫过渡_128拍.wav",
            3_750,
            SampleLoopKind::OneShot,
            Some(128.0),
            None,
            -14.0,
            -1.5,
            3,
            false,
            false,
            &["音效"],
            &["电子舞曲", "配乐"],
            &["紧张", "动感"],
            &["过渡音效"],
        ),
        (
            "guitar/funk_mute_124_am.wav",
            "放克切音吉他_124拍_A小调.wav",
            7_742,
            SampleLoopKind::Loop,
            Some(124.0),
            Some((9, MusicalMode::Minor)),
            -13.9,
            -1.7,
            5,
            true,
            false,
            &["吉他"],
            &["放克", "流行"],
            &["轻快", "律动"],
            &["干净清音"],
        ),
        (
            "archive/legacy_horn_122_dm.wav",
            "归档铜管乐句_122拍_D小调.wav",
            7_868,
            SampleLoopKind::Loop,
            Some(122.0),
            Some((2, MusicalMode::Minor)),
            -14.6,
            -2.0,
            3,
            false,
            true,
            &["管乐"],
            &["爵士", "放克"],
            &["复古", "温暖"],
            &["待重定位"],
        ),
    ];

    for (idx, item) in specs.iter().enumerate() {
        let id = state.allocate_sample_id();
        let key = item.5.and_then(|(pc, mode)| MusicalKey::new(pc, mode).ok());
        let record = SampleRecord {
            id,
            content_hash: deterministic_hash((idx as u8).saturating_add(1)),
            relative_path: item.0.to_owned(),
            display_name: item.1.to_owned(),
            file_size_bytes: u64::from(item.2).saturating_mul(192),
            modified_epoch_ms: 1_767_000_000_000_u64.saturating_add((idx as u64) * 60_000),
            sample_rate_hz: 48_000,
            channels: 2,
            duration_ms: item.2,
            loop_kind: item.3,
            bpm: item.4,
            key,
            integrated_lufs: Some(item.6),
            peak_dbfs: Some(item.7),
            rating: item.8,
            favorite: item.9,
            missing: item.10,
            instruments: tag_set(item.11),
            genres: tag_set(item.12),
            moods: tag_set(item.13),
            custom_tags: tag_set(item.14),
        };
        let _ = state.upsert_record(record);
    }

    let _ = state.upsert_smart_collection(SmartCollection {
        id: "sc_favorites".to_owned(),
        name: "五星收藏精选".to_owned(),
        query: LibraryQuery {
            favorites_only: true,
            min_rating: 4,
            hide_missing: true,
            sort_by: SampleSortOrder::Rating,
            sort_desc: true,
            limit: 64,
            ..LibraryQuery::default()
        },
        pinned: true,
    });
    let _ = state.upsert_smart_collection(SmartCollection {
        id: "sc_124_groove".to_owned(),
        name: "124 拍律动循环".to_owned(),
        query: LibraryQuery {
            loop_kind: Some(SampleLoopKind::Loop),
            bpm_min: Some(120.0),
            bpm_max: Some(128.0),
            hide_missing: true,
            sort_by: SampleSortOrder::Bpm,
            sort_desc: false,
            limit: 64,
            ..LibraryQuery::default()
        },
        pinned: true,
    });
    let _ = state.upsert_smart_collection(SmartCollection {
        id: "sc_drums_perc".to_owned(),
        name: "鼓组与打击乐".to_owned(),
        query: LibraryQuery {
            instruments: tag_set(&["鼓组"]),
            sort_by: SampleSortOrder::Rating,
            sort_desc: true,
            limit: 64,
            ..LibraryQuery::default()
        },
        pinned: true,
    });
    let _ = state.upsert_smart_collection(SmartCollection {
        id: "sc_aminor_melodic".to_owned(),
        name: "A小调旋律灵感".to_owned(),
        query: LibraryQuery {
            key_filter: MusicalKey::new(9, MusicalMode::Minor).ok(),
            include_relative_keys: true,
            hide_missing: true,
            sort_by: SampleSortOrder::Name,
            sort_desc: false,
            limit: 64,
            ..LibraryQuery::default()
        },
        pinned: false,
    });

    state
}
