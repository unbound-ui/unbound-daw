# 0041：桌面原生焦点回调追踪、速度轨曲线与多拍号编辑视图、次级导出状态栏紧凑响度复用与 UI Bridge 拆分蓝图

**Status**: accepted

我们决定在 Epoch 7 Track C（Milestone `#21`：`E7-desktop-focus-tempo-ui-gates`，关联 Spec `#148`，规划基线 `#1#issuecomment-8128931867`，对齐 Track A 规格书 `#146`）冻结桌面交互焦点闭环、速度轨/多拍号桌面视图、导出状态栏响度口径统一及 UI 桥接高水位拆分的架构契约：
1. **`A7-2` 原生焦点回调直连（Wave 1C 状态适配 + Wave 2 事件总装）**：在 `crates/unbound-daw/src/views/shortcuts.rs` 扩展 `TextInputFocusTracker` 的原生 focus/blur/commit/cancel 归约接口与控件类别解析器，覆盖轨名重命名（`TrackRename`）、工程标题（`ProjectTitle`）与参数直输（`ParamNumericInput`）三类文本输入场景；Wave 2 在 `app/events.rs` 与 `app/shortcuts.rs` 直连 `unbound-ui` / `unbound-app` 原生焦点回调，确保聚焦文本输入时全局走带快捷键可靠让位、失焦或提交/取消后即时恢复。
2. **`A7-3` UI 桌面速度轨曲线绘制与多拍号编辑视图（Wave 1C 独占视图 + Wave 2 桥接总装）**：新增 `crates/unbound-daw/src/views/tempo_track.rs`（严格 `< 550` LOC），实现 `TempoCurve::Step` 阶跃折线与 `TempoCurve::Linear` 斜坡曲线绘制、节点命中测试与增删改拖拽、BPM 数值直输（`20.0..=300.0`）、多拍号小节边界标记编辑面板，以及音频片段伸缩模式选择器（映射 `AudioStretchMode::{Off, Wsola, TransientPhaseVocoder}`）；全部文案严格遵守 `[ui_copy]` 零内部工程术语红线。
3. **`J7-1` 次级导出状态栏紧凑响度复用（Wave 1C `views/meters.rs` + Wave 2 桥接透传）**：扩展 `crates/unbound-daw/src/views/meters.rs` 的底部状态栏渲染入口，在导出完成且存在 `ExportAcousticSummary` 时直接调用单一真源 `ExportAcousticSummary::format_compact_loudness()`，无摘要时优雅回退文件大小提示，彻底消除主导出 Toast 胶囊与次级底部状态栏的响度展示割裂。
4. **`A7-1` UI `bridge/mod.rs` 高水位拆分蓝图（Wave 2 总装专属）**：将当前 `541` LOC（逼近 UI `550` LOC 硬红线）的 `crates/unbound-daw/src/bridge/mod.rs` 按职责拆分为 `bridge/mod.rs`、`bridge/dispatch_transport.rs`、`bridge/dispatch_tracks.rs`、`bridge/dispatch_tempo.rs`，确保 `bridge/` 下所有文件严格 `< 450` LOC 且 100% 保持既有公开 API 与重导出向后兼容。

全链路严守纯 Rust + 原生 `unbound-ui`（Vulkan 1.3）、零 WebView / 零 C++ FFI、全仓 `0 unsafe` / `0 extern` / `0` 解释性注释（严禁 `//`、`///`、`//!`、`/* */`）、`crates/unbound-daw/src/**` 单文件严格 `< 550` LOC、`[ui_copy]` 零内部工程术语，并永久保留 `.with_desktop_startup_warmup(false)` 与非只读 `app.daw.*` 控制指令后显式 `runtime.invalidate()`。

## Context

截至 Epoch 6 合龙基线（`main` @ `16a52ba91aea19db2551137639524f91d5ebcaa2`），桌面端在焦点事件源、变速多拍号交互、次级状态栏响度口径与桥接文件水位四方面存在明确工程缺口：

