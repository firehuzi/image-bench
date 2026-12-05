# 会话交接 — Image Bench（Phase 2 核心完成）

**日期：** 2026-12-05
**项目：** `D:\Projects\MicroToolsLab\image-bench`（Micro Tools Lab / 刃研社）
**规格：** `docs/SPEC_V0.1.md`（r2，已确认，唯一实现依据）
**审计：** `docs/PARSER_AUDIT.md`（已写，含 Phase 2 实现核对 §7）
**状态：** Phase 0 / 1 / 2 核心完成；**Phase 3（CLI）未开始**；仓库仍未 git init、未建 GitHub、CI 未运行。

> 这是会话交接，不是仓库长期文档。新会话先读仓库里的 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`、`docs/PARSER_AUDIT.md`，再读本文件。

---

## 0. 30 秒状态

- 核心全部实现：`reader`、`detection`、`headers`、`metadata`。
- **64 个单测通过**（`cargo test -p image-bench-core`），`RUSTFLAGS="-D warnings"` 下无 warning。
- **CLI 仍未接线**：`identify` / `meta` 是命令表面，运行时打印提示并 `exit 2`。
- `models/` 仍为空（Phase 3）；JSON 信封、遍历、排序、截断、table、`--redact gps` 都没做。
- PARSER_AUDIT 结论：自研 EXIF / TIFF 解析器放行，R1–R13 已在实现中核对；fuzz、真实语料、Windows / stable / `cargo audit` 仍未验证。
- Image Viewer 停在 v1.1.0，本工具不改它。

## 1. 本次会话做了什么

1. 写 `docs/PARSER_AUDIT.md`：回答 SPEC §10.2 六条，列出 PA-1 至 PA-11 与 Phase 2 强制约束 R1–R13；实现完成后补 §7 核对表。
2. 实现 `bench-core::metadata`：
   - `exif.rs`：自研 TIFF IFD，IFD0 → ExifIFD → GPS IFD，visited 集，只取 SPEC §9.6 / §9.7 字段。
   - `gps.rs`：十进制度、南纬西经为负、海拔正负；不做逆地理编码。
   - `png_text.rs`：`tEXt` / `iTXt`、`eXIf` 位置、`iCCP` 存在性、XMP 关键字。
   - `container_metadata.rs`：JPEG APP1/APP2/APP13、GIF Comment、WebP EXIF/ICCP/XMP。
   - `mod.rs`：逐段状态、警告码、`MetadataScan` 入口。
3. 更新 `TESTING.md`、`HANDOFF.md`、`README.md` 的状态与测试记录。
4. 在沙箱临时副本跑通核心 64 个单测与 workspace 构建。

## 2. 已定决策（不要重开）

**上一轮已定，继续有效：**

1. 独立仓库、独立版本，不并入 `image-viewer`；不共享 crate，只对齐契约。
2. V0.1 只做 `identify` + `meta`，形态只做 CLI + Agent Skill，不做桌面。
3. V0.2 再加 `strip` + `favicon`。
4. 不引入 `image` crate，不解码像素，不写任何文件；EXIF / TIFF IFD 自研。
5. SPEC §20 六条：SVG 只识别；NEF/ARW/DNG 报 `tiff`；元数据只出常用字段；自研解析器；`schema_version = 1`；重复输入保留。
6. ISO BMFF 只认已知图片品牌，V0.1 取第一个 `ispe`，不解析 `pitm` / `ipma`。

**本次新增，不要重开：**

7. EXIF 只走三层，不跟 IFD0 的 `next` 页链，**不读 `next` 指针**；因此 PA-11 的截断偏移错误不进入元数据层。
8. 压缩 `iTXt` 不 inflate：跳过条目、`text.state = "partial"`、记 `METADATA_PARSE_FAILED`；`zTXt` 完全不碰。
9. GPS 缺半球参考时判 `corrupt`，**不猜正负**；只有经纬度都成立才 `parsed`。
10. IPTC 通过 8BIM 资源 id `0x0404` 定位，不是「见到 Photoshop APP13 就算存在」。
11. ICC 字节数不含 14 字节 `ICC_PROFILE` 头；XMP 字节数不含 29 字节命名空间；IPTC 报 8BIM 资源大小。
12. `redacted` 只能由 CLI 产生；`bench-core` 永远返回原始坐标，不读环境变量、不读命令行。
13. 元数据层不引入 serde：`metadata` 给普通结构体，JSON 形状由 Phase 3 的 `models/` 决定。
14. `Presence::limit` / `SegmentState::Limit` 已建模但当前不会产生——因为只读容器头、不读内容，字节数总能报出来。

## 3. 目录与关键文件

```text
image-bench/
├── Cargo.toml                     # workspace 0.1.0，rust-version 1.80
├── crates/
│   ├── bench-core/
│   │   ├── src/reader/            # bounded.rs, limits.rs
│   │   ├── src/detection/         # format.rs, magic.rs
│   │   ├── src/headers/           # jpeg/png/gif/webp/tiff/bmp/ico/iso_bmff/psd/svg
│   │   ├── src/metadata/          # ★ 本次实现：exif/gps/png_text/container_metadata/mod
│   │   ├── src/models/            # 空，Phase 3
│   │   └── src/errors.rs
│   └── cli/src/main.rs            # 命令表面，未接线
├── docs/SPEC_V0.1.md              # 唯一实现依据
├── docs/PARSER_AUDIT.md           # ★ 审计 + Phase 2 核对
├── schema/envelope-v1.json        # 信封 JSON Schema 骨架
├── scripts/check-versions.mjs
├── .github/workflows/ci.yml
├── TESTING.md                     # ★ 64 个测试记录
├── HANDOFF.md                     # 长期交接（已更新到 Phase 2）
└── README.md                      # 状态已更新
```

### 元数据入口（Phase 3 直接用）

```rust
use image_bench_core::metadata;

