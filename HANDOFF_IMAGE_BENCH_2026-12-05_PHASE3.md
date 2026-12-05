# 会话交接 — Image Bench（Phase 3 完成）

**日期：** 2026-12-05
**项目：** `D:\Projects\MicroToolsLab\image-bench`（Micro Tools Lab / 刃研社）
**规格：** `docs/SPEC_V0.1.md`（r2，已确认，唯一实现依据）
**审计：** `docs/PARSER_AUDIT.md`
**状态：** Phase 0 / 1 / 2 / 3 完成；Phase 4（Skill）与 Phase 5（QA）未开始；仓库仍未 git init、未建 GitHub、CI 未运行、未打 release。

> 这是会话交接，不是仓库长期文档。新会话先读仓库里的 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`、`docs/PARSER_AUDIT.md`，再读本文件。

---

## 0. 30 秒状态

- `identify` / `meta` 已完整接线：JSON 信封、退出码 0/1/2/3、遍历排序截断、`consistent`、table、`--redact gps`。
- 输出结构在 `bench-core::models`：`Envelope`、`IdentifyData/Item`、`MetaData/Item`、`MetadataOutput` 与分段输出。
- **106 个测试通过**（core 70、CLI 单元 11、CLI 黑盒 25），`RUSTFLAGS="-D warnings"` 无 warning。
- 顺带修正 Phase 1 的 JPEG 头部：SOF 位深现在带 `bit_depth_basis = per_channel`。
- **未在 Windows x64、宿主机 stable、MSRV 1.80、真实图片语料或 fuzz 下验证。**
- 仓库 `Cargo.lock` 尚未因新增 `serde_json` 引用而刷新；宿主第一次 `cargo test` 会更新它。

## 1. 本次会话做了什么

1. 写 `crates/bench-core/src/models/`：
   - `envelope.rs`：`Envelope<T>`、`Status`、`Issue`、`schema_version = 1`、`usage_error`。
   - `identify.rs` / `meta.rs`：与 SPEC §8.3 / §9.2 对齐。
   - 可选字段语义：EXIF 缺省字段省略；`detected_format` / `mime` / `width` 等按 SPEC 保持 `null`。
2. 重写 CLI：
   - `main.rs`：clap 解析、失败时的信封、状态与退出码、stdout/stderr 分工。
   - `args.rs`：全局参数、`identify` / `meta`、`--redact gps`；解析失败时从原始参数推断 `--format` 与命令名。
   - `paths.rs`：绝对路径、正斜杠、扩展名、Unicode 小写排序、Windows 重解析点属性判定。
   - `walk.rs`：`lstat` 跳链接、目录枚举、`--recursive` / `--max-depth`、`--max-files`、重复输入保留。
   - `commands.rs`：打开 → `BoundedReader` → 4 KiB 前缀检测 → 头部 → 元数据 → 一致性；错误与警告映射。
   - `timefmt.rs`：无依赖 ISO 8601 UTC（秒精度）。
   - `table.rs`：人读表格，列不稳定。
3. 测试：
   - `crates/cli/tests/cli.rs` 25 个黑盒用例，全部使用临时目录与合成最小二进制。
   - core `models` 6 个单测；CLI 单元 11 个（paths 2、walk 4、timefmt 4、table 1）。
4. 更新 `TESTING.md`、`HANDOFF.md`、`README.md`、本文件。
5. 顺带修正 `headers/jpeg.rs` 的 `bit_depth_basis`，并在头部测试与黑盒测试里加断言。

## 2. 已定决策（不要重开）

**前几轮已定，继续有效：**

1. 独立仓库、独立版本，不并入 `image-viewer`；不共享 crate，只对齐契约。
2. V0.1 只做 `identify` + `meta`，形态只做 CLI + Agent Skill。
3. V0.2 再加 `strip` + `favicon`。
4. 不引入 `image` crate，不解码像素，不写任何文件；EXIF / TIFF IFD 自研。
5. SPEC §20 六条：SVG 只识别；NEF/ARW/DNG 报 `tiff`；元数据只出常用字段；自研解析器；`schema_version = 1`；重复输入保留。
6. ISO BMFF 只认已知图片品牌，取第一个 `ispe`。
7. EXIF 只走三层，不读 `next` 指针。
8. 压缩 `iTXt` 不 inflate；`zTXt` 不碰。
9. GPS 缺半球参考判 `corrupt`，不猜正负。
10. IPTC 通过 8BIM `0x0404` 定位；ICC / XMP / IPTC 只报存在性与字节数。
11. `redacted` 只能由 CLI 产生；`bench-core` 永远返回原始坐标。

**本次新增，不要重开：**

12. **状态判定**：没有错误 → `success`（即使 0 项）；有错误且有成功项 → `partial` / exit 3；有错误且无成功项 → `error`、`data = null` / exit 2。
13. **文本条目输出为 JSON 对象**（按 SPEC §9.2 示例），键顺序确定；重复键保留最后一个值。不改成数组。
14. **参数错误一律信封**（默认 JSON）；`--format table` 时错误写 stderr、stdout 为空。`--help` / `--version` 永为文本、exit 0。
15. **重解析点**：除 `FileType::is_symlink` 外，Windows 上检查 `FILE_ATTRIBUTE_REPARSE_POINT`（`0x400`），junction 也跳过并记 `LINK_SKIPPED`。
16. **`--max-depth` 截断** 也置 `truncated = true` 并记 `SCAN_TRUNCATED`（SPEC §7.10）。
17. **元数据预算耗尽的兜底**：`metadata::scan` 返回 `Err(METADATA_LIMIT_REACHED)` 时，CLI 保留基础字段，输出 `exif.state = limit`、其余段 `absent` 并记警告；真实 I/O 错误仍算文件级错误。此路径未测试。
18. **table 列不稳定**，只用于人读；GPS 坐标默认出现在 table / JSON，`--redact gps` 两处同时隐藏；stderr 永不输出坐标。

## 3. 目录与关键文件

```text
image-bench/
├── Cargo.toml                     # workspace 0.1.0，rust-version 1.80
├── crates/
│   ├── bench-core/
│   │   ├── src/reader/            # bounded.rs, limits.rs
│   │   ├── src/detection/         # format.rs, magic.rs
│   │   ├── src/headers/           # 10 个格式解析器
│   │   ├── src/metadata/          # exif/gps/png_text/container_metadata/mod
│   │   ├── src/models/            # ★ envelope / identify / meta
│   │   └── src/errors.rs
│   └── cli/
│       ├── src/main.rs            # 参数、分发、信封、退出码
│       ├── src/args.rs            # clap 表面、失败时 format/command 推断
│       ├── src/paths.rs           # 绝对路径、正斜杠、排序、重解析点判定
│       ├── src/walk.rs            # 遍历、深度、max-files、截断
│       ├── src/commands.rs        # 打开 → 检测 → 头部 → 元数据 → 一致性
│       ├── src/timefmt.rs         # ISO 8601 UTC（无 chrono）
│       ├── src/table.rs           # table 输出
│       └── tests/cli.rs           # 25 个黑盒测试
├── docs/SPEC_V0.1.md              # 唯一实现依据
├── docs/PARSER_AUDIT.md
├── schema/envelope-v1.json        # 信封 schema（已用它校验一次）
├── scripts/check-versions.mjs
├── .github/workflows/ci.yml
├── TESTING.md                     # ★ 106 个测试记录
├── HANDOFF.md                     # 长期交接（已更新到 Phase 3）
└── README.md
```

CLI 依赖：`clap`、`serde`、`serde_json`、`image-bench-core`。
`bench-core` 正常依赖只有 `serde` + `thiserror`；`serde_json` 仅是 dev-dependency，不读环境变量、不读命令行、不写文件。

## 4. 验证记录

- `cargo test --workspace`：**106 passed / 0 failed**；`RUSTFLAGS="-D warnings"` 无 warning。
  - core 70：reader 8、detection 9、headers 14、errors 1、exif 13、gps 6、png_text 6、container 4、mod 3、models 6。
  - CLI 单元 11：paths 2、walk 4、timefmt 4、table 1。
  - CLI 黑盒 25：版本/帮助、无命令、未知参数、扩展名造假、空文件、截断签名、损坏头部、BMP meta、未知文件、EXIF 相机、损坏 EXIF、GPS 与脱敏、table 脱敏、max-files、max-depth、重复输入、输入级 partial、递归开关、符号链接（unix）、300 MiB 文件、PNG 文本、空目录、相对路径绝对化。
- 信封用 `python3 jsonschema` 按 `schema/envelope-v1.json` 校验通过（手工一次，未进 CI）。
- 手工冒烟：损坏头部、`--quiet` table、max-depth、300 MiB 稀疏文件、混合 partial 均符合预期；详见 `TESTING.md` §4。
- `cargo tree -e normal -p image-bench-core`：无 `clap`、无 `serde_json`。
- `node scripts/check-versions.mjs`：2 处声明一致 `0.1.0`。

**未验证：** Windows x64、宿主机 stable、MSRV 1.80、真实照片语料、长路径 / UNC / junction 实际行为、`FILE_CHANGED_DURING_READ` 自动化、无权限输入、fuzz、属性测试、`cargo audit`、release 构建。

## 5. 环境与坑（沙箱）

- 沙箱通常没有 cargo / rustc。本次复用 `/tmp/rustroot` 的 Rust 1.75.0；没有时按下面配方安装：

```bash
mkdir -p /tmp/rustpkg /tmp/rustroot
cd /tmp/rustpkg
apt-get download rustc cargo libstd-rust-dev libstd-rust-1.75 libssh2-1
for f in *.deb; do dpkg-deb -x "$f" /tmp/rustroot; done
export PATH=/tmp/rustroot/usr/bin:$PATH
export LD_LIBRARY_PATH=/tmp/rustroot/usr/lib/x86_64-linux-gnu:/tmp/rustroot/usr/lib/rustlib/x86_64-unknown-linux-gnu/lib
```

- 解包时 `tar: File exists / Cannot utime` 警告可忽略。
- 用独立 `CARGO_HOME`（例如 `/tmp/cargo-home3`），不要写 FUSE 上的 home。
- 临时副本配方（1.75 不认新版依赖；**只改副本**）：

```bash
cp -a /sessions/<session>/mnt/image-bench /tmp/bench-p3
cd /tmp/bench-p3 && rm -f Cargo.lock
sed -i 's|serde = { version = "1"|serde = { version = "=1.0.197"|' Cargo.toml
sed -i 's|serde_json = "1"|serde_json = "=1.0.114"|' Cargo.toml
sed -i 's|thiserror = "2"|thiserror = "=2.0.0"|' Cargo.toml
sed -i 's|clap = { version = "4"|clap = { version = "=4.4.18"|' Cargo.toml
RUSTFLAGS="-D warnings" cargo test --workspace
```

- 仓库声明保持 `thiserror = "2"`、`clap = "4"`、`serde = "1"`、`serde_json = "1"`。
- 同步源码进副本时，先 `rm -rf /tmp/bench-p3/crates` 再 `cp -a .../crates`，避免旧文件残留。
- 不要在沙箱里 `git init` / `git status`：FUSE 上容易留 `.git/index.lock`。交给宿主机。
- PowerShell 5.1：`$ErrorActionPreference="Stop"` 下原生命令 stderr 会抛 `NativeCommandError`；`Join-Path` 不认绝对子路径。
- 新记录用 `%USERPROFILE%` / `%LOCALAPPDATA%` / `%TEMP%`，不写死 `C:\Users\xheih`。

## 6. 下一步（按顺序）

**宿主机先做（Phase 3 验收）：**

1. `cd D:\Projects\MicroToolsLab\image-bench`
2. `cargo test --workspace`（预期 106）与 `RUSTFLAGS="-D warnings" cargo test --workspace`。
3. `cargo run -p image-bench-cli -- --version` → `image-bench 0.1.0`，exit 0。
4. 用真实照片跑 `identify` / `meta`，特别看 EXIF / GPS / 损坏段。
5. `cargo audit`；确认 `serde_json` 进入锁文件后的版本，并审计锁文件变化。
6. `git init -b main`、首次提交；建 GitHub `firehuzi/image-bench`（可先私有）；推送并跑 CI。

**Phase 4 — Agent Skill：**

- `skills/image-bench/SKILL.md` + `references/{cli,json-schema,security}.md` + 五个示例工作流。
- 第一步执行 `image-bench --version`；失败则明确报告未安装，不猜路径、不下载。
- 默认只报 GPS 存在性；批量报告用 `--redact gps`。

**Phase 5 — QA：**

- `scripts/make-fixtures`（PowerShell）、只读哈希证明、确定性（两次运行除 mtime/consistent 外逐字节相等）、并发修改、属性测试、两个 fuzz target、性能实测。
- 补 item JSON Schema，或由模型生成后校验。
- 修 PA-11（改前确认 headers 的 14 个测试仍过）；处理或删除 PA-3 的 `max_bmff_depth`。
- 补测 `FILE_CHANGED_DURING_READ` 与元数据预算兜底路径。

## 7. 已知问题 / 明确缺口

- Windows x64、stable、MSRV 1.80、junction / 长路径全部未验证；`is_reparse_point` 的 Windows 分支只编译未执行。
- 无 fuzz / 属性测试；无真实语料；「未 panic」仅为静态与现有用例结论。
- `FILE_CHANGED_DURING_READ` 实现存在但无自动测试。
- 无权限输入未测（沙箱高权限）。
- PA-11（TIFF 头部解析器超限时在 `cap*12` 读 `next`，真实位置是 `count*12`）未修；PA-3（`max_bmff_depth` 未使用）未清。
- `metadata::scan` 的 limit 兜底路径未测。
- `schema/` 只有信封 schema，item schema 缺。
- PNG / GIF 文本重复键折叠；`--max-files` 截断警告无 `path`；table 列不稳定。
- 仓库 `Cargo.lock` 未因 `serde_json` 刷新；未 git init / 未建 GitHub / CI 未运行 / 未打 release。

**任何未测试能力不得写成通过。**

## 8. 边界

- 不改 `image-viewer`。
- 不引入 `image` crate；不解码像素；不写文件。
- 不与 Image Viewer 共享代码，只共享契约。
- 不改已确认的 SPEC 语义；要改先改 SPEC 并写修订记录，再改代码。
- 不把「有代码 / 有骨架」写成「已验证」。

## 9. 新会话第一步

1. 读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`、`docs/PARSER_AUDIT.md`、本文件。
2. `ls` 看目录状态；若宿主机可用，先跑 `cargo test --workspace` 确认 106/106。
3. 从宿主机验收或 Phase 4 Skill 开始，不要重做 Phase 3。
