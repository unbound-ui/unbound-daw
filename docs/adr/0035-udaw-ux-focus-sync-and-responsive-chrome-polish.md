# 0035：.udaw 原生工程桌面 UX、ShortcutContext 真实焦点同步、硬件录音/MIDI 热插拔反馈与顶栏/胶囊排版精修

**Status**: accepted

我们决定在 Epoch 6 Track C（Milestone `#18`：`E6-desktop-ux-focus-visual-matrix`，关联 Spec `#136`，规划基线 `#1#issuecomment-8125183841`，对齐 Track A 冻结契约 `#134#issuecomment-8125318458`）落地桌面端交互体验、焦点隔离与状态栏排版精修：
1. **`.udaw` 原生文件打开/保存桌面 UX（`A6-1` UI）**：在桌面顶栏与标题区提供打开/保存工程入口、工程名与资产打包状态反馈，消费 Track A 冻结的 `ProjectBundleManifest` / `LoadedProjectBundle` / `MissingBundledAsset` 视图投影，Wave 2 接通 `app/shortcuts.rs` 与 `bridge` 真实 `.udaw` 读写链路（消除当前空操作占位）；
2. **`ShortcutContext.text_input_focused` 真实焦点同步机制（`A6-1`）**：在 `views/shortcuts.rs` 引入纯逻辑焦点追踪器 `TextInputFocusTracker` 并挂载至 `WorkspaceViewState`，由 Wave 2 在 `app/events.rs` 与 `app/shortcuts.rs` 同步真实文本框聚焦/失焦状态，彻底消除 `text_input_focused: false` 硬编码，确保文本输入期间精准抑制全局单键快捷键；
3. **实时音频录音臂与硬件 MIDI 热插拔状态反馈（`A6-3` UI）**：消费 Track A 冻结的 `AudioRecordState`、`AudioInputDeviceInfo` 与 `MidiHotplugEvent`，在音轨头与顶部走带栏呈现音频录音臂、输入设备选择、录制中实时峰值/丢帧告警以及 MIDI 端口热插拔连接/断开（含活动端口断开回退）提示；
4. **顶部走带栏 MIDI 控件分组与窄屏省略（`J6-4`）**：将 `views/transport.rs` 重构为四个高内聚视觉分组，在 `viewport_width <= 1080px` 时启用受控省略与紧凑间距；
5. **协同条徽章与右侧 Toast 导出胶囊独立宽度/省略策略（`J6-5`）**：在 `views/layout/{chrome,toast}.rs` 引入独立宽度配额与窄屏紧凑文案，消除长文件名与协同徽章互相挤压；
6. **导出完成胶囊权威 `ExportAcousticSummary` 响度口径与统一单位展示（`J6-8`）**：在 `unbound-daw-core::acoustic` 冻结单一真源 `ExportAcousticSummary`，由 `views/layout/toast.rs` 统一按 `LUFS` / `dBTP` 单位与固定小数精度格式化，Wave 2 在 `bridge/export.rs` 统一产出与消费，消除 Toast 与 ITU-R BS.1770 门禁报告的数值及单位漂移。

全链路严守纯 Rust + 原生 `unbound-ui`（Vulkan 1.3）、`crates/unbound-daw/src/**` 全部文件严格 **`< 550` LOC**、全仓零 `unsafe` / 零 `extern` / 零 `.rs` 解释性注释（禁止 `//`、`///`、`//!`、`/* */`）、以及 `.pengj-templates/gate.toml [ui_copy]` 零内部工程术语红线。

## Context

截至 Epoch 5 合龙基线（`main` @ `1507ab08b37833a64c6b76ae889b35c90086ad19`，154/154 测试全绿），桌面端在工程工作流、输入保护与多分辨率排版层面仍存在六项明确缺口：

