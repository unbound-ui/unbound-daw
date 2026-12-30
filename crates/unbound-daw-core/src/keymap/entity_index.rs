use serde::{Deserialize, Serialize};

use crate::arranger_track::load_arranger_track;
use crate::automation::AutomationTarget;
use crate::id::{AudioClipId, AutomationLaneId, BusId, ClipId, PatchNodeId, TrackId};
use crate::model::Project;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    Clip,
    ArrangerSection,
    FxSlot,
    AutomationLane,
}

impl EntityKind {
    pub const ALL: [Self; 4] = [
        Self::Clip,
        Self::ArrangerSection,
        Self::FxSlot,
        Self::AutomationLane,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Clip => "片段",
            Self::ArrangerSection => "段落标记",
            Self::FxSlot => "效果器槽位",
            Self::AutomationLane => "自动化通道",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EntityLocation {
    MidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        start_tick: u64,
    },
    AudioClip {
        track_id: TrackId,
        clip_id: AudioClipId,
        start_tick: u64,
    },
    ArrangerSection {
        section_id: u64,
        start_tick: u64,
    },
    TrackFxSlot {
        track_id: TrackId,
        node_id: PatchNodeId,
        slot_index: usize,
    },
    BusFxSlot {
        bus_id: BusId,
        node_id: PatchNodeId,
        slot_index: usize,
    },
    MasterFxSlot {
        node_id: PatchNodeId,
        slot_index: usize,
    },
    AutomationLane {
        lane_id: AutomationLaneId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedEntity {
    pub id: String,
    pub kind: EntityKind,
    pub title: String,
    pub subtitle: String,
    pub location: EntityLocation,
    search_blob: String,
    initials_blob: String,
}

impl IndexedEntity {
    pub fn new(
        id: impl Into<String>,
        kind: EntityKind,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        extra_keywords: &[&str],
        location: EntityLocation,
    ) -> Self {
        let id = id.into();
        let title = title.into();
        let subtitle = subtitle.into();
        let (search_blob, initials_blob) =
            build_search_blobs(&title, &subtitle, kind.label_zh(), extra_keywords);
        Self {
            id,
            kind,
            title,
            subtitle,
            location,
            search_blob,
            initials_blob,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntitySearchHit {
    pub entity: IndexedEntity,
    pub score: i32,
}

#[derive(Debug, Clone, Default)]
pub struct GlobalEntityIndex {
    entities: Vec<IndexedEntity>,
}

impl GlobalEntityIndex {
    pub fn new() -> Self {
        Self {
            entities: Vec::new(),
        }
    }

    pub fn from_entities(entities: Vec<IndexedEntity>) -> Self {
        Self { entities }
    }

    pub fn from_project(project: &Project) -> Self {
        let mut entities = Vec::new();

        for (&track_id, track) in &project.tracks {
            let track_name = track.name.as_str();
            for (&clip_id, clip) in &track.clips {
                let start_tick = clip.start.get();
                entities.push(IndexedEntity::new(
                    format!("midi_clip:{}:{}", track_id.get(), clip_id.get()),
                    EntityKind::Clip,
                    clip.name.as_str(),
                    format!("轨道：{track_name} · MIDI 片段"),
                    &["clip", "midi", "pianduan", "pd"],
                    EntityLocation::MidiClip {
                        track_id,
                        clip_id,
                        start_tick,
                    },
                ));
            }
            for (&clip_id, clip) in &track.audio_clips {
                let start_tick = clip.start.get();
                entities.push(IndexedEntity::new(
                    format!("audio_clip:{}:{}", track_id.get(), clip_id.get()),
                    EntityKind::Clip,
                    clip.name.as_str(),
                    format!("轨道：{track_name} · 音频片段"),
                    &["clip", "audio", "wav", "pianduan", "pd"],
                    EntityLocation::AudioClip {
                        track_id,
                        clip_id,
                        start_tick,
                    },
                ));
            }
            for (slot_index, (&node_id, node)) in track.patch.nodes.iter().enumerate() {
                let kind_name = node.kind.as_str();
                entities.push(IndexedEntity::new(
                    format!("track_fx:{}:{}", track_id.get(), node_id.get()),
                    EntityKind::FxSlot,
                    format!("{kind_name}（槽位 {}）", slot_index + 1),
                    format!("轨道：{track_name} · 效果器链"),
                    &["fx", "effect", "slot", "xiaoguoqi", "xgq"],
                    EntityLocation::TrackFxSlot {
                        track_id,
                        node_id,
                        slot_index,
                    },
                ));
            }
        }

        for (&bus_id, bus) in &project.buses {
            let bus_name = bus.name.as_str();
            for (slot_index, (&node_id, node)) in bus.fx_chain.nodes.iter().enumerate() {
                let kind_name = node.kind.as_str();
                entities.push(IndexedEntity::new(
                    format!("bus_fx:{}:{}", bus_id.get(), node_id.get()),
                    EntityKind::FxSlot,
                    format!("{kind_name}（槽位 {}）", slot_index + 1),
                    format!("总线：{bus_name} · 效果器链"),
                    &["fx", "bus", "effect", "zongxian", "xgq"],
                    EntityLocation::BusFxSlot {
                        bus_id,
                        node_id,
                        slot_index,
                    },
                ));
            }
        }

        if let Some(master_fx) = &project.master_fx {
            for (slot_index, (&node_id, node)) in master_fx.nodes.iter().enumerate() {
                let kind_name = node.kind.as_str();
                entities.push(IndexedEntity::new(
                    format!("master_fx:{}", node_id.get()),
                    EntityKind::FxSlot,
                    format!("{kind_name}（母带槽位 {}）", slot_index + 1),
                    "总输出 · 母带效果器链",
                    &["fx", "master", "mudai", "xgq"],
                    EntityLocation::MasterFxSlot {
                        node_id,
                        slot_index,
                    },
                ));
            }
        }

        if let Ok(arranger) = load_arranger_track(project) {
            for section in arranger.sections {
                let section_id = section.id.get();
                let start_tick = section.start_tick.get();
                entities.push(IndexedEntity::new(
                    format!("arranger_section:{section_id}"),
                    EntityKind::ArrangerSection,
                    section.name.as_str(),
                    format!("编曲段落 · 起始拍位 {start_tick}"),
                    &["arranger", "section", "marker", "duanluo", "dl"],
                    EntityLocation::ArrangerSection {
                        section_id,
                        start_tick,
                    },
                ));
            }
        }

        for (&lane_id, lane) in &project.automation_lanes {
            let (title, subtitle) = describe_automation_target(project, &lane.target);
            entities.push(IndexedEntity::new(
                format!("automation_lane:{}", lane_id.get()),
                EntityKind::AutomationLane,
                title,
                subtitle,
                &["automation", "auto", "lane", "zidonghua", "zdh"],
                EntityLocation::AutomationLane { lane_id },
            ));
        }

        Self { entities }
    }

    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    pub fn entities(&self) -> &[IndexedEntity] {
        &self.entities
    }

    pub fn search(
        &self,
        query: &str,
        kind_filter: Option<EntityKind>,
        limit: usize,
    ) -> Vec<EntitySearchHit> {
        let trimmed = query.trim();
        let norm_query = trimmed.to_lowercase();
        let query_tokens: Vec<&str> = norm_query.split_whitespace().collect();

        let mut scored: Vec<(i32, usize)> = Vec::new();
        for (idx, entity) in self.entities.iter().enumerate() {
            if let Some(filter) = kind_filter
                && entity.kind != filter
            {
                continue;
            }
            if query_tokens.is_empty() {
                scored.push((0, idx));
                continue;
            }
            if let Some(score) = score_entity(entity, &query_tokens) {
                scored.push((score, idx));
            }
        }

        scored.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        scored
            .into_iter()
            .take(limit)
            .map(|(score, idx)| EntitySearchHit {
                entity: self.entities[idx].clone(),
                score,
            })
            .collect()
    }
}

fn describe_automation_target(project: &Project, target: &AutomationTarget) -> (String, String) {
    match target {
        AutomationTarget::TrackGainDb { track_id } => {
            let name = project
                .tracks
                .get(track_id)
                .map(|t| t.name.as_str())
                .unwrap_or("未命名轨道");
            (format!("{name} 音量"), format!("轨道：{name} · 增益自动化"))
        }
        AutomationTarget::TrackPan { track_id } => {
            let name = project
                .tracks
                .get(track_id)
                .map(|t| t.name.as_str())
                .unwrap_or("未命名轨道");
            (format!("{name} 声像"), format!("轨道：{name} · 声像自动化"))
        }
        AutomationTarget::TrackSendGainDb { track_id, send_id } => {
            let name = project
                .tracks
                .get(track_id)
                .map(|t| t.name.as_str())
                .unwrap_or("未命名轨道");
            (
                format!("{name} 发送 #{}", send_id.get()),
                format!("轨道：{name} · 发送电平自动化"),
            )
        }
        AutomationTarget::TrackNodeParam {
            track_id,
            param_key,
            ..
        } => {
            let name = project
                .tracks
                .get(track_id)
                .map(|t| t.name.as_str())
                .unwrap_or("未命名轨道");
            (
                format!("{name} · {}", param_key.as_str()),
                format!("轨道：{name} · 参数自动化"),
            )
        }
        AutomationTarget::BusGainDb { bus_id } => {
            let name = project
                .buses
                .get(bus_id)
                .map(|b| b.name.as_str())
                .unwrap_or("未命名总线");
            (format!("{name} 音量"), format!("总线：{name} · 增益自动化"))
        }
        AutomationTarget::BusPan { bus_id } => {
            let name = project
                .buses
                .get(bus_id)
                .map(|b| b.name.as_str())
                .unwrap_or("未命名总线");
            (format!("{name} 声像"), format!("总线：{name} · 声像自动化"))
        }
        AutomationTarget::BusNodeParam {
            bus_id, param_key, ..
        } => {
            let name = project
                .buses
                .get(bus_id)
                .map(|b| b.name.as_str())
                .unwrap_or("未命名总线");
            (
                format!("{name} · {}", param_key.as_str()),
                format!("总线：{name} · 参数自动化"),
            )
        }
        AutomationTarget::MasterNodeParam { param_key, .. } => (
            format!("总输出 · {}", param_key.as_str()),
            "总输出 · 母带参数自动化".to_string(),
        ),
    }
}

fn score_entity(entity: &IndexedEntity, tokens: &[&str]) -> Option<i32> {
    let mut total = 0_i32;
    let title_lower = entity.title.to_lowercase();
    for token in tokens {
        if title_lower == *token {
            total += 140;
        } else if title_lower.starts_with(token) {
            total += 110;
        } else if title_lower.contains(token) {
            total += 85;
        } else if entity.initials_blob.contains(token) {
            total += 75;
        } else if entity.search_blob.contains(token) {
            total += 60;
        } else {
            let sub_score = subsequence_score(&entity.search_blob, token)?;
            total += sub_score;
        }
    }
    Some(total)
}

fn subsequence_score(haystack: &str, needle: &str) -> Option<i32> {
    let mut needle_chars = needle.chars();
    let mut current = needle_chars.next()?;
    let mut matched = 0_i32;
    let mut consecutive = 0_i32;
    let mut max_consecutive = 0_i32;

    for ch in haystack.chars() {
        if ch == current {
            matched += 1;
            consecutive += 1;
            if consecutive > max_consecutive {
                max_consecutive = consecutive;
            }
            match needle_chars.next() {
                Some(next) => current = next,
                None => {
                    return Some(20 + matched * 2 + max_consecutive * 4);
                }
            }
        } else {
            consecutive = 0;
        }
    }
    None
}

fn build_search_blobs(
    title: &str,
    subtitle: &str,
    kind_label: &str,
    extra_keywords: &[&str],
) -> (String, String) {
    let mut full = String::with_capacity(title.len() + subtitle.len() + 64);
    let mut initials = String::with_capacity(32);

    append_normalized_with_pinyin(&mut full, &mut initials, title);
    full.push(' ');
    initials.push(' ');
    append_normalized_with_pinyin(&mut full, &mut initials, subtitle);
    full.push(' ');
    append_normalized_with_pinyin(&mut full, &mut initials, kind_label);
    for kw in extra_keywords {
        full.push(' ');
        full.push_str(&kw.to_lowercase());
    }

    (full, initials)
}

fn append_normalized_with_pinyin(full: &mut String, initials: &mut String, text: &str) {
    let lower = text.to_lowercase();
    full.push_str(&lower);
    let mut prev_alnum = false;
    for ch in lower.chars() {
        if let Some(py) = han_char_pinyin(ch) {
            full.push(' ');
            full.push_str(py);
            if let Some(first) = py.chars().next() {
                initials.push(first);
            }
            prev_alnum = false;
        } else if ch.is_ascii_alphanumeric() {
            if !prev_alnum {
                initials.push(ch);
            }
            prev_alnum = true;
        } else {
            prev_alnum = false;
        }
    }
}

const fn han_char_pinyin(ch: char) -> Option<&'static str> {
    match ch {
        '主' => Some("zhu"),
        '副' => Some("fu"),
        '歌' => Some("ge"),
        '前' => Some("qian"),
        '尾' => Some("wei"),
        '奏' => Some("zou"),
        '桥' => Some("qiao"),
        '段' => Some("duan"),
        '落' => Some("luo"),
        '标' => Some("biao"),
        '记' => Some("ji"),
        '高' => Some("gao"),
        '潮' => Some("chao"),
        '间' => Some("jian"),
        '底' => Some("di"),
        '鼓' => Some("gu"),
        '军' => Some("jun"),
        '镲' => Some("cha"),
        '贝' => Some("bei"),
        '斯' => Some("si"),
        '钢' => Some("gang"),
        '琴' => Some("qin"),
        '吉' => Some("ji"),
        '他' => Some("ta"),
        '弦' => Some("xian"),
        '乐' => Some("yue"),
        '人' => Some("ren"),
        '声' => Some("sheng"),
        '和' => Some("he"),
        '合' => Some("he"),
        '成' => Some("cheng"),
        '器' => Some("qi"),
        '旋' => Some("xuan"),
        '律' => Some("lv"),
        '铺' => Some("pu"),
        '音' => Some("yin"),
        '频' => Some("pin"),
        '量' => Some("liang"),
        '像' => Some("xiang"),
        '色' => Some("se"),
        '混' => Some("hun"),
        '响' => Some("xiang"),
        '延' => Some("yan"),
        '迟' => Some("chi"),
        '压' => Some("ya"),
        '缩' => Some("suo"),
        '均' => Some("jun"),
        '衡' => Some("heng"),
        '滤' => Some("lv"),
        '波' => Some("bo"),
        '失' => Some("shi"),
        '真' => Some("zhen"),
        '饱' => Some("bao"),
        '限' => Some("xian"),
        '幅' => Some("fu"),
        '母' => Some("mu"),
        '带' => Some("dai"),
        '总' => Some("zong"),
        '线' => Some("xian"),
        '轨' => Some("gui"),
        '道' => Some("dao"),
        '片' => Some("pian"),
        '效' => Some("xiao"),
        '果' => Some("guo"),
        '槽' => Some("cao"),
        '位' => Some("wei"),
        '自' => Some("zi"),
        '动' => Some("dong"),
        '化' => Some("hua"),
        '通' => Some("tong"),
        '发' => Some("fa"),
        '送' => Some("song"),
        '电' => Some("dian"),
        '平' => Some("ping"),
        '增' => Some("zeng"),
        '益' => Some("yi"),
        '参' => Some("can"),
        '数' => Some("shu"),
        '编' => Some("bian"),
        '曲' => Some("qu"),
        '组' => Some("zu"),
        '采' => Some("cai"),
        '样' => Some("yang"),
        _ => None,
    }
}
