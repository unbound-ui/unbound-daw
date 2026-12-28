# 0047：桌面端轨道冻结/原地并轨交互、分轨遥测徽章与 Bridge/App/ViewModel 高水位拆解

**Status**: accepted

我们决定在 Epoch 8 Track C（Milestone `#24`：`E8-track-c-desktop-freeze-bridge-visual`，关联 Spec `#160`，基线 `main` @ `d57fdd8c06eb64400a5ae4fe97dfb62a04d107a0`）冻结桌面端原生轨道冻结/解冻、原地并轨弹窗、分轨遥测徽章交互契约，向 Wave 0 提交精确的 Bridge DTO/Port 签名清单，并给出 Epoch 7 遗留 Advisories #1 与 #2 的目录化拆解方案：
1. **桌面端轨道冻结/解冻与写保护交互闭环**：在轨道头（Track Header）与混音台通道条呈现“冻结 / 解冻”状态切换按钮、冻结锁定徽章与分轨负载提示；冻结态轨道在时间轴上渲染冻结波形锁态叠加层（`views/freeze_panel/`），当用户尝试编辑冻结轨道上的音符、片段、自动化曲线或效果器参数时，前端清晰拦截并弹出中文写保护引导（附一键解冻入口），严禁静默失败。
2. **原生原地并轨（Bounce-in-Place）弹窗与分轨遥测徽章**：提供纯 Rust + `unbound-ui` 原生原地并轨弹窗（支持“原地替换片段”与“新建音频轨并静音源轨”两种模式、尾音秒数配置、作用区间选择及确定性进度反馈）与分轨遥测徽章（展示积分响度、真峰值与活跃效果节点数）；所有面向用户的中文文案严格遵守 `.pengj-templates/gate.toml` 的 `[ui_copy]` 零内部术语红线。
3. **Wave 0 共享 Bridge DTO 与 `UiEngineBridge` 端口签名冻结**：在 `crates/unbound-daw/src/bridge/types.rs` 冻结 `FreezeTrackUiSnapshot`、`BounceInPlaceUiRequest`、`StemTelemetryUiSummary`，在 `crates/unbound-daw/src/bridge/port.rs` 为 `UiEngineBridge` 新增带安全默认实现的 `freeze_track`、`unfreeze_track`、`bounce_track_in_place` 与 `analyze_track_stems` 四个端口方法，保持全部无头测试桩 100% 向后兼容。
4. **Advisories #1/#2 精确目录拆解**：将 `bridge/audio_capture.rs`（508 LOC）与 `bridge/audio_backend.rs`（468 LOC）拆解为同名目录子模块（单文件严格 `< 450` LOC），将 `app/actions.rs`（527 LOC）与 `views/viewmodel/mod.rs`（526 LOC）拆解为同名目录子模块（单文件严格 `< 480` LOC），全链路零 API 破坏。

全链路严守纯 Rust + 原生 `unbound-ui`（Vulkan 1.3）、零 WebView/Electron/Tauri、全仓 `0 unsafe` / `0 extern` / `0` 解释性注释、`crates/unbound-daw/src/**` 单文件严格 `< 550` LOC，并永久保留 `crates/unbound-daw/src/main.rs` 中的 `.with_desktop_startup_warmup(false)` 与所有非只读命令执行后的显式 `runtime.invalidate()`。

## Context

截至 Epoch 7 合龙基线（`main` @ `d57fdd8c06eb64400a5ae4fe97dfb62a04d107a0`），桌面端在轨道算力管理、并轨工作流与模块代码水位三方面存在明确短板：

1. **缺少原生轨道冻结与原地并轨桌面交互**：随着合成器与效果链规模增长，用户尚无法在轨道头或混音台直接冻结重负载音轨以释放实时算力，也缺乏将 MIDI/效果链确定性固化为音频片段的原地并轨弹窗与分轨响度/峰值遥测视图；若底层引入冻结只读态而前端缺少锁态视觉叠加层与中文写保护提示，用户在时间轴或钢琴卷帘直接拖拽编辑时会遭遇困惑或静默丢弃。
2. **Epoch 7 遗留 Advisory #1（Bridge 历史超 450 LOC 文件）**：
   - `crates/unbound-daw/src/bridge/audio_capture.rs` 当前 `508` LOC，混杂了 `AudioCaptureBridgeState` 状态机维护、音频录制设备枚举/启停/提交事务构筑以及 MIDI 热插拔事件轮询与仿真；
   - `crates/unbound-daw/src/bridge/audio_backend.rs` 当前 `468` LOC，混杂了 `ActiveAudioBackend` 后端生命周期与手动步进、遥测/快照组装以及编译渲染计划同步与合成器参数路由。