1. **`.udaw` 工程打开/保存尚未闭合（`A6-1`）**：`crates/unbound-daw/src/app/shortcuts.rs` 中的 `run_file_dialog` 对 `FileDialogKind::OpenProject | FileDialogKind::SaveProject` 仍为直接返回 `Ok(self.bridge.snapshot())` 的空操作占位，且顶栏与状态栏缺少工程文件打开/保存按钮与资产打包/缺失资产的非阻塞桌面提示。
2. **输入焦点保护未接入真实焦点源（`A6-1`）**：`crates/unbound-daw/src/views/shortcuts.rs` 已实现 `resolve_global_shortcut` 在 `ctx.text_input_focused == true` 时抑制无修饰单键、仅放行 `Escape` 与 `Primary` 修饰组合键，但 `crates/unbound-daw/src/app/shortcuts.rs` 构造 `ShortcutContext` 时仍硬编码 `text_input_focused: false`，导致在输入框键入时按 `Space`、`R`、`L`、`A`、`S`、`1..4`、`Delete`/`Backspace` 存在误触全局走带或删剪风险。
3. **实时音频录制与 MIDI 热插拔缺少桌面可视化反馈（`A6-3`）**：Track A 在 `ADR-0032` 冻结了 `AudioRecordState`（`Idle`/`Armed`/`Recording`/`Finalizing`/`Failed`）、`AudioInputDeviceInfo` 与 `MidiHotplugEvent`（`Connected`/`Disconnected { port, was_active }`），现有 `views/transport.rs` 与 `views/tracks.rs` 仅支持 MIDI 录谱静态端口快照，尚无音频输入武装态、录制中丢帧提示及热插拔瞬态提示。
4. **顶部走带栏控件平铺导致窄屏拥挤（`J6-4`）**：`crates/unbound-daw/src/views/transport.rs` 将播放/停止/循环、MIDI 录谱/模式/端口/预备拍/脉冲、BPM/拍号/位置/CPU、撤销/重做/导出/主题全部平铺在同一 `.row().gap(8.0)` 容器内，缺少视觉分组，也未对长设备名执行窄屏省略。
5. **协同条徽章与 Toast 导出胶囊互相挤压（`J6-5`）**：`crates/unbound-daw/src/views/mod.rs` 在 `daw_ws_collab_row` 中仅以硬编码 `collab_reserve`（`490.0` / `370.0`）粗略估算剩余宽度，当协同待审数、差异幽灵层徽章与自动混音阶段徽章同时出现，且右侧显示长文件名导出胶囊时，双方缺乏独立上限与省略策略，极易在 `1280px` 或 `< 1100px` 窄屏下发生挤压裁切。
6. **导出完成胶囊响度与门禁报告口径/单位不一致（`J6-8`）**：`crates/unbound-daw/src/bridge/export.rs` 中 `format_export_toast_detail` 当前格式化为 `"{} KB · {:.1} LUFS · {:.1} dB"`，使用 `detailed.core.peak_dbfs` 与单位 `dB`，而非权威 ITU-R BS.1770 报告与门禁使用的 `true_peak_dbtp`（`dBTP`），且缺少跨层共享的 `ExportAcousticSummary` 单一真源结构体，导致 Toast 读数与声学门禁报告出现口径与单位漂移。

## Decision

### 1. `.udaw` 原生文件打开/保存桌面 UX（`A6-1` UI）

- **视图摘要投影（Wave 1C · `views/mod.rs` / `views/transport.rs`）**：
  - 在 `WorkspaceViewState` 新增只读视图投影 `project_bundle: ProjectBundleUiSummary`（纯展示结构，不持有 I/O 句柄）：
    - `project_name: String`（自然中文默认名，如 `未命名工程`）
    - `has_unsaved_changes: bool`
    - `bundled_asset_count: usize`
    - `missing_asset_count: usize`
    - `last_saved_label: Option<String>`（如 `已打包 2 个音频素材`）
  - 顶栏工程与走带分组新增紧凑按钮 `KEY_OPEN_PROJECT_BTN`（「打开工程」，派发 `WorkspaceAction::RequestOpenProject`）与 `KEY_SAVE_PROJECT_BTN`（「保存工程」，派发 `WorkspaceAction::RequestSaveProject`），在 `has_unsaved_changes == true` 时显示轻量状态点/徽标（如 `未保存`），在 `missing_asset_count > 0` 时展示高对比告警徽标（如 `缺失 1 个音频素材`）。
  - 全部文件对话框继续通过 `views/file_dialog.rs` 的 `FileDialogPort`（过滤规则 `FILTER_PROJECT`：`工程文件` / `["udaw"]`）触发，保持无头测试 100% 确定性。
