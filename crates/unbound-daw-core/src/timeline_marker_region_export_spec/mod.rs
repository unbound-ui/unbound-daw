use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_NESTING_DEPTH: usize = 8;
const MAX_LABEL_CHARS: usize = 128;
const MAX_ID_CHARS: usize = 64;
const MAX_CD_TRACKS: usize = 99;
const CD_FRAMES_PER_SECOND: u64 = 75;
const MIN_CD_TRACK_FRAMES: u64 = 300;
const ISRC_LEN: usize = 12;
const MAX_PODCAST_CHAPTERS: usize = 500;
const MIN_PODCAST_CHAPTER_MS: u64 = 1_000;
const MAX_URL_CHARS: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerKind {
    General,
    CuePoint,
    CdTrackIndex,
    PodcastChapter,
    EditSync,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RegionKind {
    Section,
    Loop,
    CdTrack,
    PodcastChapter,
    PodcastAdBreak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExportTarget {
    CdCueSheet,
    PodcastChapters,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: MarkerId,
    pub label: String,
    pub kind: MarkerKind,
    pub position_frame: u64,
    pub isrc: Option<String>,
    pub url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineRegion {
    pub id: RegionId,
    pub label: String,
    pub kind: RegionKind,
    pub start_frame: u64,
    pub end_frame: u64,
    pub parent_id: Option<RegionId>,
    pub pregap_frames: u64,
    pub isrc: Option<String>,
    pub url: Option<String>,
    pub silent_chapter: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineDocument {
    pub title: String,
    pub performer: Option<String>,
    pub sample_rate_hz: u32,
    pub total_frames: u64,
    pub markers: Vec<TimelineMarker>,
    pub regions: Vec<TimelineRegion>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValidationError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    EmptyDocumentTitle,
    ZeroTimelineLength,
    EmptyIdentifier {
        entity: &'static str,
    },
    IdentifierTooLong {
        entity: &'static str,
        id: String,
        max_chars: usize,
    },
    DuplicateMarkerId {
        id: String,
    },
    DuplicateRegionId {
        id: String,
    },
    EmptyLabel {
        entity: &'static str,
        id: String,
    },
    LabelTooLong {
        entity: &'static str,
        id: String,
        max_chars: usize,
    },
    MarkerOutOfBounds {
        id: String,
        position_frame: u64,
        total_frames: u64,
    },
    InvalidRegionRange {
        id: String,
        start_frame: u64,
        end_frame: u64,
    },
    RegionOutOfBounds {
        id: String,
        end_frame: u64,
        total_frames: u64,
    },
    MissingParentRegion {
        id: String,
        parent_id: String,
    },
    SelfParentReference {
        id: String,
    },
    RegionCycleDetected {
        id: String,
    },
    NestingDepthExceeded {
        id: String,
        depth: usize,
        max_depth: usize,
    },
    ChildExceedsParentBounds {
        id: String,
        parent_id: String,
    },
    PartialRegionOverlap {
        first_id: String,
        second_id: String,
    },
    DuplicateCdTrackPosition {
        frame: u64,
    },
    CdTrackLimitExceeded {
        count: usize,
        max_tracks: usize,
    },
    CdNoTracksFound,
    CdTrackTooShort {
        id: String,
        frames_75fps: u64,
        min_frames_75fps: u64,
    },
    InvalidIsrc {
        id: String,
        isrc: String,
    },
    PodcastNoChaptersFound,
    PodcastChapterLimitExceeded {
        count: usize,
        max_chapters: usize,
    },
    PodcastChapterOverlap {
        first_id: String,
        second_id: String,
    },
    PodcastChapterTooShort {
        id: String,
        duration_ms: u64,
        min_duration_ms: u64,
    },
    InvalidUrl {
        id: String,
        url: String,
    },
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率必须大于 0，当前值为 {sample_rate_hz}")
            }
            Self::EmptyDocumentTitle => write!(f, "时间线标题不能为空"),
            Self::ZeroTimelineLength => write!(f, "时间线总采样帧数必须大于 0"),
            Self::EmptyIdentifier { entity } => write!(f, "{entity}标识符不能为空"),
            Self::IdentifierTooLong {
                entity,
                id,
                max_chars,
            } => write!(
                f,
                "{entity}标识符“{id}”长度超出限制，最多允许 {max_chars} 个字符"
            ),
            Self::DuplicateMarkerId { id } => write!(f, "存在重复的标记标识符“{id}”"),
            Self::DuplicateRegionId { id } => write!(f, "存在重复的区间标识符“{id}”"),
            Self::EmptyLabel { entity, id } => write!(f, "{entity}“{id}”的标签不能为空"),
            Self::LabelTooLong {
                entity,
                id,
                max_chars,
            } => write!(
                f,
                "{entity}“{id}”的标签长度超出限制，最多允许 {max_chars} 个字符"
            ),
            Self::MarkerOutOfBounds {
                id,
                position_frame,
                total_frames,
            } => write!(
                f,
                "标记“{id}”位置帧 {position_frame} 超出时间线总长度 {total_frames}"
            ),
            Self::InvalidRegionRange {
                id,
                start_frame,
                end_frame,
            } => write!(
                f,
                "区间“{id}”起止帧无效：起始帧 {start_frame} 必须小于结束帧 {end_frame}"
            ),
            Self::RegionOutOfBounds {
                id,
                end_frame,
                total_frames,
            } => write!(
                f,
                "区间“{id}”结束帧 {end_frame} 超出时间线总长度 {total_frames}"
            ),
            Self::MissingParentRegion { id, parent_id } => {
                write!(f, "区间“{id}”引用的父区间“{parent_id}”不存在")
            }
            Self::SelfParentReference { id } => write!(f, "区间“{id}”不能将自身设为父区间"),
            Self::RegionCycleDetected { id } => write!(f, "区间“{id}”存在循环嵌套引用"),
            Self::NestingDepthExceeded {
                id,
                depth,
                max_depth,
            } => write!(
                f,
                "区间“{id}”嵌套层级为 {depth}，超出最大允许深度 {max_depth}"
            ),
            Self::ChildExceedsParentBounds { id, parent_id } => {
                write!(f, "子区间“{id}”的时间范围超出父区间“{parent_id}”边界")
            }
            Self::PartialRegionOverlap {
                first_id,
                second_id,
            } => write!(
                f,
                "区间“{first_id}”与区间“{second_id}”存在非包含式部分交叉重叠"
            ),
            Self::DuplicateCdTrackPosition { frame } => {
                write!(f, "CD 音轨索引在采样帧 {frame} 处存在重复位置")
            }
            Self::CdTrackLimitExceeded { count, max_tracks } => {
                write!(f, "CD 音轨数量为 {count}，超出红皮书上限 {max_tracks}")
            }
            Self::CdNoTracksFound => write!(f, "未找到可用于导出 CD 清单的音轨区间或索引标记"),
            Self::CdTrackTooShort {
                id,
                frames_75fps,
                min_frames_75fps,
            } => write!(
                f,
                "CD 音轨“{id}”时长仅 {frames_75fps} 帧（75fps），低于最短要求 {min_frames_75fps} 帧"
            ),
            Self::InvalidIsrc { id, isrc } => {
                write!(
                    f,
                    "条目“{id}”的 ISRC 编码“{isrc}”格式无效，需为 12 位字母或数字"
                )
            }
            Self::PodcastNoChaptersFound => write!(f, "未找到可用于导出播客清单的章节条目"),
            Self::PodcastChapterLimitExceeded {
                count,
                max_chapters,
            } => write!(f, "播客章节数量为 {count}，超出上限 {max_chapters}"),
            Self::PodcastChapterOverlap {
                first_id,
                second_id,
            } => write!(f, "播客章节“{first_id}”与“{second_id}”时间范围重叠"),
            Self::PodcastChapterTooShort {
                id,
                duration_ms,
                min_duration_ms,
            } => write!(
                f,
                "播客章节“{id}”时长为 {duration_ms} 毫秒，低于最短要求 {min_duration_ms} 毫秒"
            ),
            Self::InvalidUrl { id, url } => {
                write!(f, "条目“{id}”的链接“{url}”格式无效")
            }
        }
    }
}

impl std::error::Error for ValidationError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CdMsf {
    pub minutes: u64,
    pub seconds: u64,
    pub frames: u64,
}

impl CdMsf {
    pub fn from_sample_frame(frame: u64, sample_rate_hz: u32) -> Result<Self, ValidationError> {
        if sample_rate_hz == 0 {
            return Err(ValidationError::InvalidSampleRate { sample_rate_hz });
        }
        let total_cd_frames = frames_to_cd_frames(frame, sample_rate_hz);
        Ok(Self::from_cd_frames(total_cd_frames))
    }

    pub fn from_cd_frames(total_cd_frames: u64) -> Self {
        let total_seconds = total_cd_frames / CD_FRAMES_PER_SECOND;
        let frames = total_cd_frames % CD_FRAMES_PER_SECOND;
        let minutes = total_seconds / 60;
        let seconds = total_seconds % 60;
        Self {
            minutes,
            seconds,
            frames,
        }
    }

    pub fn to_total_cd_frames(self) -> u64 {
        (self.minutes * 60 + self.seconds) * CD_FRAMES_PER_SECOND + self.frames
    }

    pub fn format_cue(self) -> String {
        format!("{:02}:{:02}:{:02}", self.minutes, self.seconds, self.frames)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CdTrackEntry {
    pub track_number: u8,
    pub source_id: String,
    pub title: String,
    pub start_msf: CdMsf,
    pub duration_cd_frames: u64,
    pub pregap_msf: Option<CdMsf>,
    pub isrc: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CdExportManifest {
    pub title: String,
    pub performer: String,
    pub total_cd_frames: u64,
    pub tracks: Vec<CdTrackEntry>,
}

impl CdExportManifest {
    pub fn render_cue_sheet(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("TITLE \"{}\"\n", escape_quoted(&self.title)));
        out.push_str(&format!(
            "PERFORMER \"{}\"\n",
            escape_quoted(&self.performer)
        ));
        for track in &self.tracks {
            out.push_str(&format!("  TRACK {:02} AUDIO\n", track.track_number));
            out.push_str(&format!("    TITLE \"{}\"\n", escape_quoted(&track.title)));
            if let Some(isrc) = &track.isrc {
                out.push_str(&format!("    ISRC {isrc}\n"));
            }
            if let Some(pregap) = track.pregap_msf {
                let pregap_frames = pregap.to_total_cd_frames();
                let start_frames = track.start_msf.to_total_cd_frames();
                let index00_frames = start_frames.saturating_sub(pregap_frames);
                let index00 = CdMsf::from_cd_frames(index00_frames);
                out.push_str(&format!("    INDEX 00 {}\n", index00.format_cue()));
            }
            out.push_str(&format!("    INDEX 01 {}\n", track.start_msf.format_cue()));
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PodcastChapterEntry {
    pub index: usize,
    pub source_id: String,
    pub title: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub url: Option<String>,
    pub toc_visible: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PodcastChapterManifest {
    pub title: String,
    pub total_duration_ms: u64,
    pub chapters: Vec<PodcastChapterEntry>,
}

impl PodcastChapterManifest {
    pub fn render_chapter_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("# {}\n", self.title.trim()));
        for chapter in &self.chapters {
            let start = format_timestamp_ms(chapter.start_ms);
            let end = format_timestamp_ms(chapter.end_ms);
            let visibility = if chapter.toc_visible {
                "显示"
            } else {
                "隐藏"
            };
            out.push_str(&format!(
                "{:02}. [{} -> {}] {} ({visibility})",
                chapter.index, start, end, chapter.title
            ));
            if let Some(url) = &chapter.url {
                out.push_str(&format!(" <{url}>"));
            }
            out.push('\n');
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionTreeSummary {
    pub depths: BTreeMap<RegionId, usize>,
    pub max_depth_used: usize,
    pub root_ids: Vec<RegionId>,
}

pub fn frames_to_cd_frames(frame: u64, sample_rate_hz: u32) -> u64 {
    let numerator = u128::from(frame) * u128::from(CD_FRAMES_PER_SECOND);
    let denominator = u128::from(sample_rate_hz);
    let rounded = (numerator + denominator / 2) / denominator;
    u64::try_from(rounded).unwrap_or(u64::MAX)
}

pub fn frames_to_ms(frame: u64, sample_rate_hz: u32) -> u64 {
    let numerator = u128::from(frame) * 1_000u128;
    let denominator = u128::from(sample_rate_hz);
    let rounded = (numerator + denominator / 2) / denominator;
    u64::try_from(rounded).unwrap_or(u64::MAX)
}

pub fn format_timestamp_ms(ms: u64) -> String {
    let total_seconds = ms / 1_000;
    let millis = ms % 1_000;
    let hours = total_seconds / 3_600;
    let minutes = (total_seconds % 3_600) / 60;
    let seconds = total_seconds % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{millis:03}")
}

pub fn validate_timeline(doc: &TimelineDocument) -> Result<RegionTreeSummary, ValidationError> {
    if doc.sample_rate_hz == 0 {
        return Err(ValidationError::InvalidSampleRate {
            sample_rate_hz: doc.sample_rate_hz,
        });
    }
    if doc.title.trim().is_empty() {
        return Err(ValidationError::EmptyDocumentTitle);
    }
    if doc.total_frames == 0 {
        return Err(ValidationError::ZeroTimelineLength);
    }

    let mut marker_ids = BTreeSet::new();
    for marker in &doc.markers {
        validate_id("标记", &marker.id.0)?;
        if !marker_ids.insert(marker.id.0.clone()) {
            return Err(ValidationError::DuplicateMarkerId {
                id: marker.id.0.clone(),
            });
        }
        validate_label("标记", &marker.id.0, &marker.label)?;
        if marker.position_frame > doc.total_frames {
            return Err(ValidationError::MarkerOutOfBounds {
                id: marker.id.0.clone(),
                position_frame: marker.position_frame,
                total_frames: doc.total_frames,
            });
        }
        if let Some(isrc) = &marker.isrc {
            validate_isrc(&marker.id.0, isrc)?;
        }
        if let Some(url) = &marker.url {
            validate_url(&marker.id.0, url)?;
        }
    }

    let mut region_map: BTreeMap<RegionId, &TimelineRegion> = BTreeMap::new();
    for region in &doc.regions {
        validate_id("区间", &region.id.0)?;
        if region_map.contains_key(&region.id) {
            return Err(ValidationError::DuplicateRegionId {
                id: region.id.0.clone(),
            });
        }
        validate_label("区间", &region.id.0, &region.label)?;
        if region.start_frame >= region.end_frame {
            return Err(ValidationError::InvalidRegionRange {
                id: region.id.0.clone(),
                start_frame: region.start_frame,
                end_frame: region.end_frame,
            });
        }
        if region.end_frame > doc.total_frames {
            return Err(ValidationError::RegionOutOfBounds {
                id: region.id.0.clone(),
                end_frame: region.end_frame,
                total_frames: doc.total_frames,
            });
        }
        if let Some(isrc) = &region.isrc {
            validate_isrc(&region.id.0, isrc)?;
        }
        if let Some(url) = &region.url {
            validate_url(&region.id.0, url)?;
        }
        region_map.insert(region.id.clone(), region);
    }

    let mut depths: BTreeMap<RegionId, usize> = BTreeMap::new();
    let mut root_ids = Vec::new();
    let mut max_depth_used = 0usize;

    for region in &doc.regions {
        if let Some(parent_id) = &region.parent_id {
            if parent_id == &region.id {
                return Err(ValidationError::SelfParentReference {
                    id: region.id.0.clone(),
                });
            }
            let Some(parent) = region_map.get(parent_id) else {
                return Err(ValidationError::MissingParentRegion {
                    id: region.id.0.clone(),
                    parent_id: parent_id.0.clone(),
                });
            };
            if region.start_frame < parent.start_frame || region.end_frame > parent.end_frame {
                return Err(ValidationError::ChildExceedsParentBounds {
                    id: region.id.0.clone(),
                    parent_id: parent_id.0.clone(),
                });
            }
        } else {
            root_ids.push(region.id.clone());
        }
    }

    for region in &doc.regions {
        let mut visited = BTreeSet::new();
        visited.insert(region.id.0.clone());
        let mut depth = 1usize;
        let mut cursor = region.parent_id.as_ref();
        while let Some(parent_id) = cursor {
            if !visited.insert(parent_id.0.clone()) {
                return Err(ValidationError::RegionCycleDetected {
                    id: region.id.0.clone(),
                });
            }
            depth += 1;
            if depth > MAX_NESTING_DEPTH {
                return Err(ValidationError::NestingDepthExceeded {
                    id: region.id.0.clone(),
                    depth,
                    max_depth: MAX_NESTING_DEPTH,
                });
            }
            cursor = region_map.get(parent_id).and_then(|p| p.parent_id.as_ref());
        }
        if depth > max_depth_used {
            max_depth_used = depth;
        }
        depths.insert(region.id.clone(), depth);
    }

    for i in 0..doc.regions.len() {
        for j in (i + 1)..doc.regions.len() {
            let a = &doc.regions[i];
            let b = &doc.regions[j];
            if has_partial_overlap(a, b) {
                return Err(ValidationError::PartialRegionOverlap {
                    first_id: a.id.0.clone(),
                    second_id: b.id.0.clone(),
                });
            }
        }
    }

    root_ids.sort();
    Ok(RegionTreeSummary {
        depths,
        max_depth_used,
        root_ids,
    })
}

pub fn build_export_manifest(
    doc: &TimelineDocument,
    target: ExportTarget,
) -> Result<String, ValidationError> {
    match target {
        ExportTarget::CdCueSheet => build_cd_manifest(doc).map(|m| m.render_cue_sheet()),
        ExportTarget::PodcastChapters => {
            build_podcast_manifest(doc).map(|m| m.render_chapter_text())
        }
    }
}

pub fn build_cd_manifest(doc: &TimelineDocument) -> Result<CdExportManifest, ValidationError> {
    validate_timeline(doc)?;

    let mut raw_tracks: Vec<(u64, u64, String, String, u64, Option<String>)> = Vec::new();
    for region in &doc.regions {
        if region.kind == RegionKind::CdTrack {
            raw_tracks.push((
                region.start_frame,
                region.end_frame,
                region.id.0.clone(),
                region.label.trim().to_string(),
                region.pregap_frames,
                region.isrc.as_ref().map(|s| s.to_ascii_uppercase()),
            ));
        }
    }

    if raw_tracks.is_empty() {
        let mut cd_markers: Vec<&TimelineMarker> = doc
            .markers
            .iter()
            .filter(|m| m.kind == MarkerKind::CdTrackIndex)
            .collect();
        cd_markers.sort_by_key(|m| (m.position_frame, m.id.0.as_str()));
        for idx in 0..cd_markers.len() {
            let current = cd_markers[idx];
            let next_start = cd_markers
                .get(idx + 1)
                .map(|m| m.position_frame)
                .unwrap_or(doc.total_frames);
            raw_tracks.push((
                current.position_frame,
                next_start,
                current.id.0.clone(),
                current.label.trim().to_string(),
                0,
                current.isrc.as_ref().map(|s| s.to_ascii_uppercase()),
            ));
        }
    }

    if raw_tracks.is_empty() {
        return Err(ValidationError::CdNoTracksFound);
    }

    raw_tracks.sort_by_key(|t| (t.0, t.1));

    if raw_tracks.len() > MAX_CD_TRACKS {
        return Err(ValidationError::CdTrackLimitExceeded {
            count: raw_tracks.len(),
            max_tracks: MAX_CD_TRACKS,
        });
    }

    let mut seen_starts = BTreeSet::new();
    let mut entries = Vec::with_capacity(raw_tracks.len());
    for (idx, (start_frame, end_frame, source_id, title, pregap_frames, isrc)) in
        raw_tracks.into_iter().enumerate()
    {
        if !seen_starts.insert(start_frame) {
            return Err(ValidationError::DuplicateCdTrackPosition { frame: start_frame });
        }
        let start_cd = frames_to_cd_frames(start_frame, doc.sample_rate_hz);
        let end_cd = frames_to_cd_frames(end_frame, doc.sample_rate_hz);
        let duration_cd = end_cd.saturating_sub(start_cd);
        if duration_cd < MIN_CD_TRACK_FRAMES {
            return Err(ValidationError::CdTrackTooShort {
                id: source_id,
                frames_75fps: duration_cd,
                min_frames_75fps: MIN_CD_TRACK_FRAMES,
            });
        }
        let pregap_msf = if pregap_frames > 0 {
            Some(CdMsf::from_sample_frame(pregap_frames, doc.sample_rate_hz)?)
        } else {
            None
        };
        let track_number = u8::try_from(idx + 1).unwrap_or(u8::MAX);
        entries.push(CdTrackEntry {
            track_number,
            source_id,
            title,
            start_msf: CdMsf::from_cd_frames(start_cd),
            duration_cd_frames: duration_cd,
            pregap_msf,
            isrc,
        });
    }

    Ok(CdExportManifest {
        title: doc.title.trim().to_string(),
        performer: doc
            .performer
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("未知演奏者")
            .to_string(),
        total_cd_frames: frames_to_cd_frames(doc.total_frames, doc.sample_rate_hz),
        tracks: entries,
    })
}

pub fn build_podcast_manifest(
    doc: &TimelineDocument,
) -> Result<PodcastChapterManifest, ValidationError> {
    validate_timeline(doc)?;

    let mut raw_chapters: Vec<(u64, u64, String, String, Option<String>, bool)> = Vec::new();
    for region in &doc.regions {
        if matches!(
            region.kind,
            RegionKind::PodcastChapter | RegionKind::PodcastAdBreak
        ) {
            raw_chapters.push((
                region.start_frame,
                region.end_frame,
                region.id.0.clone(),
                region.label.trim().to_string(),
                region.url.as_ref().map(|s| s.trim().to_string()),
                !region.silent_chapter && region.kind != RegionKind::PodcastAdBreak,
            ));
        }
    }

    if raw_chapters.is_empty() {
        let mut markers: Vec<&TimelineMarker> = doc
            .markers
            .iter()
            .filter(|m| m.kind == MarkerKind::PodcastChapter)
            .collect();
        markers.sort_by_key(|m| (m.position_frame, m.id.0.as_str()));
        for idx in 0..markers.len() {
            let current = markers[idx];
            let next_start = markers
                .get(idx + 1)
                .map(|m| m.position_frame)
                .unwrap_or(doc.total_frames);
            raw_chapters.push((
                current.position_frame,
                next_start,
                current.id.0.clone(),
                current.label.trim().to_string(),
                current.url.as_ref().map(|s| s.trim().to_string()),
                true,
            ));
        }
    }

    if raw_chapters.is_empty() {
        return Err(ValidationError::PodcastNoChaptersFound);
    }

    if raw_chapters.len() > MAX_PODCAST_CHAPTERS {
        return Err(ValidationError::PodcastChapterLimitExceeded {
            count: raw_chapters.len(),
            max_chapters: MAX_PODCAST_CHAPTERS,
        });
    }

    raw_chapters.sort_by_key(|c| (c.0, c.1));

    let mut entries = Vec::with_capacity(raw_chapters.len());
    for i in 0..raw_chapters.len() {
        if i > 0 {
            let prev = &raw_chapters[i - 1];
            let curr = &raw_chapters[i];
            if curr.0 < prev.1 {
                return Err(ValidationError::PodcastChapterOverlap {
                    first_id: prev.2.clone(),
                    second_id: curr.2.clone(),
                });
            }
        }
        let (start_frame, end_frame, source_id, title, url, toc_visible) = &raw_chapters[i];
        let start_ms = frames_to_ms(*start_frame, doc.sample_rate_hz);
        let end_ms = frames_to_ms(*end_frame, doc.sample_rate_hz);
        let duration_ms = end_ms.saturating_sub(start_ms);
        if duration_ms < MIN_PODCAST_CHAPTER_MS {
            return Err(ValidationError::PodcastChapterTooShort {
                id: source_id.clone(),
                duration_ms,
                min_duration_ms: MIN_PODCAST_CHAPTER_MS,
            });
        }
        entries.push(PodcastChapterEntry {
            index: i + 1,
            source_id: source_id.clone(),
            title: title.clone(),
            start_ms,
            end_ms,
            url: url.clone(),
            toc_visible: *toc_visible,
        });
    }

    Ok(PodcastChapterManifest {
        title: doc.title.trim().to_string(),
        total_duration_ms: frames_to_ms(doc.total_frames, doc.sample_rate_hz),
        chapters: entries,
    })
}

fn validate_id(entity: &'static str, id: &str) -> Result<(), ValidationError> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::EmptyIdentifier { entity });
    }
    if trimmed.chars().count() > MAX_ID_CHARS {
        return Err(ValidationError::IdentifierTooLong {
            entity,
            id: id.to_string(),
            max_chars: MAX_ID_CHARS,
        });
    }
    Ok(())
}

fn validate_label(entity: &'static str, id: &str, label: &str) -> Result<(), ValidationError> {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::EmptyLabel {
            entity,
            id: id.to_string(),
        });
    }
    if trimmed.chars().count() > MAX_LABEL_CHARS {
        return Err(ValidationError::LabelTooLong {
            entity,
            id: id.to_string(),
            max_chars: MAX_LABEL_CHARS,
        });
    }
    Ok(())
}

fn validate_isrc(id: &str, isrc: &str) -> Result<(), ValidationError> {
    let trimmed = isrc.trim();
    let valid = trimmed.len() == ISRC_LEN && trimmed.bytes().all(|b| b.is_ascii_alphanumeric());
    if !valid {
        return Err(ValidationError::InvalidIsrc {
            id: id.to_string(),
            isrc: isrc.to_string(),
        });
    }
    Ok(())
}

fn validate_url(id: &str, url: &str) -> Result<(), ValidationError> {
    let trimmed = url.trim();
    let https_prefix = ["https:", "", ""].join("/");
    let http_prefix = ["http:", "", ""].join("/");
    let has_valid_scheme = trimmed.starts_with(&https_prefix) || trimmed.starts_with(&http_prefix);
    let len_ok = trimmed.chars().count() <= MAX_URL_CHARS && !trimmed.contains(char::is_whitespace);
    let host_present = trimmed
        .split_once(":/")
        .map(|(_, rest)| rest.len() > 2 && !rest.starts_with("/ "))
        .unwrap_or(false);
    if !has_valid_scheme || !len_ok || !host_present {
        return Err(ValidationError::InvalidUrl {
            id: id.to_string(),
            url: url.to_string(),
        });
    }
    Ok(())
}

fn has_partial_overlap(a: &TimelineRegion, b: &TimelineRegion) -> bool {
    let disjoint = a.end_frame <= b.start_frame || b.end_frame <= a.start_frame;
    if disjoint {
        return false;
    }
    let a_contains_b = a.start_frame <= b.start_frame && a.end_frame >= b.end_frame;
    let b_contains_a = b.start_frame <= a.start_frame && b.end_frame >= a.end_frame;
    !(a_contains_b || b_contains_a)
}

fn escape_quoted(input: &str) -> String {
    input.trim().replace('"', "'")
}

#[cfg(test)]
mod tests;
