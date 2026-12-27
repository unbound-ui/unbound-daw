# 0017：专业桌面 DAW 交互升级、Epoch 2 视觉口径修复与「智能协同」视觉 Diff 幽灵态设计

**Status**: accepted

我们决定在 Epoch 3（Milestone `#9`：`E3-daw-ux-diff-ghost-debt`）对 `crates/unbound-daw` 桌面工作台进行专业级 DAW 交互升级，一次性收敛 Epoch 2 Independent Judge（`#1#issuecomment-8112782634`）指出的全部 5 项非阻塞视觉/口径注记，补齐混音台通道条专业控件、底部抽屉可拖拽高度调节、编曲时间轴显式小节标尺与可拖拽循环区间条（Loop Brace），并落地基于结构化差异快照的「智能协同」视觉 Diff 幽灵态叠加层。全链路严格保持纯 Rust + 原生 `unbound-ui`（Vulkan 1.3）、零 WebView / C++ FFI / `unsafe`、零解释性源码注释，以及 `.pengj-templates/gate.toml [ui_copy]` 自然中文文案红线。

## Context

Epoch 2 双平台真机实拍（Windows VDD `1296×840` 与 Linux Lavapipe `1280×800`）已验证多轨编曲时间轴、钢琴卷帘、对数 dBFS 电平表、白盒参数抽屉与智能协同 A/B 回滚全闭环可用，但 Independent Judge 在逐帧看图与 WAV 二进制独立复核后记录了 5 项具体待打磨项及 4 项面向音乐制作人的交互缺口：

1. **右侧主总线标尺末尾裁切（双平台）**：`views/layout.rs` 中 `DEFAULT_RIGHT_METER_WIDTH_PX = 180.0`，而 `views/meters.rs` 底行文本 `标尺 0 / -6 / -12 / -24 / -60 dB`（`11.0px`）超出卡片内可用宽度，双平台均裁切为 `... -60 d`。
2. **Windows 导出文件名末尾截断**：`views/layout.rs` 的 `build_toast_capsule` 与协作行共享水平空间，Windows 字体度量略宽导致 `导出完成：unbound-daw-mixdown.wav` 末尾 `v` 被截断为 `.wa`。
3. **导出完成胶囊与离线 `AcousticReport` 响度口径分叉（约 `3.0 LUFS` 偏差）**：`app.rs` 在构建导出完成 Toast 时读取了 `last_detailed_export_report()` 的 `integrated_lufs` / `true_peak_dbtp`（`-20.4 LUFS · -5.9 dB`），而离线导出产物 `acoustic-report.json` 及 WAV 重算采用 `AcousticReport` 的 `approx_lufs` / `peak_dbfs`（`-23.41 LUFS · -6.01 dB`）。
4. **深色模式 `Bass` 与 `Drums` 轨色区分度双平台微差**：`views/viewmodel.rs` 的 `track_color_token` 将 `Drums`（`color_index = 0`）映射为 `Token::PRIMARY`、`Bass`（`color_index = 1`）映射为 `Token::ACCENT`，在 Windows 深色渲染下两者色相接近，片段块区分度偏弱。
5. **默认 `1280×800` 下底部抽屉垂直视野偏紧凑**：`PianoRollViewState::default()` 硬编码 `scroll_top_pitch: 84`（C6），切换至低音区片段（如 `Drum Groove` MIDI 36–46）时首屏仅见底部力度条而不见音符块；`views/whitebox.rs` 的 2×3 参数网格缺少底部安全内边距，最底排「起音时间 / 释音时间」滑块手柄紧贴窗口底边。
6. **核心 DAW 专业交互尚有缺口**：混音台通道条仅有电平条与 `M / S` 按钮，缺少推子、声像、Send 与 FX 槽位；底部抽屉虽在 `WorkspaceLayoutState` 中已有 `resize_bottom_drawer`，但缺少顶边可拖拽手柄；编曲时间轴顶部仅有竖线与细循环条，缺少 `1 | 2 | 3 | 4` 显式小节号标尺与可拖拽 Loop Brace；开启「变更对比」后仅在顶栏 Toast 展示文字摘要，尚未在时间轴与参数滑块上直观叠加差异幽灵层。

## Decision

### 1. 收敛 Epoch 2 Independent Judge 全部 5 项视觉与口径修复

1. **右侧主总线 `dB` 标尺防裁切（Wave 1C）**：
   - 将 `DEFAULT_RIGHT_METER_WIDTH_PX` 从 `180.0` 适度放宽至 `196.0`（或为标尺行提供紧凑格式 `0 / -6 / -12 / -24 / -60 dB` + `10.5px` 字体并预留右侧 `8px` 安全余量），同时在电平条刻度线旁直接绘制对齐的 `dB` 数值标签，确保 Windows/Linux 双平台零裁切。