- **Wave 2 总装接线边界（`app/shortcuts.rs`、`bridge/**`、`control/**`）**：
  - Wave 2 替换 `app/shortcuts.rs` 中 `FileDialogKind::OpenProject | FileDialogKind::SaveProject` 的空操作分支：
    - 保存时调用 Track A 提供的 `save_project_bundle(&path, &project, &assets)`，返回 `ProjectBundleManifest` 并刷新 `ProjectBundleUiSummary` 与完成 Toast（如 `已保存工程：demo.udaw`，详情 `已打包 N 个素材`）；
    - 打开时调用 `load_project_bundle_lenient(&path, &registry)`，将 `LoadedProjectBundle` 加载至活动工程；若 `missing_assets` 非空，则以非阻塞警告 Toast 提示缺失素材数量与名称，允许工程正常打开继续编辑；
    - 严守 Windows `FlushFileBuffers` 原子写盘规则（由 `unbound-daw-core::bundle` 封装保证）。

### 2. `ShortcutContext.text_input_focused` 真实焦点同步机制（`A6-1`）

- **纯逻辑焦点追踪器（Wave 1C · `views/shortcuts.rs`）**：
  - 在 `crates/unbound-daw/src/views/shortcuts.rs` 新增：
    - `TextInputFieldKind`：`ProjectTitle`、`TrackRename`、`AutomationValueInput`、`SearchFilter`、`ParamNumericInput`；
    - `TextInputFocusTracker`：维护 `active_input_key: Option<u64>` 与 `active_field_kind: Option<TextInputFieldKind>`，提供确定性状态迁移 API：
      - `focus(&mut self, widget_key: u64, kind: TextInputFieldKind) -> bool`
      - `blur(&mut self, widget_key: u64) -> bool`
      - `clear(&mut self) -> bool`
      - `is_text_input_focused(&self) -> bool`
      - `active_input_key(&self) -> Option<u64>`
    - 辅助构造函数 `build_shortcut_context(focus: &TextInputFocusTracker, has_selected_clip: bool, has_selected_automation_point: bool, recording_active: bool) -> ShortcutContext`。
  - 在 `WorkspaceViewState` 挂载 `pub text_input_focus: TextInputFocusTracker`，并新增 `WorkspaceAction::SetTextInputFocus { widget_key: Option<u64>, kind: Option<TextInputFieldKind> }`。
  - **快捷键抑制矩阵（保持并强化）**：
    - `text_input_focused == true` 时：屏蔽所有无修饰单键（`Space`、`R`、`L`、`A`、`S`、`M`、`1..4`、`Delete`、`Backspace` 等），仅允许：
      1. `Escape` → `ShortcutCommand::CancelActiveEdit`（触发即刻失焦 `text_input_focus.clear()`，保证一键安全退出输入态）；
      2. 带 `Primary` 修饰键（`Ctrl` / `Cmd`）的全局组合键（如 `Ctrl/Cmd+S` 保存、`Ctrl/Cmd+O` 打开、`Ctrl/Cmd+Z` 撤销）。
    - `text_input_focused == false` 时：恢复全部 `DEFAULT_DAW_SHORTCUTS` 全局走带与编辑快捷键。
  - Wave 1C 在 `views/shortcuts.rs` 与 `crates/unbound-daw/tests/integration/` 补齐焦点进入、同控件重入、跨控件切换、失焦、点击画布清除与 `Escape` 退出全矩阵单元测试。
