---
trigger: always_on
description: FolioLab egui UI pixel alignment, multi-window visual consistency, context menu safety, and workflow confirmation rules.
---

# FolioLab UI 与协作工程强约束规则

每次修改或新增 FolioLab 的任何 UI 面板、弹窗、工具栏或独立窗口，**必须严格遵守以下 5 条铁律**，违背任何一条均视为未完成：

## 1. 同行控件像素级严格居中对齐（彻底杜绝按钮/下拉框错位）
- **禁止**在垂直容器内使用 `ui.horizontal_centered(|ui| ...)`（它会纵向占满全部剩余高度，把后续内容挤出屏幕）。
- **必须**使用 `crate::theme::row_centered(ui, height, |ui| { ... })`（标准行高 `28.0`，紧凑行高 `24.0`）。
- **禁止在水平工具栏/筛选行中使用原生 `egui::ComboBox`**：`egui::ComboBox` 内部自带顶对齐包装与额外内边距，会导致下拉框永远比同行的标签/按钮下沉 3~4px！凡位于工具栏、筛选栏、表单横排的下拉选择框，**必须使用 `crate::theme::aligned_dropdown`（严格 `28.0px` 定高自绘按钮 + `popup_below_widget`）**，保证与同行所有控件中轴线 0px 偏差。
- 右对齐操作栏必须置于 `Layout::right_to_left(Align::Center)` 中，并在其左侧控件预留宽度或使用自适应截断，确保窗口缩窄时永不裁剪按钮。

## 2. 所有新开发 / 独立窗口必须与主窗口 100% 视觉风格统一
- 凡是独立 OS 窗口（`ViewportBuilder` / `show_viewport_immediate`），**必须与主窗口共用同一套视觉外壳与设计系统**：
  1. **无边框一体顶栏**：使用 `.with_decorations(false)` + `crate::theme::titlebar_drag_behavior` + `crate::theme::window_controls` + `crate::theme::handle_window_resize_edges`，禁止出现系统默认白色标题栏。
  2. **主题与浅色模式一致**：必须使用 `apply_theme_with_accent` 与 `ThemePalette`，禁止给面板加突兀黑边（浅色模式下使用 `Stroke::NONE` + 细腻 `p.hairline` 分隔线）。
  3. **壁纸与磨砂玻璃引擎统一**：独立窗口必须接入 `WallpaperEngine`（纯净 / 极光粒子 / 静谧星尘 / 本地壁纸 + 透明度控制 + `for_wallpaper` 磨砂玻璃配色），保持与主窗口一致的视觉质感。
  4. **设置与弹窗组件统一**：设置界面优先复用主窗口居中圆角双栏设置模态窗（`settings_modal_card`）的卡片与分栏规范，不另造风格割裂的页面；禁止重复在顶栏与侧栏同时放两个设置入口。
- **禁止在窗口打开期间每帧将 `outer_rect`/`inner_rect` 回写进 `ViewportBuilder`**：仅在窗口从关闭变为打开时读取一次初始位置与尺寸快照传入 `ViewportBuilder`，避免 Windows DPI 缩放下引发窗口持续抖动。

## 3. 分栏堆叠、右键子菜单、卡片等高与状态条边界
- 任何 `ui.horizontal` / `ui.horizontal_top` 下的 `allocate_ui` 或 `ScrollArea::vertical`，内部**必须显式包裹 `ui.vertical(|ui| { ... })`**，防止继承横向布局；相邻分栏间绘制 `1px` `p.hairline_soft` 分隔线。
- 卡片如需响应右键菜单或点击，必须用 `ui.scope_builder(UiBuilder::new().sense(Sense::click()), |ui| { ... })` 包裹，禁止直接对 `Frame::show().response` 绑定 `.context_menu(...)`。
- 右键菜单内的二级子菜单**禁止在靠右区域直接使用原生 `ui.menu_button`**（屏幕边缘裁剪会把它挤回主菜单正上方遮挡选项），必须使用智能左右翻转的 `ctx_submenu`（右侧空间不足时自动向左展开）。
- 列表卡片保持统一高度，标签/计数优先同行紧凑排布；底部 Toast/状态提示条必须在 `SidePanel::left` 之后声明或浮于右侧内容区底部，**绝不侵入左侧边栏**。

## 4. 表单简洁与交互一致性
- 输入框默认不填冗余 `hint_text` 与大段说明废话，依靠清晰简洁的字段标签表意。
- 树形父目录（合集、群组、公开文库池子目录）保持统一交互：左侧 `▸/▾` 箭头直接展开/收起；点击父节点第 1 次选中并展开、第 2 次收起。
- 全局所有文本输入与渲染支持 Windows 微软输入法（`Win + .`）Unicode 表情符号与颜文字（加载 `seguiemj.ttf` / `seguisym.ttf` 字体回退）。

## 5. 需求拆解与确认策略
- **仅当用户明确要求先拆解/分析需求**（如「先分析需求」「拆解一下需求给我 md」）时，才生成需求拆解 `.md` 文档并等待用户确认后再编码。
- 对于明确的小需求或常规修改，直接执行实现并验证，不再额外暂停确认。
