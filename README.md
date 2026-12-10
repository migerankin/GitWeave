# GitWeave

把 Git 提交历史变成可拖拽、可连线的有向无环图。所有图形操作都会先被解释成明确的 Git 语义、经过合法性校验与**真实 Git 预演**，确认后才执行真实 Git 命令。

- 技术栈：Tauri 2 + Rust + Vue 3 + TypeScript + Vite + Pinia + Arco Design Vue + Vue Flow + ELK.js + Git CLI
- 平台：Windows 10 / 11 优先
- 设计原则：图形是仓库真实状态的投影，绝不伪造 Git 操作结果

## 功能状态

### 已实现

| 能力 | 说明 |
| --- | --- |
| 仓库打开 / 刷新 | 目录选择、非裸仓库校验、结构化历史读取 |
| DAG 渲染 | Commit 节点（短 Hash/提交信息/作者/时间/分支/标签/HEAD）、分支配色、三次贝塞尔连线与方向箭头、Merge 标记、MiniMap |
| 自动布局 | ELK layered（方向从左到右），可手动拖动节点并实时更新连线 |
| 详情面板 | 提交详情、父/子提交跳转、所属分支与标签、变更统计（不提供完整 diff） |
| 搜索 | 按 Hash / 信息 / 作者过滤并聚焦 |
| 拖拽解释器 | 提交 → 分支标签（Cherry-pick）、分支标签 → 提交（Fast-forward/Reset）、分支标签 → 分支标签（Merge）、分支标签 → 删除区（删除分支）、提交 → 提交（Reorder/Rebase）、连线端点重连（Rebase） |
| 操作预览 | 校验消息、风险等级、冲突状态、影响提交/分支、引用快照、旧→新 Hash 映射、操作前后 DAG 对比、将执行的命令清单 |
| 冲突预演 | `git clone --shared` 临时仓库中真实执行计划命令，检测索引冲突后彻底清理 |
| 真实执行 | 参数数组调用 Git CLI（无 shell 拼接）；执行后重新读取仓库状态 |
| 安全限制 | 进行中操作阻断、工作区不干净阻断历史重写、当前分支禁止删除、Hard Reset / 强删默认禁止、环检测、远程分支不可直接改、已推送分支重写告警 |
| 撤销 | 基于操作前引用快照，仅在引用未再变更且工作区干净时恢复 |
| 主题 | 浅色 / 深色 |

支持的操作：Checkout/Switch、Detached HEAD 检出、Create/Delete/Rename Branch、Create/Delete Tag、Cherry-pick（支持多个连续提交）、Merge（FF / Merge Commit / `--no-ff`）、Rebase、Squash、Reorder、Reset（Soft/Mixed/Hard）、Move Branch、Revert、Amend。

### 未实现（明确标记，不以可用状态呈现）

- 冲突解决流程（检测到冲突直接阻断，不进入 Git 冲突状态）
- Merge Commit 的 Cherry-pick / Revert（需要 mainline 参数）
- Force Push、远程分支写操作
- `Restore` 指定文件历史版本（需求中列为后续扩展）
- 交互式 rebase 的任意区间编辑（当前支持相邻/尖端连续区间的 Squash 与 Reorder）

## 开发与运行

```bash
npm install

# 浏览器预览模式：界面与交互意图可完整查看，但不执行真实 Git
npm run dev

# 桌面端（需要 Rust + MSVC 工具链）
npm run tauri:dev
npm run tauri:build
```

### 环境要求

- Node.js 20+
- Git 2.30+（`git` 需在 PATH 中）
- 桌面端编译：Rust（MSVC 目标）+ Visual Studio Build Tools（C++ 生成工具）+ Windows SDK + WebView2 运行时

> 本仓库未提交编译产物。没有本地 Rust/MSVC 环境时，可用 `.github/workflows/build.yml` 在 `windows-latest` 上跑测试并打包，产物在 Actions 的 `gitweave-windows` artifact 中。

## 测试

```powershell
# 生成 14 个测试场景仓库（需求"十一、测试要求"）
powershell -ExecutionPolicy Bypass -File scripts\make-fixtures.ps1

# 真实 Git 集成测试（需要 Rust 工具链）
cargo test --manifest-path src-tauri/Cargo.toml
```

集成测试位于 `src-tauri/tests/git_ops.rs`，覆盖线性历史、创建/删除分支、Cherry-pick、FF 与真 Merge、冲突 Rebase 阻断、Rebase 重写映射、Squash、Reorder、Hard Reset 门禁、撤销、Detached HEAD、脏工作区阻断。

## 目录结构

```
src/                    前端
  api/                  Tauri invoke 桥接 + 浏览器 mock
  graph/                Vue Flow 模型、ELK 布局、分支配色
  logic/                拓扑工具与 Operation Interpreter
  stores/               Pinia：仓库 / 视图 / 拖拽 / 操作
  components/           工具栏、画布、节点、连线、右侧面板、预览弹窗
src-tauri/src/          Rust 后端
  git.rs                Git CLI 封装与参数校验
  history.rs            提交历史与引用读取
  status.rs             工作区状态
  operations.rs         操作计划编译（校验 + 命令 + 预演）
  branch/tag/merge/    各操作的命令构造
  rebase/cherry_pick/
  reset/revert.rs
  validator.rs          安全事实采集
  preview.rs            临时克隆预演与冲突检测
  executor.rs           执行、引用快照、撤销、操作日志
scripts/                图标生成、测试仓库生成
docs/ARCHITECTURE.md    架构与交互语义
```

## 已知限制

- 大型仓库单次最多读取 6000 个提交（超出会标记为截断）
- 预演使用 `git clone --shared` 临时克隆，超大仓库首次预演有明显耗时
- 撤销依赖"引用未被再次修改"，任何外部变更都会拒绝撤销而不是冒险覆盖
