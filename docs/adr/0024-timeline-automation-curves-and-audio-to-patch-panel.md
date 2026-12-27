# 0024：时间轴自动化曲线可视化编辑与 Audio-to-Patch 桌面交互面板

**Status**: accepted

我们决定在 Epoch 4（Milestone `#12`：`E4-views-modular-automation-polish`，关联 Spec `#97` 与 Codebase Map `#104`）于桌面工作台落地两项端到端创作闭环交互能力：（1）基于原生 `unbound-ui` `Draw2dCommand` 的**时间轴自动化曲线可视化绘制与关键帧编辑**（直接复用 `unbound-daw-core` 既有自动化事务命令）；（2）只读消费 Wave 0 冻结共享契约的**音色匹配（Audio-to-Patch）桌面交互面板与自动保存恢复提示条**。同时冻结 Wave 2 桌面壳层接线（`app/`、`bridge/`、`control/`）与双平台无豁免视觉实拍新增场景矩阵。全链路严格遵守纯 Rust + 原生 `unbound-ui`（Vulkan 1.3）、全仓零 `unsafe` / 零 `.rs` 解释性注释、`.pengj-templates/gate.toml [ui_copy]` 零内部词红线与零 `[skip-visual]` 豁免。

## Context

截至 Epoch 3 结束，底层引擎与核心模型已为自动化与白盒寻优打好底座，但桌面制作人仍缺少直观的可视化交互闭环：

1. **自动化曲线尚无桌面可视化编辑入口**：`crates/unbound-daw-core/src/automation.rs` 已定义 `AutomationLane`、`AutomationTarget`、`AutomationPoint`、`AutomationCurve::{Step, Linear, Exponential { tension }}`，`bus.rs` 已内置 `UpsertAutomationLane` / `RemoveAutomationLane` / `UpsertAutomationPoint` / `RemoveAutomationPoint` 原子事务，且 `unbound-daw-dsp` 与 `unbound-daw-audio` 已具备样本精确无锁求值能力，但桌面时间轴尚不能直接查看、绘制或拖拽关键帧。
2. **Audio-to-Patch 缺乏桌面交互面板**：Epoch 3 在 `unbound-daw-mcp` 实现了确定性白盒寻优内核，Epoch 4 Track B 将补齐参考 WAV 安全导入与有界寻优会话状态机；桌面端需要一套自然中文、零内部术语的交互界面，让音乐制作人可直接导入参考音频、观察寻优进度与声学残差、A/B 试听对比并一键应用或回滚。
3. **工程自动保存缺少启动恢复提示**：Epoch 4 Track A 在 `unbound-daw-core` 落地原子自动保存与崩溃恢复检测；桌面端需要在检测到未保存快照时以非侵入式横幅提示制作人一键恢复或忽略。

## Decision

### 1. 时间轴自动化曲线可视化绘制与交互编辑

#### 1.1 复用既有核心模型与原子事务（零新增 `core` 命令）
- 视图层只读消费 `Project.automation_lanes: BTreeMap<AutomationLaneId, AutomationLane>`，按轨道归属（`TrackGainDb`、`TrackPan`、`TrackSendGainDb`、`TrackNodeParam` 等）叠加显示于对应音轨泳道之上。
- 所有用户编辑操作通过 `WorkspaceAction` 经 `views/viewmodel/automation.rs` 编译为 `unbound-daw-core` 既有原子命令：
  - `Command::UpsertAutomationLane`（首次为目标参数创建/启用自动化通道）；
  - `Command::UpsertAutomationPoint`（点击曲线新增关键帧，或拖拽释放后更新关键帧时间/数值/曲线类型）；
  - `Command::RemoveAutomationPoint`（右键或快捷键/按钮删除选中关键帧）；
  - `Command::RemoveAutomationLane`（清空/移除通道）。
- 所有编辑自动纳入 `TransactionBus` 撤销/重做栈，严禁绕过事务总线直接修改状态或阻塞音频线程。

#### 1.2 坐标同步、值域映射与视口裁剪
- **与时间轴缩放/滚动像素级同步**：`views/timeline/automation.rs` 与 `views/timeline/hit_test.rs` 严格复用 `TimelineViewState::tick_to_x`、`x_to_tick`、`visible_tick_range`、`snap_tick`、`scroll_y_px` 与 `track_height_px`。
- **物理值域归一化与逆映射**：在 `views/viewmodel/automation.rs` 提供纯函数 `automation_value_to_y(target, value, lane_rect)` 与 `y_to_automation_value(target, y, lane_rect)`：
  - `TrackGainDb` / `BusGainDb` / `TrackSendGainDb`：`[-60.0, +6.0] dB`（与混音台对数推子标度一致）；
  - `TrackPan` / `BusPan`：`[-1.0, +1.0]`；
  - `TrackNodeParam`（如 `cutoff_hz`）：按参数范围映射（默认 `[20.0, 20000.0] Hz` 或归一化 `[0.0, 1.0]`），输出强制钳制至有限合法区间。