1. **焦点追踪器尚未直连原生 UI 焦点回调（`A7-2`）**：Epoch 6（`ADR-0035`）已在 `crates/unbound-daw/src/views/shortcuts.rs` 建立了 `TextInputFocusTracker` 与 `build_shortcut_context`，并在 `crates/unbound-daw/src/app/shortcuts.rs` 移除了 `text_input_focused: false` 硬编码；但 `crates/unbound-daw/src/app/events.rs` 目前仅处理 `Click`、`Tick`、`Theme`、`Key` 四类事件，尚未消费 `unbound-ui` / `unbound-app` 原生文本控件的 focus/blur/commit/cancel 回调，导致轨名重命名、工程标题与参数直输仍依赖手工同步动作，缺少确定性的原生焦点归约状态机。
2. **变速轨与多拍号缺少桌面可视化曲线编辑器（`A7-3` UI）**：`crates/unbound-daw-core/src/tempo_map.rs` 已具备 `TempoMap`、`TempoPoint`（`TempoCurve::{Step, Linear}`）、`TimeSignaturePoint` 与 `AudioStretchMode`，但桌面端仍仅支持顶栏全局单一 BPM `-5`/`+5` 按钮，无法在时间轴上方可视化编辑变速节点曲线、切换阶跃/斜坡过渡、在小节边界增删多拍号标记，也无法为音频片段选择 Epoch 7 新增的瞬态保护相位声码器模式（`AudioStretchMode::TransientPhaseVocoder`）。
3. **次级导出状态栏未复用权威紧凑响度格式（`J7-1`）**：`crates/unbound-daw/src/views/layout/toast.rs` 已通过 `ExportAcousticSummary::format_compact_loudness()` 统一输出 `LUFS` / `dBTP`，但 `crates/unbound-daw/src/views/meters.rs` 中的 `build_status_bar_with_telemetry` 仍仅依据 `ExportState::Completed { path, bytes }` 拼接 `已导出 {file_name}（{kb} KB）`，未展示权威响度与真峰值摘要，导致用户关闭 Toast 后无法在状态栏复核导出响度。
4. **`crates/unbound-daw/src/bridge/mod.rs` 触及 `541` LOC 临界水位（`A7-1` UI）**：`bridge/mod.rs` 当前包含 `ShellEngineBridge` 结构体、初始化逻辑以及 `impl UiEngineBridge for ShellEngineBridge` 全部 40+ 个委托方法，行数为 `541` LOC，距离 UI 单文件 `550` LOC 红线仅剩 `9` 行余量；Epoch 7 新增速度轨/多拍号/伸缩模式与导出摘要桥接方法后必然超线，必须在 Wave 2 总装阶段先拆分再接线。

## Decision

### 1. Wave 0 共享契约冻结（串行合入 `main`，Wave 1A/1B/1C 只读消费）

为确保 Track A（Core/DSP）、Track B（MCP）与 Track C（UI）在 Wave 1 并行零冲突，Wave 0 必须先冻结并合入以下共享契约：

#### A. Core 变速/多拍号与伸缩模式契约（`crates/unbound-daw-core/src/tempo_map.rs`）
- 扩展 `AudioStretchMode` 枚举，新增确定性瞬态保护相位声码器变体：
  - `AudioStretchMode::TransientPhaseVocoder`（`#[serde(rename_all = "snake_case")]` → `"transient_phase_vocoder"`）。
- 冻结速度轨与多拍号事务写操作契约类型（供 `tempo_ops.rs`、MCP 与 UI 共同消费）：
  - `TempoWriteOp`：覆盖节点新增/更新（`tick`、`bpm_milli`、`curve: TempoCurve`）、按 `tick` 删除非零节点、以及区间曲线模式更新；严格强制 `tick == 0` 初始速度点不可删除且 BPM 落在 `20.0..=300.0` 合法区间。
  - `TimeSignatureWriteOp`：覆盖小节边界对齐拍号标记的新增/更新（`tick`、`time_signature: TimeSignature`）与非零标记删除；非小节边界对齐或重复冲突由 Core 返回确定性 `TempoMapError`。