- **Wave 2 真机事件同步（`app/events.rs` & `app/shortcuts.rs`）**：
  - Wave 2 移除 `app/shortcuts.rs` 中的 `text_input_focused: false` 硬编码，改为调用 `build_shortcut_context(&self.workspace.text_input_focus, ...)`；
  - 在 `app/events.rs` 中将文本输入控件的聚焦/失焦事件、点击非输入画布区以及 `ShortcutCommand::CancelActiveEdit` 统一同步回 `self.workspace.text_input_focus`；
  - 在 `control/inspect.rs` 暴露只读字段 `text_input_focused: bool`，并在控制面提供焦点设置命令供自动化集成测试与视觉回归验证。

### 3. 实时音频录音臂与硬件 MIDI 热插拔状态反馈（`A6-3` UI）

- **只读消费 Track A 冻结契约（`#134#issuecomment-8125318458`）**：
  - 视图层直接消费 `unbound_daw_core::audio_record::{AudioInputDeviceInfo, AudioRecordState, MidiHotplugEvent}`，不接触 `cpal`、`midir` 或任何音频线程实现。
  - 在 `WorkspaceViewState` 新增：
    - `pub audio_record_state: AudioRecordState`
    - `pub audio_input_devices: Vec<AudioInputDeviceInfo>`
    - `pub selected_audio_input_id: Option<String>`
    - `pub last_midi_hotplug: Option<MidiHotplugNotice>`（封装 `MidiHotplugEvent` 转换后的自然中文提示文案与告警级别）
  - **音轨头与顶栏可视化反馈（Wave 1C · `views/tracks.rs` & `views/transport/`）**：
    - 当某音轨处于 `AudioRecordState::Armed { track_id, .. }` 时，音轨头高亮「音频待录」徽标；处于 `Recording { track_id, dropped_frames, peak_l, peak_r, .. }` 时，显示实时录音状态、双声道输入峰值提示与丢帧告警（`dropped_frames > 0` 时显示 `丢帧 {n}` 告警徽标）；处于 `Finalizing` 时显示 `正在落盘`；处于 `Failed { .. }` 时在 Toast 显示自然中文错误提示；
    - 顶栏提供音频输入设备切换按钮（`KEY_AUDIO_INPUT_BTN`，派发 `WorkspaceAction::CycleAudioInputDevice`）与录音开关；
    - 收到 `MidiHotplugEvent::Connected { port }` 时显示轻量状态提示（如 `已接入 MIDI 设备：{name}`）；收到 `MidiHotplugEvent::Disconnected { port, was_active: true }` 时显示高对比告警 Toast（如 `当前 MIDI 设备已断开：{name}，已切回待机`），确保现场演奏或录谱拔插设备时反馈明确。

### 4. `J6-4`：顶部走带栏 MIDI 控件分组与窄屏省略排版

- **四分组视觉架构（`views/transport/`）**：
  - 为避免 `views/transport.rs`（当前 `282` LOC）在叠加 `.udaw` 按钮、音频录音反馈与窄屏分组逻辑后逼近 `550` LOC，Wave 1C 可按需将其目录化为 `views/transport/{mod.rs, midi_group.rs}`（每个文件 `< 320` LOC，且通过 `mod.rs` 保持全部既有 `pub` 函数与 `KEY_*` 100% 向后兼容）。
  - 顶栏横向容器划分为 4 个独立分组容器，组间使用清晰间距与轻量分组底色/边框区分：
    1. **工程与走带组**：打开工程、保存工程、播放/暂停、停止、循环；
    2. **MIDI 与录音输入组**（独立视觉胶囊容器 `daw_transport_midi_group`）：录谱/停录、过录/覆盖、MIDI 端口选择器、音频输入选择器、预备拍与输入脉冲徽标；
    3. **速度与定位组**：`-5` / `BPM` / 变更徽标 / `+5`、拍号、小节位置、CPU/XRun 徽标；
    4. **编辑与视图组**：撤销、重做、导出 WAV、深/浅主题切换。
