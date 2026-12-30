use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::model::Project;
use unbound_daw_core::sound_library_index::{
    LibraryQuery, MusicalKey, MusicalMode, SampleId, SampleLoopKind, SampleRecord, SampleSortOrder,
    SoundLibraryError, SoundLibraryState,
};
use unbound_daw_core::sound_library_studio_bridge::save_project_sound_library;
use unbound_daw_dsp::sync_audition_dsp::{
    AuditionTelemetry, DEFAULT_FADE_MS, DEFAULT_LUFS, LaunchQuantizeMode, SyncAuditionParams,
};

use crate::views::audition_deck_ui::{
    AuditionDeckAction, AuditionDeckState, AuditionQuantizeMode, LoopSliceRange,
};
use crate::views::sound_library_browser_ui::{
    BrowserAction, BrowserRowVm, FacetGroup, FacetOptionVm, FacetTreeGroupVm, LoopKindFilter,
    SmartCollectionVm, SortOrder, SoundLibraryBrowserState, TagCapsuleVm, facet_group_label,
};

pub struct SoundLibraryLockFreeBridge {
    param_revision: AtomicU64,
    telemetry_sequence: AtomicU64,
    selected_sample_id: AtomicU64,
    is_playing: AtomicBool,
    waiting_for_boundary: AtomicBool,
    playhead_norm_bits: AtomicU32,
    peak_l_bits: AtomicU32,
    peak_r_bits: AtomicU32,
    applied_tempo_ratio_bits: AtomicU32,
    applied_semitone_shift_bits: AtomicU32,
    applied_gain_linear_bits: AtomicU32,
}