#### B. `UiEngineBridge` 新增 trait 签名（实际定义文件：`crates/unbound-daw/src/bridge/port.rs`，由 `bridge/types.rs` 与 `bridge/mod.rs` 重导出）
- 注：Spec `#148` 提及的 `bridge/traits.rs` 对应仓库现行接口文件 `crates/unbound-daw/src/bridge/port.rs`。Wave 0 统一在 `port.rs` 为 `UiEngineBridge` 新增以下带安全默认实现的方法（保持全部既有无头测试桩 100% 向后兼容，Wave 2 在 `ShellEngineBridge` 中提供真实实现）：

```rust
fn apply_tempo_write_op(
    &mut self,
    _op: TempoWriteOp,
    _actor: Actor,
) -> Result<EngineSnapshot, BridgeError> {
    Err(BridgeError::InvalidParam(
        "当前桥接未启用速度轨编辑".to_string(),
    ))
}

fn apply_time_signature_write_op(
    &mut self,
    _op: TimeSignatureWriteOp,
    _actor: Actor,
) -> Result<EngineSnapshot, BridgeError> {
    Err(BridgeError::InvalidParam(
        "当前桥接未启用多拍号编辑".to_string(),
    ))
}

fn set_audio_clip_stretch_mode(
    &mut self,
    _track_id: TrackId,
    _clip_id: ClipId,
    _mode: AudioStretchMode,
    _ratio_milli: Option<StretchRatioMilli>,
    _actor: Actor,
) -> Result<EngineSnapshot, BridgeError> {
    Err(BridgeError::InvalidParam(
        "当前桥接未启用片段时域伸缩模式切换".to_string(),
    ))
}

fn last_export_summary(&self) -> Option<ExportAcousticSummary> {
    None
}
```

### 2. `A7-2`：`TextInputFocusTracker` 原生 focus/blur 事件归约契约

#### A. Wave 1C 纯逻辑适配层（独占 `crates/unbound-daw/src/views/shortcuts.rs` & `views/mod.rs`）
- 在 `views/mod.rs` 冻结三类核心文本输入控件的稳定常量 Key 与动态轨名 Key 构造器：
  - `KEY_PROJECT_TITLE_INPUT: u64` → `TextInputFieldKind::ProjectTitle`
  - `KEY_PARAM_NUMERIC_INPUT: u64` 与 `KEY_TEMPO_BPM_INPUT: u64` → `TextInputFieldKind::ParamNumericInput`
  - `track_rename_input_key(track_id: u64) -> u64` 及对应反解判断 `is_track_rename_input_key(widget_key: u64) -> bool` → `TextInputFieldKind::TrackRename`
- 在 `views/shortcuts.rs` 扩展原生焦点事件枚举与归约结果：
  - `NativeFocusEvent`：
    - `Focus { widget_key: u64 }`
    - `Blur { widget_key: u64 }`
    - `Commit { widget_key: u64 }`
    - `Cancel { widget_key: u64 }`
    - `PointerDownOutside`
  - `FocusTransitionOutcome`：
    - `changed: bool`（是否需要触发 `DirtyFlags::PAINT`）
    - `text_input_focused: bool`（归约后当前是否处于文本输入态）
    - `active_field_kind: Option<TextInputFieldKind>`
    - `should_restore_global_shortcuts: bool`（由聚焦态退出至非聚焦态时为 `true`）
  - `TextInputFocusTracker::reduce_native_focus_event<F>(&mut self, event: NativeFocusEvent, resolve_kind: F) -> FocusTransitionOutcome`：
    1. `Focus { widget_key }`：仅当 `resolve_kind(widget_key)` 返回 `Some(kind)` 时进入或切换聚焦态；若从输入框 A 直接切换到输入框 B，焦点无缝转移且 `text_input_focused` 全程保持 `true` 不闪断；若点击非文本控件（`resolve_kind` 返回 `None`），则清空既有文本焦点并即时恢复全局快捷键。
    2. `Blur { widget_key }` / `Commit { widget_key }` / `Cancel { widget_key }`：仅当 `self.active_input_key == Some(widget_key)` 时释放焦点；对非当前活动控件发来的过期 `Blur`（跨控件切换时的乱序回调）或重复 `Blur` 严格幂等忽略，防止误清新建焦点。
    3. `PointerDownOutside`：清除当前文本输入焦点并恢复全局快捷键。