- **窄屏省略策略（`TRANSPORT_NARROW_WIDTH_PX = 1080.0`）**：
  - 新增 `build_title_and_transport_for_viewport(..., viewport_width: f32, view)`（既有 `build_title_and_transport_full` 委托默认 `1280.0` 保持兼容）；
  - 当 `viewport_width <= 1080.0` 时：
    - 顶栏外层 `gap` 由 `8.0` 收敛为 `4.0`，MIDI 分组内 `gap` 收敛为 `3.0`；
    - 新增纯函数 `elide_transport_port_label(raw: &str, max_chars: usize) -> String`，窄屏下将 MIDI/音频设备名限制在 `<= 10` 字符（保留首尾辨识度，如 `USB MIDI...01`），避免长硬件名撑爆顶栏；
    - 窄屏下将次要状态徽标切换为紧凑形式（如 `输入中 · 2` → `输入·2`，`预备拍 2/4` → `拍 2/4`），保证全按钮可点击、零重叠、零右缘裁切。

### 5. `J6-5`：协同条徽章与右侧 Toast 导出胶囊独立宽度/省略策略

- **独立宽度预算函数（`views/layout/toast.rs` & `views/layout/chrome.rs`）**：
  - 新增纯几何计算结构与函数：
    - `CollabToastLayoutBudget { collab_max_px: f32, toast_max_px: f32, compact_collab_badges: bool, toast_max_chars: usize }`
    - `compute_collab_and_toast_budgets(viewport_width: f32, has_toast: bool, has_diff_overlay: bool, has_automix_badge: bool) -> CollabToastLayoutBudget`
  - **解耦约束**：
    - 当 `has_toast == true` 时，协同条容器设置显式最大宽度预算 `collab_max_px`（在 `1280px` 下不超过 `58%` 视口宽，在 `< 1100px` 窄屏下启用 `compact_collab_badges = true` 且上限收紧至 `52%`），保证右侧 Toast 导出胶囊始终保有独立保底宽度（`toast_max_px >= 260.0`，窄屏 `>= 220.0`）；
    - 协同条在 `compact_collab_badges == true` 时自动启用紧凑中文徽标（如 `协同 · 2 待审`、`差异 · 候选 B`、`混音 · 待对比`），杜绝协同条无限向右膨胀；
    - Toast 导出胶囊在独立宽度 `toast_max_px` 内先为右侧响度详情徽章预留固定空间，再对左侧消息正文执行 `elide_middle_preserving_extension`（保留 `.wav` / `.udaw` 扩展名），彻底消除长文件名与协同徽章互相挤压。

### 6. `J6-8`：权威 `ExportAcousticSummary` 单一真源与导出胶囊统一单位展示

- **Wave 0 冻结共享契约（`crates/unbound-daw-core/src/acoustic.rs`）**：
  - 在 `crates/unbound-daw-core/src/acoustic.rs` 新增 `ExportAcousticSummary` 结构体与构造方法（供 `bridge/export.rs`、声学门禁报告与 `views/layout/toast.rs` 共享同一真源）：

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportAcousticSummary {
    pub file_name: String,
    pub bytes: u64,
    pub sample_rate_hz: u32,
    pub frame_count: usize,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub peak_dbfs: f64,
    pub clip_sample_count: u64,
    pub nan_inf_count: u64,
}