- **原生 `Draw2dCommand` 曲线渲染（60fps 图元预算受控）**：
  - 将当前通道的 `points` 按 `tick` 升序排列后执行视口裁剪，并**额外保留可视区左/右外侧各 1 个锚点**，保证跨屏边界的线段连续绘制；
  - `AutomationCurve::Step` 绘制水平+垂直阶梯线段；`Linear` 绘制直连线段；`Exponential { tension }` 按屏幕像素跨度自适应采样 `4..=12` 段折线逼近指数过渡；全帧图元总量严格受 `MAX_FRAME_PRIMITIVES_BUDGET` 裁剪；
  - 关键帧以高对比 `Draw2dCommand::Circle` 绘制（常规半径 `4.0px`，悬停/选中/拖拽态半径 `5.5px` + 强对比描边），拖拽态同步绘制实时数值气泡（如 `-3.2 dB`、`L25`、`2.4 kHz`）；
  - 拖拽过程仅更新视图临时态 `TransientAutomationPointDrag`（仅触发 `DirtyFlags::PAINT`），鼠标释放时提交单笔原子 `UpsertAutomationPoint` 事务。

### 2. 音色匹配（Audio-to-Patch）桌面面板与自动保存恢复条

#### 2.1 对 Wave 0 共享契约的视图侧接口需求
Wave 1C 视图层**零依赖 `unbound-daw-mcp` 与 `unbound-daw-dsp` 寻优内部实现**，仅只读消费 Wave 0 在 `crates/unbound-daw-core` 冻结的共享契约：
- **`ReferenceAudioMeta`**：参考音频纯文件名（严禁暴露本地绝对路径）、采样率、时长（秒）、声道数、响度与峰值摘要；
- **`AudioToPatchStage`**：`Idle` / `Analyzing` / `Optimizing` / `Ready` / `Applied` / `Failed`；
- **`AudioToPatchCandidateView`**：候选排序、声学残差、匹配度百分比、声学门禁通过标志及关键参数前后对比列表；
- **`AudioToPatchSessionSnapshot`**：当前阶段、目标音轨 `TrackId`、参考音频元数据、当前迭代/最大迭代预算、最优残差、候选列表、当前试听槽位（`PreviewSlot::BaselineA` / `CandidateB`）、可回滚基线版本与自然中文状态提示；
- **`RecoveryCandidate` & `RecoveryAction`**：自动保存快照标识、工程名、本地可读保存时间、摘要文本，以及 `Restore` / `Discard` 动作枚举。

#### 2.2 桌面界面布局与 `[ui_copy]` 零内部词红线
1. **音色匹配面板（`views/audio_to_patch.rs`，挂入 `BottomDrawerTab::SoundMatch`）**：
   - 底部抽屉页签扩展为 4 项：**「钢琴卷帘」**、**「混音台」**、**「白盒参数」**、**「音色匹配」**；
   - **顶栏操作区**：**「导入参考音」** 按钮、目标音轨徽标、阶段状态胶囊（如「待导入参考音」「分析参考音色」「参数寻优中」「寻优完成 · 待试听」「已应用至音轨」）、**「开始匹配」** / **「停止」** 按钮；
   - **寻优进度与声学残差区**：原生 `Draw2dCommand` 进度条与残差收敛条，展示迭代进度（如 `迭代 12 / 24`）、匹配度（如 `匹配度 92%`）、残差值（如 `残差 0.08`）以及声学校验徽标（**「声学检测通过」** / **「声学检测未通过」**）；
   - **A/B 试听与一键应用/回滚区**：参考音频摘要胶囊（文件名、时长、响度）、**「A/B 试听」** 切换按钮（基线 A / 候选 B）、**「一键应用」**、**「一键回滚」**与关键参数前后对比表（如 `截止频率 1.2 kHz → 2.6 kHz`）。
2. **自动保存恢复提示条（`views/layout.rs` + `views/mod.rs`）**：
   - 当 `WorkspaceViewState.recovery_candidate` 为 `Some` 时，在协作行下方渲染紧凑恢复提示条：`检测到未保存的工程快照 · <工程名> (<时间>)`，右侧提供 **「恢复工程」** 与 **「忽略」** 按钮。
3. **严格遵守 `.pengj-templates/gate.toml [ui_copy]` 禁词表**：
   - `crates/unbound-daw/src` 中任何用户可见文案**严禁**出现 `ADR`、`Issue`、`PR`、`unbound-ui`、`unbound-webview`、`Vulkan`、`FFI`、`MCP`、`Consolidator`、`PatchGraph`、`BpmMilli`、`SampleFrame`、`PPQ`、`EngineSnapshot`、`ViewBuilder`、`OffscreenTestHarness`、`Lavapipe`、`WinVDD` 及任何英文内部结构名（包括 `Audio-to-Patch` 内部代号，用户界面统一呈现为自然中文 **「音色匹配」**）。

### 3. Wave 2 壳层接线与双平台无豁免视觉实拍新增场景