2. **导出完成 Toast 文件名防截断（Wave 1C）**：
   - 升级 `build_toast_capsule` 布局：允许 Toast 容器在协作行中弹性伸展（`flex_grow(1.0)` + 适当缩减非关键间距），为导出文件名保留完整显示宽度；当超长自定义文件名超过容器上限时采用中间/头部可控省略并保留扩展名（如 `...mixdown.wav`），确保默认 `unbound-daw-mixdown.wav` 在 Windows `1280×800` / `1296×840` 下完整无截断。
3. **导出胶囊统一消费权威离线 `AcousticReport` 口径（Wave 0 契约 + Wave 2 接线）**：
   - Wave 0 在 `crates/unbound-daw-core/src/acoustic.rs` 沉淀统一权威 `AcousticReport`（包含统一的响度与峰值字段）。
   - Wave 2 在 `bridge/export.rs`、`app.rs` 与 `control/inspect.rs` 中统一读取该权威 `AcousticReport` 字段，彻底消除 UI 胶囊与 `acoustic-report.json` 之间约 `3.0 LUFS / 0.1 dB` 的口径偏差，并在端到端视觉+声学测试中增加数值一致性断言（误差 `<= 0.05`）。
4. **深色模式 `Bass` / `Drums` 色彩区分度双平台对齐（Wave 1C）**：
   - 调整 `track_color_token` 槽位映射与片段填充/描边对比度策略，使 `Drums`（`index 0`，主色蓝 `Token::PRIMARY`）与 `Bass`（`index 1`，高辨识青/翠绿语义 Token，如 `Token::SUCCESS` 或高对比度 `Token::ACCENT` 配合独立高亮顶边条）在深/浅双主题与 Windows/Linux 双平台下均具备明确色相分离，同时保持 100% 语义 Token 体系（零硬编码 RGB 破坏主题一致性）。
5. **钢琴卷帘自动居中音符重心与白盒参数抽屉底部安全内边距（Wave 1C）**：
   - 在 `PianoRollViewState` 新增 `center_on_clip_notes(clip: &MidiClip, viewport_height_px: f32)`：在初始化默认选中片段或用户切换选中片段进入钢琴卷帘时，计算片段内所有音符的音高重心（平均音高或 `[min_pitch, max_pitch]` 中点），自动将 `scroll_top_pitch` 定位至使音符重心居中于当前可视琴键网格（钳制在 `[24, 127]`），确保首屏即见音符块与力度条。
   - 在 `views/whitebox.rs` 为底部抽屉参数容器增加显式底部安全内边距（`padding_bottom >= 14.0px`）并优化行间距与滚动/分页适配，彻底解决最底排「起音时间 / 释音时间」滑块贴底问题；同步预留物理建模音源与 FX 链切换页签入口（消费主线 2 `DspNodeRegistry` 自描述参数元数据）。

### 2. 专业桌面 DAW 核心交互补齐

1. **混音台通道条升级（`views/mixer.rs` + `views/viewmodel/actions.rs`）**：
   - 每轨通道条宽度扩展为紧凑专业规格（约 `124–136px`，支持横向滚动以适配多轨），自上而下排布：
     - **轨名与轨色标头**；
     - **FX 插入槽位区**（最多 4 槽位，显示节点中文简称如 `均衡`、`压缩`、`延迟`、`混响`，点击可展开至白盒参数抽屉对应节点，右侧带紧凑旁路开关按钮 `旁路`）；
     - **Send 旋钮与声像旋钮行**（紧凑旋转交互 + 双击复位，`Send` 控制总线发送量，`声像` 支持 `L100 .. C .. R100`）；
     - **垂直对数音量推子 + 双声道对数电平表并排区**（推子范围 `-60.0 dB` 至 `+6.0 dB`，`0.0 dB` 基准刻度线，支持滚轮/Shift `0.1x` 微调与双击复位 `0.0 dB`）；
     - **底部 `M`（静音）/ `S`（独奏）与精确 `dB` 数值胶囊**。
   - 所有参数调节在拖拽态走视图临时预览，释放/确认时通过 `WorkspaceAction` 经 `TransactionBus` 提交单笔原子命令，严禁阻塞音频线程。
2. **底部抽屉顶边可拖拽高度调节（`views/layout.rs` + `views/mod.rs`）**：
   - 在编曲时间轴与底部抽屉页签栏之间增加 `6px` 高的水平分隔拖拽手柄（带居中视觉握把线与语义标签「调整底部面板高度」），拖动时实时调用 `WorkspaceLayoutState::resize_bottom_drawer`，钳制在 `[MIN_BOTTOM_DRAWER_HEIGHT_PX, MAX_BOTTOM_DRAWER_HEIGHT_PX]` 与视口占比上限内，仅在高度变化时触发 `DirtyFlags::LAYOUT | DirtyFlags::PAINT`。
