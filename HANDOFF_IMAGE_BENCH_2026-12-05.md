# 会话交接 — Image Bench（Phase 1 完成）

**日期：** 2026-12-05
**项目：** `D:\Projects\MicroToolsLab\image-bench`（Micro Tools Lab / 刃研社）
**规格：** `docs/SPEC_V0.1.md`（r2，已确认，唯一实现依据）
**状态：** Phase 0 + Phase 1 完成；Phase 2 未开始；仓库尚未 git init、尚未建 GitHub 仓库、CI 未运行。

> 这是会话交接，不是仓库长期文档。新会话先读仓库里的 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`，再读本文件。

---

## 0. 30 秒状态

- 核心已实现：`reader`（BoundedReader + limits）、`detection`（17 种格式）、`headers`（JPEG / PNG / GIF / WebP / TIFF 家族 / BMP / ICO / AVIF 家族 / PSD；SVG 与 RAF 空头）。
- **32 个单测通过**，`cargo test --workspace`，无编译警告。分布：reader 8、detection 9、headers 14、errors 1。
- **CLI 仍未接线**：`identify` / `meta` 只有命令表面，运行时打印提示并 `exit 2`。
- **`meta` 元数据未实现**（Phase 2）；JSON 信封、遍历排序、`--format` 等也没做（Phase 3）。
- Image Viewer 停在 v1.1.0，已搁置；本工具不改它。

## 1. 已定决策（不要重开）

1. 独立仓库、独立版本，不并入 `image-viewer`。
2. 不与 Image Viewer 共享 crate，只对齐契约（JSON 信封、错误码、退出码、`--version/--help/--quiet/--verbose`、只读默认）。
3. V0.1 只做 `identify` + `meta`，形态只做 CLI + Agent Skill，不做桌面。
4. V0.2 再加 `strip` + `favicon`。
5. 不引入 `image` crate，不解码像素，不写任何文件；EXIF / TIFF IFD 优先自研最小解析器。
6. SPEC §20 六条已确认：SVG 只识别；NEF/ARW/DNG 报 `tiff`；元数据只出常用字段；自研解析器；信封加 `schema_version = 1`；重复输入保留重复项。
7. ISO BMFF：只认已知图片品牌，MP4 等不报 HEIF；V0.1 不解析 `pitm` / `ipma`，取第一个 `ispe`。

## 2. 目录与关键文件

```text
image-bench/
├── Cargo.toml                 # workspace，版本 0.1.0
├── crates/
│   ├── bench-core/
│   │   ├── src/reader/        # bounded.rs, limits.rs
│   │   ├── src/detection/     # format.rs, magic.rs
│   │   ├── src/headers/       # jpeg/png/gif/webp/tiff/bmp/ico/iso_bmff/psd/svg
│   │   ├── src/metadata/      # 空，Phase 2
│   │   ├── src/models/        # 空，Phase 3
│   │   └── src/errors.rs
│   └── cli/src/main.rs        # 命令表面，未接线
├── docs/SPEC_V0.1.md          # 唯一实现依据
├── schema/envelope-v1.json    # 信封 JSON Schema 骨架
├── scripts/check-versions.mjs
├── .github/workflows/ci.yml   # rust + versions 两个 job
├── TESTING.md                 # Phase 1 测试记录与缺口
├── HANDOFF.md                 # 长期交接
└── tool.json / LICENSE / README.md
```

## 3. 验证记录

- `cargo test --workspace`：32 passed / 0 failed；无 warning。
- `node scripts/check-versions.mjs`：`Cargo.toml` 与 `tool.json` 一致 `0.1.0`，两个 crate 均为 `version.workspace = true`。
- 三个 `Cargo.toml`（tomli）、`tool.json` 与 schema（JSON）、`ci.yml`（PyYAML）均可解析。
- Rust 文件用 tree-sitter 解析无 ERROR。
- 仓库内无绝对用户路径（`C:\Users\xheih` / `xheih`）。

**环境说明（重要）：** 沙箱没有 cargo / rustc。本次用 apt 下载并解包 Rust 1.75 到 `/tmp/rustroot`，在 `/tmp/bench-check` 副本里运行测试。副本把 `clap` 钉在 `4.4.18`、`thiserror` 钉在 `2.0.0`，只为适配 1.75；**仓库声明仍是 `clap = "4"`、`thiserror = "2"`，不要把这组 pin 写进仓库**。

**未验证：** Windows x64、宿主机 stable 工具链、真实图片语料、长路径、重解析点、fuzz、CLI 实际行为、CI。

## 4. 未做 / 明确缺口

- `identify` / `meta` 的 CLI 接线、JSON 信封、参数错误信封、遍历 / 排序 / 截断、table 输出：Phase 3。
- EXIF / GPS / PNG 文本 / GIF 注释 / ICC、XMP、IPTC 存在性：Phase 2。
- `PARSER_AUDIT.md`：Phase 2 动工前必须写。
- fuzz target、属性测试、真实夹具脚本：Phase 5。
- `strip` / `favicon` / 桌面：V0.2 / 之后。
- git init、GitHub 仓库、CI 运行：宿主机待做。

**任何未测试能力不得写成通过。**

## 5. 下一步（Phase 2）

建议顺序：

1. 写 `docs/PARSER_AUDIT.md`，回答 SPEC §10.2 六条：是否只走 BoundedReader、是否有未校验分配、IFD/box/chunk 环检测与深度、panic 路径、依赖版本、fuzz 覆盖。
2. 在 `metadata/exif.rs` 实现最小 TIFF IFD 解析：字节序、IFD0、ExifIFD、GPS IFD；只取 SPEC §9.6 的字段（Make、Model、Lens、DateTimeOriginal、Orientation、ExposureTime、FNumber、ISO、FocalLength、Software、PixelXDimension/Y、ColorSpace）。
3. `metadata/gps.rs`：十进制度数、正负、海拔；不做逆地理编码。
4. `metadata/png_text.rs`：`tEXt` / `iTXt`，最多 64 条、每条 4 KiB。
5. `metadata/container_metadata.rs`：GIF Comment、ICC / XMP / IPTC 存在性与字节数。
6. 逐段状态：`parsed` / `partial` / `absent` / `corrupt` / `present` / `limit` / `redacted`。
7. 测试：损坏 EXIF、循环 IFD、超限条目、GPS 正负、`--redact` 的语义（redact 在 CLI 层，元数据层给原始值）。
8. 跑 `cargo test`；在 TESTING.md 记录。

## 6. 环境与坑

- 新会话沙箱大概率仍没有 cargo。两条路：让用户在 Windows 宿主机跑 `cargo test`，或按下面配方在沙箱临时装 1.75。
- 沙箱装 Rust 1.75 的配方（来源是 Ubuntu jammy 包，不需要 root）：

```bash
mkdir -p /tmp/rustpkg /tmp/rustroot
cd /tmp/rustpkg
apt-get download rustc cargo libstd-rust-dev libstd-rust-1.75 libssh2-1
for f in *.deb; do dpkg-deb -x "$f" /tmp/rustroot; done
export PATH=/tmp/rustroot/usr/bin:$PATH
export LD_LIBRARY_PATH=/tmp/rustroot/usr/lib/x86_64-linux-gnu:/tmp/rustroot/usr/lib/rustlib/x86_64-unknown-linux-gnu/lib
rustc --version   # 1.75.0
```

- 1.75 需要把依赖钉旧：临时副本里 `clap = "=4.4.18"`、`thiserror = "=2.0.0"`；最新 `clap_lex` 用 `edition2024`，最新 `thiserror-impl` 用 1.77 才稳定的 `last_chunk`。
- 不要在沙箱里跑 `git init` / `git status`：FUSE 上容易留 `.git/index.lock`，删除还要 `allow_cowork_file_delete`。交给宿主机。
- PowerShell 5.1：`$ErrorActionPreference="Stop"` 下原生命令 stderr 会抛 `NativeCommandError`；`Join-Path` 不认绝对子路径。
- 新记录用 `%USERPROFILE%` / `%LOCALAPPDATA%` / `%TEMP%`，不写死 `C:\Users\xheih`。

## 7. 边界

- 不改 `image-viewer`。
- 不引入 `image` crate；不解码像素；不写文件。
- 不与 Image Viewer 共享代码，只共享契约。
- 不改已确认的 SPEC 语义；若要改，先改 SPEC 并写修订记录，再改代码。
- 不把“有 target / 有骨架”写成“已验证”。

## 8. 新会话第一步

1. 读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`、本文件。
2. 看目录状态：`ls`、`git status`（若已有仓库）。
3. 若宿主机可用，先跑 `cargo test --workspace` 确认 32/32。
4. 从 Phase 2 的 `PARSER_AUDIT.md` 开始，不要先动 CLI。