impl ExportAcousticSummary {
    pub fn from_detailed_report(
        file_name: impl Into<String>,
        bytes: u64,
        report: &DetailedAcousticReport,
    ) -> Self {
        Self {
            file_name: file_name.into(),
            bytes,
            sample_rate_hz: report.sample_rate_hz,
            frame_count: report.core.frame_count,
            integrated_lufs: report.integrated_lufs,
            true_peak_dbtp: report.true_peak_dbtp,
            peak_dbfs: report.core.peak_dbfs,
            clip_sample_count: report.core.clip_sample_count,
            nan_inf_count: report.core.nan_inf_count,
        }
    }
}
```

- **Wave 1C 统一格式化口径（`views/layout/toast.rs`）**：
  - 新增纯函数 `format_export_acoustic_badge(summary: &ExportAcousticSummary) -> String` 与 `build_export_toast_notice(summary: &ExportAcousticSummary) -> ToastNotice`；
  - 统一展示格式：`"{kb} KB · {lufs:.1} LUFS · {tp:.1} dBTP"`（其中 `kb = summary.bytes / 1024`，`lufs = summary.integrated_lufs`，`tp = summary.true_peak_dbtp`；若存在非零削波或异常采样，追加「存在削波」自然中文告警）；
  - 统一规范：小数精度固定 1 位小数（四舍五入口径直接源于权威 `DetailedAcousticReport::integrated_lufs` 与 `true_peak_dbtp`，杜绝与 `approx_lufs` 或 `peak_dbfs` 混用），单位固定为标准 `LUFS` 与 `dBTP`（不再出现模糊的 `dB`）。
- **Wave 2 数据源接线（`bridge/export.rs`）**：
  - `bridge/export.rs` 导出完成后构造 `ExportAcousticSummary::from_detailed_report(&sanitized_name, bytes, &detailed)`，同时写入 `acoustic-report.json`（保留既有字段向后兼容）并传递给 UI Toast，确保 Toast 展示值与 `acoustic-report.json` 门禁数值来自完全相同的 ITU-R BS.1770 权威结果。

### 7. 文件体量控制与 `[ui_copy]` 零内部术语红线

- `crates/unbound-daw/src/**` 全部 `.rs` 文件严格维持 **`< 550` LOC**；
- 全部新增用户态文案严格遵守 `.pengj-templates/gate.toml [ui_copy]`，仅使用自然中文（如「打开工程」「保存工程」「音频待录」「输入设备」「未保存」「丢帧」「已接入 MIDI 设备」「已断开」「缺失音频素材」「LUFS」「dBTP」），严禁泄露 `ExportAcousticSummary`、`ShortcutContext`、`TextInputFocusTracker`、`ProjectBundleManifest`、`cpal`、`midir`、`rfd`、`ADR`、`Issue`、`PR`、`MCP`、`FFI` 等内部工程术语；
- 全部 `.rs` 文件严格保持零解释性注释、0 `unsafe`、0 `extern`。

## Considered Options

- **仅在 `app/shortcuts.rs` 中通过临时布尔开关判断输入框聚焦，不在 `views/shortcuts.rs` 建模 `TextInputFocusTracker`**：会导致焦点状态散落在事件循环回调中，Wave 1C 无法在独占围栏内编写完整的焦点切换单测，且难以防止同控件失焦竞态。将焦点状态机收敛至 `views/shortcuts.rs` 的 `TextInputFocusTracker` 并由 Wave 2 同步事件，职责最清晰且可 100% 无头验证。
- **在 `bridge/export.rs` 中仅修改字符串后缀把 `dB` 改为 `dBTP` 而仍读取 `peak_dbfs`**：会造成真峰值与采样峰值的声学口径造假，依然与 ITU-R BS.1770 门禁报告存在偏差。冻结 `ExportAcousticSummary` 并统一消费 `integrated_lufs` + `true_peak_dbtp` 是唯一正确的单一真源方案。
- **在 `< 1080px` 窄屏下隐藏顶栏 MIDI 分组按钮**：会导致小屏或 150% HiDPI 笔记本制作人无法使用录谱与端口切换功能。采用独立分组 + 紧凑间距 + 设备名受控省略，可在不阉割功能的前提下彻底消除挤压与溢出。

## Consequences

- `.udaw` 工程打开/保存、真实输入框焦点保护、音频录音臂与 MIDI 热插拔状态反馈形成完整桌面体验闭环；
- 顶部走带栏、协同条与导出完成胶囊在标准屏（`1280×800`）与窄屏（`1024×720` / `<= 1080px`）下均具备确定性的宽度配额与省略规则；
- 导出完成胶囊与声学门禁报告共享 `ExportAcousticSummary` 单一真源，彻底消除响度与真峰值口径及单位漂移；
- Wave 0 / Wave 1C / Wave 2 文件围栏严格互斥，零合并冲突。
