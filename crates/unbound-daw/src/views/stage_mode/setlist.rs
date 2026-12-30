use serde::{Deserialize, Serialize};

use crate::views::stage_mode::copy::{
    COPY_BADGE_SEAMLESS_END, COPY_BADGE_SEAMLESS_LOADING, COPY_BADGE_SEAMLESS_READY,
    COPY_PRELOAD_FAILED, COPY_PRELOAD_LOADING, COPY_PRELOAD_PENDING, COPY_PRELOAD_READY,
};

pub const MAX_SETLIST_SONGS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SongPreloadState {
    #[default]
    Pending,
    Preloading,
    Ready,
    Failed,
}

impl SongPreloadState {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pending => COPY_PRELOAD_PENDING,
            Self::Preloading => COPY_PRELOAD_LOADING,
            Self::Ready => COPY_PRELOAD_READY,
            Self::Failed => COPY_PRELOAD_FAILED,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageSceneEntry {
    pub id: u32,
    pub name: String,
    pub bars: u16,
    pub cue_hint: String,
}

impl StageSceneEntry {
    pub fn new(id: u32, name: impl Into<String>, bars: u16, cue_hint: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            bars: bars.max(1),
            cue_hint: cue_hint.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetlistSong {
    pub id: u64,
    pub title: String,
    pub bpm_milli: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub total_bars: u32,
    pub key_signature: String,
    pub preload_state: SongPreloadState,
    pub skipped: bool,
    pub cue_note: String,
    pub scenes: Vec<StageSceneEntry>,
}

impl SetlistSong {
    pub fn new(
        id: u64,
        title: impl Into<String>,
        bpm_milli: u32,
        time_sig: (u8, u8),
        total_bars: u32,
        key_signature: impl Into<String>,
    ) -> Self {
        let default_scenes = vec![
            StageSceneEntry::new(1, "前奏", 8, "渐入灯光与合成器铺底"),
            StageSceneEntry::new(2, "主歌", 16, "人声主旋律进入"),
            StageSceneEntry::new(3, "副歌", 16, "全频段鼓组推进"),
            StageSceneEntry::new(4, "尾声", 8, "自然衰减并准备切歌"),
        ];
        Self {
            id,
            title: title.into(),
            bpm_milli: bpm_milli.clamp(40_000, 300_000),
            time_sig_num: time_sig.0.clamp(1, 16),
            time_sig_den: match time_sig.1 {
                2 | 4 | 8 | 16 => time_sig.1,
                _ => 4,
            },
            total_bars: total_bars.max(4),
            key_signature: key_signature.into(),
            preload_state: SongPreloadState::Pending,
            skipped: false,
            cue_note: String::new(),
            scenes: default_scenes,
        }
    }

    pub fn with_cue_note(mut self, cue_note: impl Into<String>) -> Self {
        self.cue_note = cue_note.into();
        self
    }

    pub fn with_scenes(mut self, scenes: Vec<StageSceneEntry>) -> Self {
        if !scenes.is_empty() {
            self.scenes = scenes;
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetlistState {
    pub songs: Vec<SetlistSong>,
    pub current_index: usize,
    pub active_scene_index: usize,
    pub queued_scene_index: Option<usize>,
}

impl Default for SetlistState {
    fn default() -> Self {
        Self::default_stage_setlist()
    }
}

impl SetlistState {
    pub fn default_stage_setlist() -> Self {
        let mut s1 = SetlistSong::new(1, "霓虹夜驰序曲", 124_000, (4, 4), 96, "A 小调")
            .with_cue_note("副歌前两拍全场举手，滤波明度推至七成")
            .with_scenes(vec![
                StageSceneEntry::new(1, "前奏", 8, "低频脉冲渐入"),
                StageSceneEntry::new(2, "主歌", 16, "清脆琶音切入"),
                StageSceneEntry::new(3, "副歌", 16, "全鼓组爆发与主音齐奏"),
                StageSceneEntry::new(4, "桥段", 8, "高通滤波扫频过渡"),
                StageSceneEntry::new(5, "尾声", 8, "混响延音无缝衔接下一首"),
            ]);
        s1.preload_state = SongPreloadState::Ready;

        let mut s2 = SetlistSong::new(2, "星河脉冲节拍", 128_000, (4, 4), 112, "F# 小调")
            .with_cue_note("第二段副歌后切入鼓组独奏八小节")
            .with_scenes(vec![
                StageSceneEntry::new(1, "引子", 8, "合成器铺底进入"),
                StageSceneEntry::new(2, "推进", 16, "底鼓四拍驱动"),
                StageSceneEntry::new(3, "高潮", 24, "全场同步律动"),
                StageSceneEntry::new(4, "收束", 8, "延迟反馈自然收尾"),
            ]);
        s2.preload_state = SongPreloadState::Ready;

        let mut s3 = SetlistSong::new(3, "晨雨慢摇时光", 92_000, (4, 4), 64, "C 大调")
            .with_cue_note("电钢独奏段保持低音量留白，注意人声空气感")
            .with_scenes(vec![
                StageSceneEntry::new(1, "雨声前奏", 8, "环境氛围铺底"),
                StageSceneEntry::new(2, "主歌", 16, "温暖电钢伴奏"),
                StageSceneEntry::new(3, "副歌", 16, "律动贝斯跟进"),
                StageSceneEntry::new(4, "尾奏", 8, "渐弱淡出"),
            ]);
        s3.preload_state = SongPreloadState::Preloading;

        let s4 = SetlistSong::new(4, "赤道律动放克", 116_000, (4, 4), 88, "E 小调")
            .with_cue_note("吉他切分段落配合灯光频闪提示")
            .with_scenes(vec![
                StageSceneEntry::new(1, "贝斯开场", 8, "独奏引出律动"),
                StageSceneEntry::new(2, "主歌", 16, "切分吉他进入"),
                StageSceneEntry::new(3, "副歌", 16, "铜管齐奏加宽声场"),
                StageSceneEntry::new(4, "即兴", 16, "键盘与鼓互动"),
            ]);

        let s5 = SetlistSong::new(5, "穹顶交响间奏", 78_000, (3, 4), 72, "D 大调")
            .with_cue_note("三拍子华尔兹律动，注意大跨度混响空间")
            .with_scenes(vec![
                StageSceneEntry::new(1, "弦乐序幕", 12, "大提琴长音铺陈"),
                StageSceneEntry::new(2, "展开", 24, "高音弦乐叠奏"),
                StageSceneEntry::new(3, "终章", 12, "平滑转入压轴曲"),
            ]);

        let s6 = SetlistSong::new(6, "终夜安可狂欢", 132_000, (4, 4), 128, "G 大调")
            .with_cue_note("压轴返场曲，主输出限幅保护全程保持开启")
            .with_scenes(vec![
                StageSceneEntry::new(1, "倒数开场", 8, "全场倒数四拍齐唱"),
                StageSceneEntry::new(2, "主歌", 16, "高速四拍推进"),
                StageSceneEntry::new(3, "终极副歌", 32, "彩带释放与全频段满载"),
                StageSceneEntry::new(4, "谢幕尾声", 8, "长混响定格收场"),
            ]);

        Self {
            songs: vec![s1, s2, s3, s4, s5, s6],
            current_index: 0,
            active_scene_index: 2,
            queued_scene_index: Some(3),
        }
    }

    pub fn with_songs(mut songs: Vec<SetlistSong>) -> Self {
        songs.truncate(MAX_SETLIST_SONGS);
        if let Some(first) = songs.first_mut() {
            first.preload_state = SongPreloadState::Ready;
        }
        if let Some(second) = songs.get_mut(1) {
            second.preload_state = SongPreloadState::Ready;
        }
        Self {
            songs,
            current_index: 0,
            active_scene_index: 0,
            queued_scene_index: None,
        }
    }

    pub fn len(&self) -> usize {
        self.songs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.songs.is_empty()
    }

    pub fn current_song(&self) -> Option<&SetlistSong> {
        self.songs.get(self.current_index)
    }

    pub fn active_scene(&self) -> Option<&StageSceneEntry> {
        self.current_song()
            .and_then(|song| song.scenes.get(self.active_scene_index))
    }

    pub fn next_playable_index(&self) -> Option<usize> {
        if self.songs.is_empty() {
            return None;
        }
        ((self.current_index + 1)..self.songs.len()).find(|&idx| !self.songs[idx].skipped)
    }

    pub fn prev_playable_index(&self) -> Option<usize> {
        if self.songs.is_empty() || self.current_index == 0 {
            return None;
        }
        (0..self.current_index)
            .rev()
            .find(|&idx| !self.songs[idx].skipped)
    }

    pub fn next_song(&self) -> Option<&SetlistSong> {
        self.next_playable_index()
            .and_then(|idx| self.songs.get(idx))
    }

    pub fn seamless_transition_hint(&self) -> &'static str {
        match self.next_song() {
            Some(next) if next.preload_state == SongPreloadState::Ready => {
                COPY_BADGE_SEAMLESS_READY
            }
            Some(_) => COPY_BADGE_SEAMLESS_LOADING,
            None => COPY_BADGE_SEAMLESS_END,
        }
    }

    pub fn select_index(&mut self, index: usize) -> bool {
        if index >= self.songs.len() || index == self.current_index {
            return false;
        }
        self.current_index = index;
        self.active_scene_index = 0;
        self.queued_scene_index = None;
        self.refresh_preload_window();
        true
    }

    pub fn advance_next(&mut self) -> bool {
        if let Some(next_idx) = self.next_playable_index() {
            self.current_index = next_idx;
            self.active_scene_index = 0;
            self.queued_scene_index = None;
            self.refresh_preload_window();
            true
        } else {
            false
        }
    }

    pub fn step_prev(&mut self) -> bool {
        if let Some(prev_idx) = self.prev_playable_index() {
            self.current_index = prev_idx;
            self.active_scene_index = 0;
            self.queued_scene_index = None;
            self.refresh_preload_window();
            true
        } else {
            false
        }
    }

    pub fn toggle_skip(&mut self, index: usize) -> bool {
        if index >= self.songs.len() || index == self.current_index {
            return false;
        }
        self.songs[index].skipped = !self.songs[index].skipped;
        self.refresh_preload_window();
        true
    }

    pub fn reorder(&mut self, from: usize, to: usize) -> bool {
        if from >= self.songs.len() || to >= self.songs.len() || from == to {
            return false;
        }
        let active_id = self.songs[self.current_index].id;
        let item = self.songs.remove(from);
        self.songs.insert(to, item);
        if let Some(new_idx) = self.songs.iter().position(|s| s.id == active_id) {
            self.current_index = new_idx;
        }
        self.refresh_preload_window();
        true
    }

    pub fn trigger_scene(&mut self, scene_index: usize) -> bool {
        let scene_count = self.current_song().map_or(0, |s| s.scenes.len());
        if scene_index >= scene_count {
            return false;
        }
        self.active_scene_index = scene_index;
        self.queued_scene_index = if scene_index + 1 < scene_count {
            Some(scene_index + 1)
        } else {
            None
        };
        true
    }

    pub fn set_preload_state(&mut self, index: usize, state: SongPreloadState) -> bool {
        if let Some(song) = self.songs.get_mut(index) {
            song.preload_state = state;
            true
        } else {
            false
        }
    }

    pub fn visible_window(&self, max_rows: usize) -> (usize, usize) {
        let total = self.songs.len();
        if total <= max_rows || max_rows == 0 {
            return (0, total);
        }
        let half = max_rows / 2;
        let start = self
            .current_index
            .saturating_sub(half)
            .min(total - max_rows);
        (start, (start + max_rows).min(total))
    }

    fn refresh_preload_window(&mut self) {
        if let Some(curr) = self.songs.get_mut(self.current_index) {
            curr.preload_state = SongPreloadState::Ready;
        }
        if let Some(next_idx) = self.next_playable_index()
            && let Some(next) = self.songs.get_mut(next_idx)
            && next.preload_state == SongPreloadState::Pending
        {
            next.preload_state = SongPreloadState::Ready;
        }
    }
}