impl Default for SoundLibraryLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl SoundLibraryLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            param_revision: AtomicU64::new(0),
            telemetry_sequence: AtomicU64::new(0),
            selected_sample_id: AtomicU64::new(0),
            is_playing: AtomicBool::new(false),
            waiting_for_boundary: AtomicBool::new(false),
            playhead_norm_bits: AtomicU32::new(0.0_f32.to_bits()),
            peak_l_bits: AtomicU32::new(0.0_f32.to_bits()),
            peak_r_bits: AtomicU32::new(0.0_f32.to_bits()),
            applied_tempo_ratio_bits: AtomicU32::new(1.0_f32.to_bits()),
            applied_semitone_shift_bits: AtomicU32::new(0.0_f32.to_bits()),
            applied_gain_linear_bits: AtomicU32::new(1.0_f32.to_bits()),
        }
    }

    pub fn bump_param_revision(&self) -> u64 {
        self.param_revision.fetch_add(1, Ordering::AcqRel) + 1
    }

    #[must_use]
    pub fn param_revision(&self) -> u64 {
        self.param_revision.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn telemetry_sequence(&self) -> u64 {
        self.telemetry_sequence.load(Ordering::Acquire)
    }

    pub fn set_selected_sample_id(&self, sample_id: Option<u64>) {
        self.selected_sample_id
            .store(sample_id.unwrap_or(0), Ordering::Release);
    }

    #[must_use]
    pub fn selected_sample_id(&self) -> Option<u64> {
        let raw = self.selected_sample_id.load(Ordering::Acquire);
        if raw == 0 { None } else { Some(raw) }
    }

    pub fn publish_telemetry_rt(&self, snap: &AuditionTelemetry) {
        self.is_playing.store(snap.is_playing, Ordering::Relaxed);
        self.waiting_for_boundary
            .store(snap.waiting_for_boundary, Ordering::Relaxed);
        self.playhead_norm_bits
            .store(snap.playhead_norm.to_bits(), Ordering::Relaxed);
        self.peak_l_bits
            .store(snap.peak_l.to_bits(), Ordering::Relaxed);
        self.peak_r_bits
            .store(snap.peak_r.to_bits(), Ordering::Relaxed);
        self.applied_tempo_ratio_bits
            .store(snap.applied_tempo_ratio.to_bits(), Ordering::Relaxed);
        self.applied_semitone_shift_bits
            .store(snap.applied_semitone_shift.to_bits(), Ordering::Relaxed);
        self.applied_gain_linear_bits
            .store(snap.applied_gain_linear.to_bits(), Ordering::Relaxed);
        self.telemetry_sequence.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn read_telemetry_ui(&self) -> AuditionTelemetry {
        let _seq = self.telemetry_sequence.load(Ordering::Acquire);
        AuditionTelemetry {
            is_playing: self.is_playing.load(Ordering::Relaxed),
            waiting_for_boundary: self.waiting_for_boundary.load(Ordering::Relaxed),
            playhead_norm: f32::from_bits(self.playhead_norm_bits.load(Ordering::Relaxed)),
            peak_l: f32::from_bits(self.peak_l_bits.load(Ordering::Relaxed)),
            peak_r: f32::from_bits(self.peak_r_bits.load(Ordering::Relaxed)),
            applied_tempo_ratio: f32::from_bits(
                self.applied_tempo_ratio_bits.load(Ordering::Relaxed),
            ),
            applied_semitone_shift: f32::from_bits(
                self.applied_semitone_shift_bits.load(Ordering::Relaxed),
            ),
            applied_gain_linear: f32::from_bits(
                self.applied_gain_linear_bits.load(Ordering::Relaxed),
            ),
        }
    }
}

#[must_use]
pub fn format_musical_key_zh(key: MusicalKey) -> String {
    let root = match key.pitch_class % 12 {
        0 => "C",
        1 => "C#",
        2 => "D",
        3 => "D#",
        4 => "E",
        5 => "F",
        6 => "F#",
        7 => "G",
        8 => "G#",
        9 => "A",
        10 => "A#",
        _ => "B",
    };
    let mode = match key.mode {
        MusicalMode::Major => "大调",
        MusicalMode::Minor => "小调",
    };
    format!("{root}{mode}")
}

#[must_use]
pub fn format_duration_zh(duration_ms: u32) -> String {
    let secs = f64::from(duration_ms) / 1000.0;
    if secs < 10.0 {
        format!("{secs:.2} 秒")
    } else {
        format!("{secs:.1} 秒")
    }
}

fn deterministic_row_waveform(sample_id: u64) -> Vec<f32> {
    let mut bars = Vec::with_capacity(6);
    let mut h = 0xcbf2_9ce4_8422_2325_u64 ^ sample_id.wrapping_mul(0x9e37_79b9);
    for _ in 0..6 {
        h = h.wrapping_mul(0x0100_0000_01b3) ^ 0x517c_c1b7_2722_0a95;
        let norm = ((h & 0xff) as f32) / 255.0;
        bars.push((0.22 + norm * 0.74).clamp(0.15, 0.96));
    }
    bars
}

fn deterministic_deck_peaks(sample_id: u64, count: usize) -> Vec<(f32, f32)> {
    let mut peaks = Vec::with_capacity(count);
    let seed = (sample_id % 17) as f32 * 0.13;
    for i in 0..count {
        let phase = (i as f32) / (count.max(1) as f32);
        let beat_env = 1.0 - ((phase * 16.0).fract() * 0.68);
        let carrier = ((phase * 42.0 + seed) * core::f32::consts::TAU).sin().abs();
        let amp = (0.14 + 0.78 * beat_env * (0.42 + 0.58 * carrier)).clamp(0.06, 0.95);
        peaks.push((-amp * 0.92, amp));
    }
    peaks
}

fn map_sort_order_to_core(order: SortOrder) -> SampleSortOrder {
    match order {
        SortOrder::Name => SampleSortOrder::Name,
        SortOrder::Bpm => SampleSortOrder::Bpm,
        SortOrder::Duration => SampleSortOrder::Duration,
        SortOrder::Rating => SampleSortOrder::Rating,
        SortOrder::Loudness => SampleSortOrder::Modified,
    }
}

#[must_use]
pub fn build_query_from_browser(browser: &SoundLibraryBrowserState) -> LibraryQuery {
    let mut query = LibraryQuery {
        favorites_only: browser.favorites_only,
        loop_kind: match browser.loop_kind_filter {
            LoopKindFilter::All => None,
            LoopKindFilter::OneShot => Some(SampleLoopKind::OneShot),
            LoopKindFilter::Loop => Some(SampleLoopKind::Loop),
        },
        bpm_min: browser.bpm_filter.min,
        bpm_max: browser.bpm_filter.max,
        sort_by: map_sort_order_to_core(browser.sort_order),
        sort_desc: browser.sort_desc,
        limit: 256,
        offset: 0,
        ..LibraryQuery::default()
    };

    for tok in browser.search_text.split_whitespace() {
        let trimmed = tok.trim();
        if !trimmed.is_empty() {
            query.text_tokens.insert(trimmed.to_owned());
        }
    }

    for facet in &browser.facets {
        for opt in &facet.options {
            if !opt.selected {
                continue;
            }
            match facet.group {
                FacetGroup::Instrument => {
                    query.instruments.insert(opt.id.clone());
                }
                FacetGroup::Genre => {
                    query.genres.insert(opt.id.clone());
                }
                FacetGroup::Mood => {
                    query.moods.insert(opt.id.clone());
                }
                FacetGroup::LoopKind => {
                    if opt.id == "loop" {
                        query.loop_kind = Some(SampleLoopKind::Loop);
                    } else if opt.id == "oneshot" {
                        query.loop_kind = Some(SampleLoopKind::OneShot);
                    }
                }
                FacetGroup::Rating => {
                    if let Ok(min_r) = opt.id.parse::<u8>() {
                        query.min_rating = query.min_rating.max(min_r.min(5));
                    }
                }
                FacetGroup::BpmRange | FacetGroup::Key => {}
            }
        }
    }

    for tag in &browser.tag_capsules {
        if tag.active {
            query.custom_tags.insert(tag.id.clone());
        }
    }

    query
}

fn build_facet_group(
    group: FacetGroup,
    counts: &BTreeMap<String, usize>,
    prev_selected: &BTreeSet<String>,
) -> FacetTreeGroupVm {
    let options = counts
        .iter()
        .map(|(k, &count)| FacetOptionVm {
            id: k.clone(),
            label: k.clone(),
            count,
            selected: prev_selected.contains(k),
        })
        .collect();
    FacetTreeGroupVm {
        group,
        label: facet_group_label(group).to_owned(),
        options,
    }
}

pub fn sync_browser_from_library(
    library: &SoundLibraryState,
    browser: &mut SoundLibraryBrowserState,
) {
    let mut prev_selected_map: BTreeMap<FacetGroup, BTreeSet<String>> = BTreeMap::new();
    for facet in &browser.facets {
        let mut set = BTreeSet::new();
        for opt in &facet.options {
            if opt.selected {
                set.insert(opt.id.clone());
            }
        }
        prev_selected_map.insert(facet.group, set);
    }

    let query_result = if let Some(col_id) = browser.active_collection_id.as_deref() {
        library
            .evaluate_smart_collection(col_id)
            .unwrap_or_else(|_| library.query(&build_query_from_browser(browser)))
    } else {
        library.query(&build_query_from_browser(browser))
    };

    browser.total_match_count = query_result.total_matches;
    browser.rows = query_result
        .sample_ids
        .iter()
        .filter_map(|id| library.get_record(*id))
        .map(|rec| BrowserRowVm {
            sample_id: rec.id.0,
            display_name: rec.display_name.clone(),
            is_loop: rec.loop_kind == SampleLoopKind::Loop,
            bpm_label: rec
                .bpm
                .map(|b| format!("{b:.0} 拍/分"))
                .unwrap_or_else(|| "--".to_owned()),
            key_label: rec
                .key
                .map(format_musical_key_zh)
                .unwrap_or_else(|| "--".to_owned()),
            duration_label: format_duration_zh(rec.duration_ms),
            lufs_label: rec
                .integrated_lufs
                .map(|l| format!("{l:.1} 响度"))
                .unwrap_or_else(|| "--".to_owned()),
            rating: rec.rating,
            favorite: rec.favorite,
            missing: rec.missing,
            selected: browser.selected_sample_id == Some(rec.id.0)
                || browser.selected_sample_ids.contains(&rec.id.0),
            waveform_bars: deterministic_row_waveform(rec.id.0),
        })
        .collect();

    if browser.selected_sample_id.is_none()
        && let Some(first) = browser.rows.first()
    {
        browser.selected_sample_id = Some(first.sample_id);
        browser.selected_sample_ids.insert(first.sample_id);
        browser.sync_row_selection_flags();
    }

    browser.smart_collections = library
        .list_smart_collections()
        .into_iter()
        .map(|col| {
            let count = library
                .evaluate_smart_collection(&col.id)
                .map(|res| res.total_matches)
                .unwrap_or(0);
            SmartCollectionVm {
                id: col.id.clone(),
                name: col.name.clone(),
                count,
                pinned: col.pinned,
                active: browser.active_collection_id.as_deref() == Some(col.id.as_str()),
            }
        })
        .collect();

    let mut inst_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut genre_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut mood_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut tag_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut loop_count = 0usize;
    let mut oneshot_count = 0usize;

    for rec in library.records.values() {
        for inst in &rec.instruments {
            *inst_counts.entry(inst.clone()).or_insert(0) += 1;
        }
        for genre in &rec.genres {
            *genre_counts.entry(genre.clone()).or_insert(0) += 1;
        }
        for mood in &rec.moods {
            *mood_counts.entry(mood.clone()).or_insert(0) += 1;
        }
        for tag in &rec.custom_tags {
            *tag_counts.entry(tag.clone()).or_insert(0) += 1;
        }
        match rec.loop_kind {
            SampleLoopKind::Loop => loop_count += 1,
            SampleLoopKind::OneShot => oneshot_count += 1,
        }
    }

    let empty_set = BTreeSet::new();
    let loop_sel = prev_selected_map
        .get(&FacetGroup::LoopKind)
        .unwrap_or(&empty_set);
    let loop_facet = FacetTreeGroupVm {
        group: FacetGroup::LoopKind,
        label: facet_group_label(FacetGroup::LoopKind).to_owned(),
        options: vec![
            FacetOptionVm {
                id: "loop".to_owned(),
                label: "循环素材".to_owned(),
                count: loop_count,
                selected: loop_sel.contains("loop"),
            },
            FacetOptionVm {
                id: "oneshot".to_owned(),
                label: "单发采样".to_owned(),
                count: oneshot_count,
                selected: loop_sel.contains("oneshot"),
            },
        ],
    };

    browser.facets = vec![
        build_facet_group(
            FacetGroup::Instrument,
            &inst_counts,
            prev_selected_map
                .get(&FacetGroup::Instrument)
                .unwrap_or(&empty_set),
        ),
        build_facet_group(
            FacetGroup::Genre,
            &genre_counts,
            prev_selected_map
                .get(&FacetGroup::Genre)
                .unwrap_or(&empty_set),
        ),
        build_facet_group(
            FacetGroup::Mood,
            &mood_counts,
            prev_selected_map
                .get(&FacetGroup::Mood)
                .unwrap_or(&empty_set),
        ),
        loop_facet,
    ];

    let active_tags: BTreeSet<String> = browser
        .tag_capsules
        .iter()
        .filter(|t| t.active)
        .map(|t| t.id.clone())
        .collect();
    browser.tag_capsules = tag_counts
        .keys()
        .take(8)
        .map(|tag| TagCapsuleVm {
            id: tag.clone(),
            label: tag.clone(),
            active: active_tags.contains(tag),
        })
        .collect();
}

pub fn sync_audition_deck_from_selected(
    library: &SoundLibraryState,
    selected_sample_id: Option<u64>,
    host_bpm: f32,
    host_key_label: &str,
    deck: &mut AuditionDeckState,
) {
    deck.host_bpm = if host_bpm.is_finite() {
        host_bpm.clamp(20.0, 300.0)
    } else {
        120.0
    };
    deck.host_key_label = host_key_label.to_owned();

    let Some(raw_id) = selected_sample_id else {
        deck.active_sample_name = None;
        return;
    };
    let Some(rec) = library.get_record(SampleId(raw_id)) else {
        deck.active_sample_name = None;
        return;
    };

    deck.active_sample_name = Some(rec.display_name.clone());
    deck.source_bpm = rec.bpm;
    deck.source_key_label = rec.key.map(format_musical_key_zh);
    deck.loudness_lufs = rec.integrated_lufs;
    deck.loop_enabled = rec.loop_kind == SampleLoopKind::Loop;
    deck.waveform_peaks = deterministic_deck_peaks(rec.id.0, 256);
    deck.beat_positions_norm = (0..16).map(|i| (i as f32) / 16.0).collect();
    deck.transient_positions_norm = (0..10).map(|i| 0.05 + (i as f32) * 0.09).collect();
    deck.loop_range = LoopSliceRange::new(0.0, 1.0);
    deck.drag_target_hint = Some(format!(
        "目标音轨：主编排音轨 · 自动匹配 {:.0} 拍/分",
        deck.host_bpm
    ));
}

#[must_use]
pub fn map_deck_quantize_to_dsp(mode: AuditionQuantizeMode) -> LaunchQuantizeMode {
    match mode {
        AuditionQuantizeMode::Immediate => LaunchQuantizeMode::Immediate,
        AuditionQuantizeMode::HalfBeat | AuditionQuantizeMode::OneBeat => {
            LaunchQuantizeMode::NextBeat
        }
        AuditionQuantizeMode::OneBar => LaunchQuantizeMode::NextBar,
    }
}

#[must_use]
pub fn build_sync_audition_params(
    deck: &AuditionDeckState,
    record: Option<&SampleRecord>,
    project_key_pc: u8,
) -> SyncAuditionParams {
    SyncAuditionParams {
        sync_bpm_enabled: deck.sync_bpm_enabled,
        sync_key_enabled: deck.sync_key_enabled,
        source_bpm: record.and_then(|r| r.bpm).unwrap_or(deck.host_bpm),
        project_bpm: deck.host_bpm,
        source_key_pc: record.and_then(|r| r.key).map_or(0, |k| k.pitch_class),
        project_key_pc: project_key_pc % 12,
        source_lufs: record
            .and_then(|r| r.integrated_lufs)
            .unwrap_or(DEFAULT_LUFS),
        target_lufs: deck.target_lufs,
        gain_trim_db: deck.volume_db,
        loudness_match_enabled: deck.loudness_match_enabled,
        loop_enabled: deck.loop_enabled,
        fade_ms: DEFAULT_FADE_MS,
        quantize_mode: map_deck_quantize_to_dsp(deck.quantize_mode),
    }
}

pub fn dispatch_browser_action_bridged(
    project: &mut Project,
    library: &mut SoundLibraryState,
    browser: &mut SoundLibraryBrowserState,
    deck: &mut AuditionDeckState,
    bridge: &SoundLibraryLockFreeBridge,
    action: BrowserAction,
) -> Result<u64, SoundLibraryError> {
    let mut library_mutated = false;
    match &action {
        BrowserAction::ToggleFavorite(sample_id) => {
            if let Some(rec) = library.get_record(SampleId(*sample_id)) {
                let next = !rec.favorite;
                library_mutated = library.set_favorite(SampleId(*sample_id), next);
            }
        }
        BrowserAction::SetRating { sample_id, rating } => {
            library_mutated = library.set_rating(SampleId(*sample_id), (*rating).min(5))?;
        }
        _ => {}
    }

    browser.apply_action(action);
    sync_browser_from_library(library, browser);

    let selected = browser.selected_sample_id;
    bridge.set_selected_sample_id(selected);
    let host_bpm = deck.host_bpm;
    let host_key_label = deck.host_key_label.clone();
    sync_audition_deck_from_selected(library, selected, host_bpm, &host_key_label, deck);

    let _ = library_mutated;
    let _rev = bridge.bump_param_revision();
    save_project_sound_library(project, library)
}

pub fn dispatch_audition_action_bridged(
    library: &SoundLibraryState,
    browser: &SoundLibraryBrowserState,
    deck: &mut AuditionDeckState,
    bridge: &SoundLibraryLockFreeBridge,
    action: AuditionDeckAction,
    project_key_pc: u8,
) -> SyncAuditionParams {
    let _ = deck.apply_action(action);
    let _rev = bridge.bump_param_revision();
    let rec = browser
        .selected_sample_id
        .and_then(|id| library.get_record(SampleId(id)));
    build_sync_audition_params(deck, rec, project_key_pc)
}

pub fn feed_telemetry_snapshot_to_deck(snap: &AuditionTelemetry, deck: &mut AuditionDeckState) {
    deck.is_playing = snap.is_playing;
    deck.waiting_for_bar = snap.waiting_for_boundary;
    if snap.playhead_norm.is_finite() {
        deck.playhead_norm = snap.playhead_norm.clamp(0.0, 1.0);
    }
    if snap.peak_l.is_finite() {
        deck.peak_meter_l = snap.peak_l.clamp(0.0, 1.0);
    }
    if snap.peak_r.is_finite() {
        deck.peak_meter_r = snap.peak_r.clamp(0.0, 1.0);
    }
}