- 快捷键保护红线保持不变：`text_input_focused == true` 时屏蔽全部无修饰单键（`Space`、`R`、`L`、`A`、`S`、`1..4`、`Delete`、`Backspace`），仅放行 `Escape`（即时清空焦点）与 `Primary` 修饰组合键（`Ctrl/Cmd+S/O/Z/Y/E`）。

#### B. Wave 2 真机原生事件总装（独占 `app/events.rs`、`app/shortcuts.rs`、`control/**`）
- 在 `app/events.rs` 中将 `unbound-ui` / `unbound-app` 文本输入控件发出的原生 focus/blur/commit/cancel 事件直接路由至 `self.workspace.text_input_focus.reduce_native_focus_event(...)`，并在 `outcome.changed == true` 时返回 `DirtyFlags::PAINT`。
- 同步在 `control/**` 扩展控制面聚焦/失焦验证指令（供自动化集成与视觉实拍驱动触发三类文本输入焦点切换），非只读 `app.daw.*` 控制指令执行后必须显式调用 `runtime.invalidate()`。

### 3. `A7-3` UI：桌面速度轨曲线绘制与多拍号编辑视图（`views/tempo_track.rs`）

#### A. Wave 1C 独占模块设计（`crates/unbound-daw/src/views/tempo_track.rs` + `views/mod.rs`）
- 严格控制 `views/tempo_track.rs` 单文件 `< 550` LOC（目标 `< 450` LOC），采用纯状态 + 纯几何 + `Draw2dCommand` 渲染架构，不直接持有音频或桥接句柄：
  - **视图状态 `TempoTrackViewState`**（挂载于 `WorkspaceViewState`）：
    - `expanded: bool`（默认折叠或紧凑展开，支持一键显隐速度轨泳道）
    - `lane_height_px: f32`（默认 `88.0`，窄屏自适应收敛至 `68.0`）
    - `selected_tempo_tick: Option<u64>`
    - `hovered_tempo_tick: Option<u64>`
    - `selected_time_signature_tick: Option<u64>`
    - `drag_preview: Option<TempoPointDragPreview>`（预览拖拽中的 `tick`、`bpm_milli`、`curve`）
    - `bpm_input_text: String`（参数直输缓冲，关联 `KEY_TEMPO_BPM_INPUT`）
    - `pending_curve: TempoCurve`（新建/编辑节点的默认曲线类型：`Step` 或 `Linear`）
    - `selected_stretch_mode: AudioStretchMode`（当前选中音频片段的伸缩模式投影）
  - **曲线坐标映射与 `Draw2dCommand` 渲染**：
    - Y 轴将合法 BPM 区间 `[20.0, 300.0]` 线性映射至画布内边距 `[top_pad, height - bottom_pad]`，并绘制 `60 / 120 / 180 / 240` 水平参考栅格线；
    - `TempoCurve::Step` 绘制水平保持段 + 节点处垂直跳变段；`TempoCurve::Linear` 绘制当前节点至下一节点的斜坡连线；末节点向右延伸至可见视口右缘；
    - 节点绘制高对比实心圆/菱形锚点（`Step` 用方形/圆点、`Linear` 用斜坡菱形，选中态与拖拽态使用 `Token::ACCENT` 高亮），支持 Dark/Light 双主题对比度 `>= 4.5:1`；
    - 顶部拍号标尺带绘制所有 `TimeSignaturePoint` 标记胶囊（如 `4/4`、`3/4`、`6/8`、`7/8`），严格对齐小节边界刻度。
  - **命中测试与交互规约**：
    - 提供纯函数 `hit_test_tempo_point`、`hit_test_time_signature_marker`、`bpm_to_y` / `y_to_bpm_milli`（自动夹紧 `[20_000, 300_000]`）与 `build_tempo_upsert_op` / `build_tempo_remove_op` / `build_time_signature_upsert_op`，将 UI 手势确定性翻译为 Wave 0 冻结的 `TempoWriteOp` / `TimeSignatureWriteOp`；
    - 提供音频片段伸缩模式自然中文标签映射（零内部工程术语）：
      - `AudioStretchMode::Off` → `关闭伸缩`
      - `AudioStretchMode::Wsola` → `时域平滑`
      - `AudioStretchMode::TransientPhaseVocoder` → `瞬态保护`