3. **Epoch 7 遗留 Advisory #2（Desktop UI 高水位 LOC 治理）**：
   - `crates/unbound-daw/src/app/actions.rs` 当前 `527` LOC，逼近 `550` LOC 硬红线，同时承载了顶层 `apply_action`、工作区 `apply_workspace_action` 以及音色匹配与自动保存恢复处理器，已无空间容纳 Epoch 8 冻结与并轨动作；
   - `crates/unbound-daw/src/views/viewmodel/mod.rs` 当前 `526` LOC，混合了轨色常量与调色板映射、`QuantizeGrid`、`ViewModelError`、`FrameInvalidationTracker` 以及庞大的 `WorkspaceAction` 枚举，新增冻结/并轨动作后必然突破红线。

## Decision

### 1. Wave 0 共享契约冻结（`crates/unbound-daw/src/bridge/{types,port}.rs`）

为保证 Track A（内核与 `.udaw` 冻结/并轨实现）、Track B（MCP 与门禁）与 Track C（桌面 UI 与视觉矩阵）在 Wave 1 严格零冲突并行，Wave 0 必须先行在以下文件冻结共享类型与端口签名（并在 `bridge/mod.rs` 重导出新增 DTO）：

#### A. Bridge UI DTO（`crates/unbound-daw/src/bridge/types.rs`）

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FreezeTrackUiSnapshot {
    pub track_id: TrackId,
    pub is_frozen: bool,
    pub frozen_duration_secs: Option<f32>,
    pub estimated_cpu_saving_pct: u8,
    pub freeze_recommended: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BounceInPlaceUiRequest {
    pub track_id: TrackId,
    pub replace_in_place: bool,
    pub tail_seconds: f32,
    pub range_ticks: Option<(u64, u64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StemTelemetryUiSummary {
    pub track_id: TrackId,
    pub lufs_integrated: f32,
    pub true_peak_dbtp: f32,
    pub active_dsp_nodes: u32,
}
```

字段约束说明：
- `FreezeTrackUiSnapshot`：
  - `estimated_cpu_saving_pct` 夹紧在 `0..=100`；
  - `frozen_duration_secs` 在 `is_frozen == true` 时返回冻结缓冲时长（秒），未冻结时为 `None`；
  - `freeze_recommended` 由引擎根据活跃效果节点数量与估算负载判定，供前端高亮“建议冻结”提示。
- `BounceInPlaceUiRequest`：
  - `replace_in_place == true` 表示原地替换源轨片段；`false` 表示新建音频轨并静音原轨道；
  - `tail_seconds` 有限非负，UI 输入层夹紧在 `0.0..=10.0`（默认 `2.0` 秒）以保留混响/延迟尾音；
  - `range_ticks` 为 `None` 时覆盖轨道完整内容区间，为 `Some((start_tick, end_tick))` 时要求 `end_tick > start_tick`。
- `StemTelemetryUiSummary`：
  - `lufs_integrated` 与 `true_peak_dbtp` 遵循与主导出一致的 ITU-R BS.1770 响度与真峰值口径；
  - `active_dsp_nodes` 统计该轨道当前未旁路的活跃效果/乐器节点总数。

#### B. Bridge Port 签名（`crates/unbound-daw/src/bridge/port.rs`）

在 `pub trait UiEngineBridge: Send` 中新增以下四个带安全默认实现的方法（错误返回类型严格统一为 `String`，确保无头测试桩零破坏）：

```rust
fn freeze_track(&mut self, _track_id: TrackId) -> Result<FreezeTrackUiSnapshot, String> {
    Err("当前桥接未启用轨道冻结".to_string())
}

fn unfreeze_track(&mut self, _track_id: TrackId) -> Result<(), String> {
    Err("当前桥接未启用轨道解冻".to_string())
}

fn bounce_track_in_place(&mut self, _req: BounceInPlaceUiRequest) -> Result<TrackId, String> {
    Err("当前桥接未启用原地并轨".to_string())
}

fn analyze_track_stems(&self) -> Vec<StemTelemetryUiSummary> {
    Vec::new()
}
```

### 2. 桌面端冻结/解冻、冻结波形锁态叠加层与中文写保护引导

新增独占视图目录 `crates/unbound-daw/src/views/freeze_panel/`（纯状态 + 纯几何 + `Draw2dCommand`，单文件严格 `< 450` LOC），并在 `views/viewmodel/freeze.rs` 维护冻结面板视图状态：

1. **轨道头与混音台冻结控件**：
   - 每条音轨的轨道头与混音台通道条均提供紧凑“冻结 / 解冻”状态切换按钮：
     - 未冻结态显示「冻结」，当 `freeze_recommended == true` 时附带温和琥珀提示点与悬浮/紧凑提示「负载较高，建议冻结」；
     - 冻结态切换为高对比「解冻」按钮，并显示冻结锁定徽章「已冻结」及预估负载释放标签（如「省 35%」与时长「4.0s」）。
2. **时间轴冻结波形锁态叠加层**：
   - 当轨道处于 `is_frozen == true` 时，时间轴该轨泳道上方绘制半透明冷青/冰蓝锁态叠加层（Dark 与 Light 双主题独立配色，文本对比度 `>= 4.5:1`），叠加只读冻结波形轮廓、细斜纹锁态边框与右上角状态胶囊「已冻结 · 只读」。
   - 原有 MIDI 片段与效果链在底层保留完整可逆快照，视觉上退居低对比底衬，确保用户一眼区分“可编辑活轨”与“只读冻结轨”。
3. **写保护拦截与中文引导（禁止静默失败）**：
   - 在 `views/viewmodel/freeze.rs` 提供纯判定函数 `is_write_blocked_on_frozen_track(action: &WorkspaceAction, frozen_tracks: &BTreeSet<TrackId>) -> Option<TrackId>`，覆盖音符增删改、片段移动/拆分/复制/重命名、自动化曲线编辑、效果节点旁路与合成器参数调整等写操作；
   - 当命中冻结轨道写操作时，阻止写入事务派发，立即在界面展示清晰中文 Toast 与横幅引导：
     - 主文案：`当前轨道已冻结，请先解冻后再编辑`
     - 副文案：`解冻后将恢复全部音符与效果器编辑能力`
     - 交互动作：提供一键「立即解冻」快捷按钮（派发 `WorkspaceAction::UnfreezeTrack { track_id }`）。

### 3. 原地并轨（Bounce-in-Place）弹窗、分轨遥测徽章与 `[ui_copy]` 零内部术语规范

1. **原地并轨配置弹窗（`views/freeze_panel/bounce_dialog.rs`）**：
   - 通过轨道头右键/工具动作或控制面指令打开原生模态卡片（严格基于 `unbound-ui` 绘制，零外部窗口/WebView），包含：
     - **并轨模式二选一**：「原地替换片段」（`replace_in_place = true`）与「新建音频轨并静音源轨」（`replace_in_place = false`）；
     - **尾音时长设置**：步进微调与直输（`0.0` ~ `10.0` 秒，步进 `0.5` 秒，默认 `2.0` 秒，接入既有 `TextInputFocusTracker` 防止快捷键泄漏）；
     - **并轨范围切换**：「整轨范围」（`range_ticks = None`）与「循环区间」（`range_ticks = Some((start, end))`）；
     - **确定性进度与完成反馈**：执行期间禁用重复提交并展示「正在并轨渲染…」状态，完成后关闭弹窗、选中结果音轨并弹出中文 Toast（如「原地并轨完成：已生成音频片段」或「原地并轨完成：已新建并轨音轨并静音源轨」）。
2. **分轨遥测徽章（`views/freeze_panel/stem_badge.rs`）**：
   - 基于 `StemTelemetryUiSummary` 在轨道头次行或混音台通道条顶部渲染紧凑徽章：
     - 展示积分响度（如 `-14.2 LUFS`）、真峰值（如 `-1.4 dBTP`）与活跃效果数（如 `3 个效果`）；
     - 当 `true_peak_dbtp > -0.1` 时使用 `Token::ERROR` 警示边框与「过载」提示；当 `active_dsp_nodes == 0` 且处于静默时显示「空闲」；
     - 窄视口（`1024×720 @ 1.5×`）下自动收敛为单行紧凑胶囊（仅保留响度与锁态图标），避免与推子或轨名挤压重叠。
3. **`[ui_copy]` 零内部术语规范**：
   - 严格遵守 `.pengj-templates/gate.toml` 中 `ui_copy.scan_paths = ["crates/unbound-daw/src"]`、`ui_copy.extra_forbidden`（禁止 `ADR`、`Issue`、`PR`、`unbound-ui`、`unbound-webview`、`Vulkan`、`FFI`、`MCP`、`Consolidator`、`PatchGraph`、`BpmMilli`、`SampleFrame`、`PPQ`、`EngineSnapshot`、`ViewBuilder`、`OffscreenTestHarness`、`Lavapipe`、`WinVDD` 等）以及 Spec `#160` 补充禁词（禁止在面向用户字符串中出现 `Revision`、`TransactionBus`、`DTO`、`SHA-256`、`DSP`、`LockFree` 等工程内部词汇）。
   - 允许的标准音乐声学缩写仅限于 `ui_copy.allow_patterns` 及通用音频单位（`BPM`、`MIDI`、`WAV`、`dB`、`Hz`、`L/R`、`LUFS`、`dBTP`），其余一律使用自然中文 DAW 术语（「冻结」「解冻」「已冻结」「只读」「原地并轨」「原地替换片段」「新建音频轨并静音源轨」「尾音时长」「响度」「真峰值」「活跃效果」「负载较高」）。

### 4. Advisories #1 与 #2 精确目录拆解方案

#### A. Advisory #1：Bridge 超 450 LOC 文件拆解（单文件目标 `< 450` LOC）

1. **`crates/unbound-daw/src/bridge/audio_capture.rs`（当前 `508` LOC）→ `crates/unbound-daw/src/bridge/audio_capture/`**

| 目标模块路径 | 职责边界 | 目标行数预算 |
| :--- | :--- | :---: |
| `crates/unbound-daw/src/bridge/audio_capture/mod.rs` | 子模块声明、`pub(crate)` 重导出、`AudioCaptureBridgeState` 结构体定义及 `new`/`refresh_devices`/`drain_and_update` | `< 140` LOC |
| `crates/unbound-daw/src/bridge/audio_capture/recording.rs` | `ShellEngineBridge` 音频输入设备枚举/切换、录音武装/开始/虚拟正弦注入/停止提交（含 WAV 编码与事务构筑）/重置 | `< 310` LOC |
| `crates/unbound-daw/src/bridge/audio_capture/midi_hotplug.rs` | `ShellEngineBridge` MIDI 热插拔事件轮询、活动端口断连保护与虚拟热插拔仿真 | `< 110` LOC |

2. **`crates/unbound-daw/src/bridge/audio_backend.rs`（当前 `468` LOC）→ `crates/unbound-daw/src/bridge/audio_backend/`**

| 目标模块路径 | 职责边界 | 目标行数预算 |
| :--- | :--- | :---: |
| `crates/unbound-daw/src/bridge/audio_backend/mod.rs` | 子模块声明与 `pub(crate)` 重导出、`MAX_MANUAL_STEPS_PER_POLL`、`ActiveAudioBackend` 枚举及 `Drop`/`init_backend`/`step_manual_blocks`/`poll_manual_blocks` | `< 130` LOC |
| `crates/unbound-daw/src/bridge/audio_backend/telemetry.rs` | `dbfs_to_linear`、`build_workspace_telemetry`、`summarize_tracks`、`ShellEngineBridge::build_snapshot` 与 `poll_audio_tick` | `< 210` LOC |
| `crates/unbound-daw/src/bridge/audio_backend/sync.rs` | `loop_end_frame`、`sync_compiled_plan`、`sync_loop_region`、`refresh_audio_snapshot`、`sync_after_mutation`、`dispatch_single_command`、`ordered_track_ids`、`track_id_at`、`resolve_synth_param_target` 与 `current_synth_params` | `< 200` LOC |

3. **新增冻结桥接分发文件**：`crates/unbound-daw/src/bridge/dispatch_freeze.rs`（目标 `< 240` LOC），实现 `ShellEngineBridge` 的冻结/解冻/原地并轨/分轨遥测内部逻辑与缓存同步，供 Wave 2 在 `bridge/dispatch.rs` 中统一接线。

#### B. Advisory #2：Desktop UI 高水位 LOC 拆解（单文件目标 `< 480` LOC）

1. **`crates/unbound-daw/src/app/actions.rs`（当前 `527` LOC）→ `crates/unbound-daw/src/app/actions/`**

| 目标模块路径 | 职责边界 | 目标行数预算 |
| :--- | :--- | :---: |
| `crates/unbound-daw/src/app/actions/mod.rs` | 子模块声明、`DawApp::apply_action` 顶层走带/主题/选轨/导出分发与统一错误 Toast 落地 | `< 140` LOC |
| `crates/unbound-daw/src/app/actions/workspace.rs` | `DawApp::apply_workspace_action` 工作区布局、编排、MIDI/自动化/协同/冻结动作路由与事务编译派发（集成冻结写保护前置拦截） | `< 280` LOC |
| `crates/unbound-daw/src/app/actions/sound_match.rs` | 音色匹配（`handle_import_reference_audio`..`handle_rollback_audio_to_patch`）与自动保存恢复（`handle_recovery_action`） | `< 180` LOC |
| `crates/unbound-daw/src/app/actions/freeze_actions.rs` | 新增冻结/解冻、原地并轨弹窗开关与提交、写保护中文引导及分轨遥测刷新动作处理器 | `< 220` LOC |

注：通过将 `app/actions.rs` 原地目录化为 `app/actions/mod.rs`（含 `freeze_actions.rs`），`crates/unbound-daw/src/app/mod.rs` 既有的 `mod actions;` 声明无需任何修改，确保 Wave 1C 严守不触碰 `app/mod.rs` 的围栏要求。

2. **`crates/unbound-daw/src/views/viewmodel/mod.rs`（当前 `526` LOC）→ `crates/unbound-daw/src/views/viewmodel/`**

| 目标模块路径 | 职责边界 | 目标行数预算 |
| :--- | :--- | :---: |
| `crates/unbound-daw/src/views/viewmodel/mod.rs` | 子模块声明与统一 `pub use` 重导出、`QuantizeGrid`、`ViewModelError`、`FrameInvalidationTracker` 与 `apply_signed_delta` | `< 220` LOC |
| `crates/unbound-daw/src/views/viewmodel/palette.rs` | 轨色与画布几何常量、`track_color_token`、`track_accent_bar_token`、`track_color_draw`、`track_accent_bar_draw` 与 `track_color_label` | `< 130` LOC |
| `crates/unbound-daw/src/views/viewmodel/workspace_action.rs` | 完整 `WorkspaceAction` 枚举定义（含冻结/解冻/打开与提交原地并轨/刷新分轨遥测变体） | `< 280` LOC |
| `crates/unbound-daw/src/views/viewmodel/freeze.rs` | 新增 `FreezePanelViewState`、`BounceInPlaceDialogState`、`FrozenWriteGuardNotice`、写保护拦截判定与分轨遥测展示格式化 | `< 260` LOC |

### 5. 不可妥协启动、渲染与控制面不变量

1. **永久保留 `.with_desktop_startup_warmup(false)`**：`crates/unbound-daw/src/main.rs` 中 `HostProfile::DesktopApp.capabilities().with_desktop_startup_warmup(false)` 为双平台（尤其 Linux Lavapipe 与 Windows 2025 VDD）桌面首帧启动稳定性的永久不变量，任何波次严禁移除或改为 `true`。
2. **非只读命令必调用 `runtime.invalidate()`**：`main.rs` 的 `with_control_extension` 与新增 `control/actions/e8.rs`、`bridge/dispatch_freeze.rs` 执行任何非只读状态变更（冻结、解冻、原地并轨、弹窗切换、遥测刷新等）后，必须触发 `runtime.invalidate()` 并返回完整 `DirtyFlags::PAINT | DirtyFlags::LAYOUT`，确保无头与真机采集首帧即时重绘、零脏帧滞后。
3. **架构红线零违例**：纯 Rust + `unbound-ui`（Vulkan 1.3），`0 unsafe` / `0 extern` / `0` 解释性注释；不修改 `unbound-daw-core`、`unbound-daw-dsp`、`unbound-daw-audio`、`unbound-daw-mcp`。

### 6. Wave 1C 独占文件围栏与 Wave 2 总装边界

- **Wave 1C 独占允许修改/新增**：
  - `crates/unbound-daw/src/bridge/audio_capture/`、`crates/unbound-daw/src/bridge/audio_backend/`、`crates/unbound-daw/src/bridge/dispatch_freeze.rs`
  - `crates/unbound-daw/src/app/actions/`（含 `freeze_actions.rs`）
  - `crates/unbound-daw/src/views/viewmodel/`（含 `mod.rs`、`palette.rs`、`workspace_action.rs`、`freeze.rs`）
  - `crates/unbound-daw/src/views/freeze_panel/`
  - `crates/unbound-daw/src/control/actions/e8.rs`
  - `docs/adr/0047-*.md`、`docs/adr/0048-*.md`（以及 `ADR-0048` 覆盖的测试目录与 Epoch 8 视觉场景脚本）
- **Wave 2 总装专属（Wave 1C 严禁触碰）**：
  - `crates/unbound-daw/src/bridge/mod.rs`、`crates/unbound-daw/src/bridge/dispatch.rs`
  - `crates/unbound-daw/src/app/mod.rs`
  - `crates/unbound-daw/src/views/mod.rs`、`crates/unbound-daw/src/views/tracks.rs`、`crates/unbound-daw/src/views/timeline/`
  - `crates/unbound-daw/src/control/mod.rs`、`crates/unbound-daw/src/control/inspect.rs`
  - `crates/unbound-daw/tests/integration/main.rs`、`.github/visual-manifest.toml`

## Considered Options

- **将冻结态写保护仅放在底层引擎报错而不做 UI 前置拦截与中文引导**：会导致用户在拖拽音符或调节参数后才收到底层晦涩错误，甚至在拖拽预览结束后静默回弹。采用前端锁态叠加层 + `is_write_blocked_on_frozen_track` 清晰中文 Toast 与一键解冻入口，可提供可预期的专业 DAW 交互体验。
- **把 `freeze_actions.rs` 独立放在 `app/freeze_actions.rs` 并由 Wave 1C 直接修改 `app/mod.rs`**：会违反 Spec `#160` 的 Wave 2 独占文件围栏（`app/mod.rs` 为 Wave 2 总装文件），造成跨轨合并冲突。将原 `app/actions.rs` 目录化为 `app/actions/{mod,workspace,sound_match,freeze_actions}.rs` 可在零触碰 `app/mod.rs` 的前提下同时完成 Advisory #2 治理与新功能封装。
- **在 `UiEngineBridge` 新增方法返回 `Result<_, BridgeError>` 而非 `Result<_, String>`**：会与 Spec `#160` Section 3 面向 Wave 0 冻结的精确契约签名不一致，增加三轨契约对齐成本。严格按 Spec `#160` 冻结 `Result<FreezeTrackUiSnapshot, String>`、`Result<(), String>`、`Result<TrackId, String>` 与 `Vec<StemTelemetryUiSummary>`，并在默认实现返回规范中文提示字符串。

## Consequences

- Wave 0 获得精确、零歧义的 Bridge DTO 与 `UiEngineBridge` 端口签名清单，Wave 1A/1B/1C 三路可零冲突并行推进；
- 桌面端冻结/解冻、冻结波形锁态叠加层、中文写保护引导、原地并轨弹窗与分轨遥测徽章形成完整一致的原生交互与 `[ui_copy]` 规范；
- Advisories #1 与 #2 彻底清零，`bridge/audio_capture/` 与 `bridge/audio_backend/` 每文件 `< 450` LOC，`app/actions/` 与 `views/viewmodel/` 每文件 `< 480` LOC，全 UI 源码目录维持健康可演进水位。