let scan = metadata::scan(format, &mut reader)?; // Result<MetadataScan, BenchError>
// scan.supported / reason
// scan.exif: ExifSegment { state, data: ExifData, limit_hit, parse_failed }
// scan.gps:  GpsSegment  { state, latitude, longitude, altitude_m, ... }
// scan.icc / xmp / iptc: Presence { state, bytes }
// scan.text: TextSegment { state, entries: Vec<TextEntry>, ... }
// scan.warnings: Vec<MetaWarning { code }>   // PARSE_FAILED / LIMIT_REACHED
```

`metadata::scan` 只有真实 I/O 错误才返回 `Err`；损坏 / 缺失 / 触限都通过状态与警告表达。`redacted` 需要 CLI 在拿到 `GpsSegment` 后自行替换。

## 4. 验证记录

- `cargo test -p image-bench-core`：**64 passed / 0 failed**；`RUSTFLAGS="-D warnings"` 无 warning。
- 分布：reader 8、detection 9、headers 14、errors 1、exif 13、gps 6、png_text 6、container 4、mod 3。
- `cargo test --workspace`（副本把 `clap` 钉 `4.4.18`）：CLI 0 测试，核心 64 通过。
- `cargo run -p image-bench-cli -- --version` → `image-bench 0.1.0`，exit 0。
- `node scripts/check-versions.mjs` → 2 处声明一致 `0.1.0`。
- 仓库声明与锁文件未改：`thiserror = "2"`（锁 2.0.21）、`clap = "4"`（锁 4.6.10）；pin 只在临时副本。

**未验证：** Windows x64、宿主机 stable、MSRV 1.80、真实照片语料、长路径、重解析点、fuzz、CLI 实际行为、`cargo audit`。

## 5. 环境与坑（沙箱）

- 新会话沙箱仍大概率没有 cargo / rustc。两条路：宿主跑 `cargo test`，或按下面配方临时装 1.75。配方实测可用：

```bash
mkdir -p /tmp/rustpkg /tmp/rustroot
cd /tmp/rustpkg
apt-get download rustc cargo libstd-rust-dev libstd-rust-1.75 libssh2-1
for f in *.deb; do dpkg-deb -x "$f" /tmp/rustroot; done
export PATH=/tmp/rustroot/usr/bin:$PATH
export LD_LIBRARY_PATH=/tmp/rustroot/usr/lib/x86_64-linux-gnu:/tmp/rustroot/usr/lib/rustlib/x86_64-unknown-linux-gnu/lib
rustc --version   # 1.75.0
```

- 解包时会出现大量 `tar: File exists / Cannot utime` 警告，**可以忽略**，rustc / cargo 仍可用。
- 用独立的 `CARGO_HOME`（例如 `/tmp/cargo-home2`），不要写 FUSE 上的 home。
- 临时副本：

```bash
cp -a /sessions/<session>/mnt/image-bench /tmp/bench-p2
cd /tmp/bench-p2
sed -i 's|thiserror = "2"|thiserror = "=2.0.0"|' Cargo.toml
cargo update -p thiserror --precise 2.0.0
# 只在需要 --workspace 时再钉 clap
sed -i 's|clap = { version = "4"|clap = { version = "=4.4.18"|' Cargo.toml
cargo update -p clap --precise 4.4.18
cargo test --workspace
```

- 旧的 `/tmp/bench-check` 目录可能删不掉（`Operation not permitted`）；换新目录名，不要纠缠。
- 不要在沙箱里跑 `git init` / `git status`：FUSE 上容易留 `.git/index.lock`。交给宿主机。
- PowerShell 5.1：`$ErrorActionPreference="Stop"` 下原生命令 stderr 会抛 `NativeCommandError`；`Join-Path` 不认绝对子路径。
- 新记录用 `%USERPROFILE%` / `%LOCALAPPDATA%` / `%TEMP%`，不写死 `C:\Users\xheih`。

## 6. 下一步（Phase 3，按顺序）

1. **`models/`**：按 `schema/envelope-v1.json` 写 serde 结构；信封含 `schema_version: 1`、`status`、`command`、`data`、`errors`、`warnings`；路径为正斜杠绝对路径。
2. **CLI 接线**：`std::fs::metadata` → 打开文件 → `BoundedReader::new(file, len, limits)` → `detection::detect`（前缀建议 4 KiB）→ `headers::parse_header` → `metadata::scan`。
3. **信封与退出码**：成功 0、参数错误 1、全失败 2、部分成功 3；参数错误也输出 JSON 信封（`INVALID_ARGUMENT`）；`--help` / `--version` 文本、exit 0。
4. **遍历**：`lstat` 跳重解析点（`LINK_SKIPPED`）；排序按「Unicode 小写后字节序，再按原始字节序」；`--max-files` 默认 10000 / 硬 100000，`--max-depth` 默认 8 / 硬 64；重复输入保留；截断置 `truncated = true` 并记 `SCAN_TRUNCATED`。
5. **一致性**：读取前后 `stat` 比较 `size_bytes` 与 `mtime`；不一致置 `consistent = false` 并记 `FILE_CHANGED_DURING_READ`，采用读取前的值。
6. **table 与脱敏**：`--redact gps` 把 `gps.state` 改为 `redacted` 并移除坐标，JSON 与 table 同时生效；stderr 永不输出坐标。
7. **错误映射**：`Detection::IncompleteSignature` → `DECODE_FAILED`；`damaged` → `HEADER_PARSE_FAILED`；`limit_hit` → `METADATA_LIMIT_REACHED`；`format_metadata_not_implemented` 不记警告。
8. **测试**：CLI 黑盒（成功 / partial / error / 退出码）、stdout 纯净、确定性、只读哈希、截断集合可预测。

## 7. 已知问题 / 明确缺口

- **PA-11（头部解析器）未修**：TIFF 条目数超过 `max_ifd_entries` 时，`headers/tiff.rs` 在 `cap*12` 处读 `next` 指针，真实位置是 `count*12`。Phase 2 不读 `next`，所以元数据层不受影响；是否回头修头部解析器由 Phase 3 / QA 决定，改前要确认 `headers` 的 14 个测试仍过。
- **PA-3 未处理**：`Limits::max_bmff_depth` 声明但未被使用；深度由固定三层结构保证。
- **`serde_json`** 在 workspace 依赖里声明但无人引用，锁文件里没有它；Phase 3 接线后会进入锁文件，届时重新审计版本。
- 无 fuzz / 属性测试（Phase 5）；无真实图片语料。
- CLI 未接线；`identify` / `meta` 仍 `exit 2`。
- 未 git init、未建 GitHub、CI 未运行。

**任何未测试能力不得写成通过。**

## 8. 边界

- 不改 `image-viewer`。
- 不引入 `image` crate；不解码像素；不写文件。
- 不与 Image Viewer 共享代码，只共享契约。
- 不改已确认的 SPEC 语义；若要改，先改 SPEC 并写修订记录，再改代码。
- 不把「有 target / 有骨架」写成「已验证」。

## 9. 新会话第一步

1. 读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`、`docs/PARSER_AUDIT.md`、本文件。
2. `ls` 看目录状态；若宿主机可用，先跑 `cargo test --workspace` 确认 64/64。
3. 从 Phase 3 的 `models/` + CLI 接线开始，不要重做 Phase 2。