#### 3.1 Wave 2 桌面桥接与控制面扩展（`app/`、`bridge/`、`control/`）
- **`bridge/`**：接入 Track A 的 `.mid` 导入导出与自动保存恢复接口（`recovery_candidate`、`restore_recovery`、`dismiss_recovery`），接入 Track B 的参考 WAV 导入与音色匹配寻优会话控制（`audio_to_patch_snapshot`、`import_reference_wav`、`start_audio_to_patch`、`toggle_audio_to_patch_ab`、`apply_audio_to_patch`、`rollback_audio_to_patch`），并确保 `bridge/mod.rs` 维持 `< 550` LOC（必要时新增 `bridge/autosave.rs` 与 `bridge/sound_match.rs`）。
- **`control/`**：补齐控制面命令 `daw.automation.{toggle,upsert_point,remove_point}`、`daw.sound_match.{import_ref,run,ab,apply,rollback}`、`daw.autosave.{simulate_recovery,restore,dismiss}`、`daw.smf.{import,export}` 及 `ControlInspectSummary` 对应只读巡检字段。
- 永久保留 `main.rs` 的 `.with_desktop_startup_warmup(false)` 启动护栏、Windows 串行控制面 HTTP 排队（`enqueueHttp` + `Connection: close`）与 Linux `fonts-noto-cjk` 字体基线。

#### 3.2 双平台真机视觉实拍矩阵（`.github/visual-manifest.toml` + `epoch4-workspace.json`，零 `[skip-visual]`）

| 场景 ID | 媒体 | 主题 | 验收覆盖点 |
| :--- | :---: | :---: | :--- |
| `export_filename_full` | WebP | `dark` | **J1 闭环**：Windows 与 Linux 双平台完整展示 `unbound-daw-mixdown.wav`（零 `.wa` 裁切），且响度/峰值胶囊与权威 `acoustic-report.json` 误差 `<= 0.05` |
| `mixer_fx_sends_compact` | WebP | `dark` | **J2 闭环**：含 FX 插入槽位通道条的 Send/声像紧凑胶囊零右缘溢出，推子区自适应高度且底部保留安全留白 |
| `whitebox_drawer_padding` | WebP | `dark` | **J3 闭环**：`1280×800` 默认抽屉高度下底排滑块手柄底部留白 `>= 12px` 无贴底 |
| `timeline_pad_cyan_align` | WebP | `dark`, `light` | **J4 闭环**：Windows 与 Linux 深浅双主题下 `Pad` 轨色一致对齐高辨识浅青/深青，与 `Drums` 主色蓝清晰区分 |
| `timeline_automation_curve` | WebP | `dark` | 时间轴自动化曲线折线/阶梯/指数采样渲染、关键帧手柄选中高亮与拖拽数值提示，与时间轴缩放/滚动严格同步 |
| `sound_match_panel_ready` | WebP | `dark` | 音色匹配桌面面板：参考音摘要、寻优迭代/匹配度/残差与声学检测通过徽标、A/B 试听切换与一键应用/回滚（零 `[ui_copy]` 禁词） |
| `autosave_recovery_banner` | WebP | `dark` | 启动自动保存恢复提示条展示及「恢复工程 / 忽略」交互入口 |
| `daw_e4_automation_and_match_flow` | MP4 | `dark` | 动态闭环录屏：自动化关键帧增删拖拽 → 音色匹配导入参考音 → 寻优完成 → A/B 试听 → 一键应用/回滚 → 自动保存恢复 |

## Considered Options

- **为时间轴自动化新建一套独立于 `core::bus::Command` 的 UI 本地曲线存储**：会割裂撤销/重做栈与 DSP 实时求值链路，造成前后端状态分叉；直接复用 `core` 既有 4 条自动化事务命令零冗余且天然支持 Undo/Redo 与协同 Diff。
- **在 `views/audio_to_patch.rs` 中直接调用 `unbound-daw-mcp` 寻优器**：破坏 Track B / Track C 的 Wave 1 互斥围栏与零耦合架构；只读消费 Wave 0 冻结的 `AudioToPatchSessionSnapshot` 契约可使 Wave 1B 与 Wave 1C 完全并行编译测试。
- **通过弹窗模态对话框阻断启动以处理自动保存恢复**：易在双平台无头自动化实拍与日常启动流中阻断主工作区；顶栏下方非侵入式恢复提示条既醒目又安全可控。

## Consequences

- 音乐制作人首次在纯 Rust 原生桌面 DAW 内获得完整的自动化曲线编辑、参考音频音色匹配（A/B 试听 + 一键应用/回滚）与崩溃恢复闭环。
- 视图层对核心与寻优后端完全零耦合，Wave 1C 可基于 Wave 0 契约独立完成全量无头测试，Wave 2 Consolidator 只需完成壳层接线与双平台实拍即可合龙。
- 双平台真机视觉实拍矩阵将 J1–J4 精修与 Epoch 4 全部新增桌面场景纳入零豁免回归防线。