- **全部 UI 文案遵守 `[ui_copy]` 红线**：仅使用「速度轨」「阶跃」「斜坡」「新增节点」「删除节点」「拍号标记」「节拍」「关闭伸缩」「时域平滑」「瞬态保护」等自然中文 DAW 术语，严禁出现 `TempoMap`、`TempoCurve`、`Wsola`、`PhaseVocoder`、`BpmMilli`、`PPQ`、`Tick`、`FFI` 等内部标识符。

#### B. Wave 2 总装接线
- Wave 2 在 `app/**` 将 `views/tempo_track.rs` 派发的速度/拍号/伸缩模式操作路由至 `UiEngineBridge::apply_tempo_write_op`、`apply_time_signature_write_op` 与 `set_audio_clip_stretch_mode`，确保全部编辑进入统一事务撤销/重做栈并触发音频引擎快照同步与 `runtime.invalidate()`。

### 4. `J7-1`：次级导出状态栏复用 `ExportAcousticSummary::format_compact_loudness()`

- **Wave 1C 独占改造（`crates/unbound-daw/src/views/meters.rs` & `views/mod.rs`）**：
  - 在 `WorkspaceViewState` 新增只读字段 `pub last_export_summary: Option<ExportAcousticSummary>`；
  - 在 `views/meters.rs` 新增纯格式化函数 `format_status_bar_export_notice(export_state: &ExportState, export_summary: Option<&ExportAcousticSummary>) -> String` 与视图入口 `build_status_bar_with_export_summary(state, telemetry, export_summary, view)`（既有 `build_status_bar` 与 `build_status_bar_with_telemetry` 保持签名不变，委托 `export_summary = None` 确保零破坏性）：
    - 当 `ExportState::Completed { path, bytes }` 且 `export_summary == Some(summary)` 时：
      - 直接复用 `summary.format_compact_loudness()` 生成统一紧凑响度字符串；
      - 输出：`已导出 {file_name}（{kb} KB · {loudness}）`（若存在削波或异常采样，追加 ` · 存在削波` 告警）；
    - 当 `ExportState::Completed { path, bytes }` 且 `export_summary == None` 时：
      - 优雅回退为 `已导出 {file_name}（{kb} KB）`；
  - `views/mod.rs` 的 `build_workspace_shell` 改为调用 `meters::build_status_bar_with_export_summary(ctx.app_state, Some(&ctx.workspace.telemetry), ctx.workspace.last_export_summary.as_ref(), root)`。
- **Wave 2 桥接透传**：`ShellEngineBridge::last_export_summary()` 从 `self.last_detailed_export_report` 经 `ExportAcousticSummary::from_detailed_report_with_policy(&detailed, &AcousticGatePolicy::clean_mix())` 生成单一真源摘要，并在 `DawApp::sync_workspace_from_bridge()` 同步写入 `self.workspace.last_export_summary`。

### 5. `A7-1` UI：`crates/unbound-daw/src/bridge/mod.rs`（541 LOC）Wave 2 拆分蓝图

Wave 1C **严禁触碰** `bridge/**`；Wave 2 总装启动时首先执行以下确定性拆分，将 `bridge/` 下所有文件压降至 `< 450` LOC（远低于 UI `550` LOC 硬红线）：