3. **编曲时间轴显式 `1 | 2 | 3 | 4` 小节标尺与可拖拽 Loop Brace（`views/timeline.rs` + `views/viewmodel/timeline.rs`）**：
   - 在 `TIMELINE_RULER_HEIGHT_PX`（扩展至 `32.0px`）内分上下两层：
     - 下层绘制显式小节号标尺 `1`、`2`、`3`、`4` ...（随水平缩放自动按 1/2/4 小节步长疏密抽稀避免重叠）与拍线刻度；
     - 上层绘制高亮可拖拽循环区间条（Loop Brace），两端带独立左/右边界拖拽手柄，中部支持整体平移拖拽；拖拽中更新 `TransientLoopDrag` 虚线预览与目标小节提示，释放时提交原子循环区间命令（自动按当前量化精度吸附并保证 `end > start`）。

### 3. 「智能协同」视觉 Diff 幽灵态叠加层与文案红线

- **消费 Wave 0 `DiffOverlaySnapshot` 契约**：
  - 视图层不直接解析底层协议或事务日志，只读消费 Wave 0 沉淀的 `DiffOverlaySnapshot`（包含：`active: bool`、`preview_slot`、全局变更项如 `bpm_change: Option<(u32, u32)>`、参数差异列表 `param_diffs: Vec<ParamDiffGhost>`、音符/片段差异列表 `note_diffs: Vec<NoteDiffGhost>`、`clip_diffs: Vec<ClipDiffGhost>`）。
- **双场景视觉幽灵态呈现**：
  - **参数滑块与混音台幽灵态**：当「变更对比」激活且某参数存在差异时，在对应滑块轨道/推子旁以半透明幽灵标记绘制基线 A 位置与候选 B 位置及连接高亮段，并在数值胶囊旁显示前后对比徽标（例如 `120 → 124 BPM`、`1.2 kHz → 2.4 kHz`、`+0.0 → -2.5 dB`）。
  - **编曲时间轴与钢琴卷帘幽灵态**：新增音符/片段以高亮虚线框 + `+` 角标叠加，删除项以半透明删除线轮廓叠加，移动/改时长项以原位半透明幽灵框 + 指向箭头连接新位置；单帧叠加图元受 `MAX_FRAME_PRIMITIVES_BUDGET` 统一裁剪，确保 60fps 零掉帧。
- **严守 `gate.toml [ui_copy]` 自然中文文案红线**：
  - 所有新增用户态文案必须使用自然中文，例如：**「智能协同」**、**「变更对比」**、**「差异幽灵层」**、**「基线 A」**、**「候选 B」**、**「已调整」**、**「新增」**、**「移除」**、**「均衡」**、**「压缩」**、**「延迟」**、**「混响」**、**「发送量」**、**「声像」**。
  - **严禁**在 `crates/unbound-daw/src` 中任何用户可见字符串出现 `MCP`、`PatchGraph`、`EngineSnapshot`、`DiffOverlaySnapshot`、`AcousticReport`、`BpmMilli`、`PPQ`、`ViewBuilder`、`Consolidator` 等内部标识。

## Considered Options

- **仅在顶栏 Toast 展示文本变更列表而不做画布/滑块幽灵叠加**：实现成本低，但制作人无法直观将声音 A/B 差异定位到具体轨道、音符或参数旋钮，未能满足专业协同体验。
- **直接让 `views/` 依赖 `unbound-daw-mcp` 解析协同差异**：违背底层隔离与零耦合边界（`views/` 只能消费 `unbound-daw-core` 的只读契约），且会引入跨主线编译冲突。
- **在导出 Toast 中同时展示两套响度数字（`integrated_lufs` 与 `approx_lufs`）**：增加界面信息噪音并导致用户困惑，远不如由 Wave 0 统一单一权威 `AcousticReport` 口径。

## Consequences

- Epoch 2 Independent Judge 的全部 5 项非阻塞视觉/口径注记得到精确到源码级的彻底根治。
- 混音台、编曲时间轴、钢琴卷帘与白盒抽屉补齐专业桌面 DAW 必备交互，且全部交互状态变更仍维持无锁、原子事务与 60fps 视口裁剪约束。
- 视觉 Diff 幽灵态与 Wave 0 契约严格解耦，Wave 1C 可基于 mock/契约类型独立完成全部视图绘制与无头测试，Wave 2 仅需完成真实引擎数据接线与双平台实拍验收。