| 目标模块路径 | 职责边界 | 目标行数预算 |
| :--- | :--- | :---: |
| `crates/unbound-daw/src/bridge/mod.rs` | 模块声明、公开 `pub use` 重导出、`ShellEngineBridge` 结构体定义、`new`/`new_cpal`/`build_with_backend` 构造与只读访问器 | `< 220` LOC |
| `crates/unbound-daw/src/bridge/dispatch_transport.rs` | `UiEngineBridge` 核心走带、快照、事务派发、协同预览/回滚、导出报告与音轨节点描述委托实现 | `< 240` LOC |
| `crates/unbound-daw/src/bridge/dispatch_tracks.rs` | SMF 导入导出、自动保存与恢复、参考音频与音色匹配、音频片段与波形、MIDI/音频录制与热插拔、自动混音与 `.udaw` 工程包委托实现 | `< 250` LOC |
| `crates/unbound-daw/src/bridge/dispatch_tempo.rs` | Epoch 7 新增 `apply_tempo_write_op`、`apply_time_signature_write_op`、`set_audio_clip_stretch_mode` 与 `last_export_summary` 真实桥接实现 | `< 200` LOC |

拆分遵循“零行为漂移、零 API 破坏”原则：`bridge/mod.rs` 保留全部既有 `pub use` 导出，各子模块通过 `impl ShellEngineBridge` 内部委托方法或集中委托块保持编译期零开销。

### 6. 严格 Wave 边界与文件围栏

- **Wave 1C 独占允许修改/新增**：
  - `crates/unbound-daw/src/views/meters.rs`
  - `crates/unbound-daw/src/views/shortcuts.rs`
  - `crates/unbound-daw/src/views/tempo_track.rs`
  - `crates/unbound-daw/src/views/mod.rs`
  - `crates/unbound-daw/tests/integration/**`
  - `docs/adr/0041-*.md`、`docs/adr/0042-*.md`
- **Wave 2 总装专属（Wave 1C 严禁触碰）**：
  - `crates/unbound-daw/src/bridge/**`
  - `crates/unbound-daw/src/app/**`、`crates/unbound-daw/src/control/**`、`crates/unbound-daw/src/main.rs`
  - `.github/visual-scenarios/**`、`.github/visual-manifest.toml`、`.github/workflows/gate.yml`
- **Wave 1C 严禁触碰**：`crates/unbound-daw-core/**`、`crates/unbound-daw-dsp/**`、`crates/unbound-daw-audio/**`、`crates/unbound-daw-mcp/**`。

## Considered Options

- **将 `ExportAcousticSummary` 直接嵌入 `ExportState::Completed` 枚举变体**：会破坏全仓所有对 `ExportState::Completed { path, bytes }` 的模式匹配与序列化兼容，导致 Wave 1C 与 Wave 2 产生跨文件耦合。通过在 `UiEngineBridge` 新增默认方法 `last_export_summary()` 并投影到 `WorkspaceViewState`，实现零破坏兼容与严格 Wave 围栏隔离。
- **在 `app/events.rs` 中直接以裸 `u64` 集合手写焦点判断而不通过 `TextInputFocusTracker::reduce_native_focus_event`**：难以处理跨输入框切换时的乱序 blur 竞态，也无法在 Wave 1C 围栏内完成 100% 无头单元测试。将焦点归约收敛在 `views/shortcuts.rs` 可保证状态迁移确定且可验证。
- **把速度轨绘制逻辑直接塞进 `views/timeline/` 现有画布文件**：会导致时间轴文件逼近 `550` LOC 红线并增加与现有波形/自动化视图的合并冲突。独立新建 `views/tempo_track.rs` 可确保模块职责单一、行数健康且 Wave 1C 围栏纯净。

## Consequences

- `A7-2` 原生焦点回调归约、`A7-3` 桌面速度轨与多拍号视图、`J7-1` 次级导出状态栏紧凑响度复用与 `A7-1` UI Bridge 拆分形成清晰的三波次（Wave 0 → Wave 1C → Wave 2）执行蓝图；
- Wave 0 冻结的 `UiEngineBridge` 新增签名全部提供安全默认实现，不破坏既有测试桩，使三路 Wave 1 并行零冲突；
- Wave 2 拆分 `bridge/mod.rs` 后，全 UI 源码目录保持远低于 `550` LOC 红线的健康水位，为后续桌面功能扩展留足演进空间。
