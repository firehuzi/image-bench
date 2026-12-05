# 会话交接 — Image Bench（Phase 5：夹具脚本 + PA-12）

**日期：** 2026-12-05
**项目：** `D:\Projects\MicroToolsLab\image-bench`（Micro Tools Lab / 刃研社）
**规格：** `docs/SPEC_V0.1.md`（r2，已确认，唯一实现依据）
**审计：** `docs/PARSER_AUDIT.md`
**状态：** Phase 0–4 完成；Phase 5 进行中；Phase 6（发布）未开始。功能提交 `0eacefe`，CI run #9 三 job 全绿。
**取代：** `HANDOFF_IMAGE_BENCH_2026-12-05_PHASE5.md`。长期状态仍以 `HANDOFF.md` 为准。

> 新会话先读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`、`docs/PARSER_AUDIT.md`，再读本文件。

---

## 0. 30 秒状态

- **PA-12 已修**：ORF（`IIRO`）与 RW2（`IIU\0`）的 TIFF magic 不是 42，原实现因此把这两种格式一律判 `damaged`、元数据 `header_damaged`，违背 SPEC §6.1。`headers/tiff.rs` 与 `metadata/exif.rs` 现接受 `0x4F52`（ORF 的 `RO`/`OR`）与 `0x0055`（RW2），新增 2 个单测。
- **夹具脚本已写**：`scripts/make-fixtures.ps1` 生成 52 个最小样本 + `manifest.tsv`；`scripts/verify-fixtures.ps1` 做 CLI 断言、可选 schema 校验、只读证明。
- **测试：Windows stable 115 passed，Linux MSRV 116 passed**（core 73、CLI 单元 18、黑盒 Windows 24 / Linux 25）；Windows `RUSTFLAGS="-D warnings"` 同样通过。CI run #9 三个 job 全绿。
- **两份 `.ps1` 已在 Windows PowerShell 5.1 下执行：** `make-fixtures.ps1` 生成 52 个文件、3,911 B 与 manifest；`verify-fixtures.ps1` 实际输出 **Checks 210 / Failures 0 / Skips 0**。
- 验证包含 envelope + identify/meta schema（jsonschema 4.26，Draft 2020-12）、两次 `identify` 逐字节相等，以及夹具 SHA-256 / 大小 / mtime 只读证明。
- 仍未验证：`cargo audit`、fuzz / 属性测试、真实并发修改、无权限输入、junction / 长路径 / UNC 实测、真实非 JPEG 语料、release 构建、Skill 宿主机实测。

## 1. 本会话做了什么

1. **设计夹具时发现 PA-12。** 用真实签名生成 ORF/RW2 最小样本后，`identify` 认格式正确但 `damaged = true`，`meta` 报 `header_damaged`。根因是 `headers/tiff.rs:40-47` 与 `metadata/exif.rs:140` 都硬性要求 magic = 42。
2. **按用户决定修复 PA-12**（不是改 SPEC，而是让实现符合 SPEC §6.1）：两处解析器接受 ORF/RW2 的 magic；新增 `headers::orf_and_rw2_accept_their_own_magic_word`、`metadata::exif::orf_and_rw2_magic_words_are_accepted`。修复后两种格式 `damaged = false`、`exif.state = parsed`。
3. **`scripts/make-fixtures.ps1`**：PowerShell 5.1 兼容，手写最小二进制。覆盖 15 种格式的合法头、EXIF/GPS（Make/Model/Lens/DateTimeOriginal/Orientation/Exposure/FNumber/ISO/FocalLength/ColorSpace/PixelDim + GPS 十进制度/海拔）、无 EXIF、损坏 EXIF、PNG eXIf+tEXt、PNG iCCP+XMP、WebP EXIF、TIFF EXIF、GIF 注释、扩展名造假（PNG 当 jpg / JPEG 当 png / WebP 当 gif / 无扩展名 / 双扩展名 / 大写）、空 / 2 字节 / 随机 / 4 字节 PNG 前缀 / 仅签名 / 越界 IHDR 长度 / 循环 IFD / 重复 ispe / 截断 GIF、中文名+空格、特殊字符、9 层深目录、约 240 字符长路径、10 个文件用于 `--max-files`。输出 `manifest.tsv`（相对路径、字节数、SHA-256、mtime）。
4. **`scripts/verify-fixtures.ps1`**：断言 valid / meta / spoofed / damaged 的格式、尺寸、`damaged`、警告码、退出码；`--redact gps` 的 JSON 与 table；`--max-files` / `--max-depth`；一个成功 + 一个 `DECODE_FAILED` 的 partial；两次运行逐字节相等；有 `python` + `jsonschema>=4` 时校验 envelope 与 item schema；最后重算夹具 SHA-256 / 大小 / mtime 证明只读。
5. **沙箱预验**：用等价 Python 生成同一组字节，Linux CLI 上 154 项断言全过；后由宿主 PowerShell 脚本扩展为 210 项检查并全部通过。
6. **文档同步**：`TESTING.md` §2.6、`docs/PARSER_AUDIT.md` PA-12 + §9、`HANDOFF.md`、`README.md`。

## 2. 已定决策（不要重开）

1. **PA-12 修实现，不改 SPEC。** ORF/RW2 的 magic 值由签名检测先确定格式，再进 TIFF 解析；接受这两组 magic 不会误伤普通 TIFF / CR2（仍要求 42）。
2. **夹具放 `target/fixtures`**（已被 `.gitignore` 的 `/target` 覆盖），不提交二进制。
3. **长路径目标约 240 字符**（低于 MAX_PATH 260）；如果仓库基础路径已经太长，脚本跳过并警告，不硬失败。
4. **schema 校验是可选项**：找不到带 `Draft202012Validator` 的 Python 就打印 SKIP，不算失败。
5. **两份 `.ps1` 用 UTF-8 BOM**；路径中的中文用 `[char]0x....` 构造，避免脚本编码影响逻辑。
6. **verify 的期望按 SPEC 写**：ORF/RW2 必须 `supported = true`、`exif.state = parsed`；不是按修复前的行为写。
7. **夹具暂不进 CI**。CI 集成（Windows runner 跑 PowerShell + 校验）留到下一步。
8. 前几轮决策继续有效：独立仓库、只做 `identify` + `meta`、自研 EXIF/TIFF、不引入 `image` crate、不解码像素、不写文件、MSRV 1.85、`schema_version = 1`。

## 3. 文件与工作区状态

**本会话改动（全部未提交）**

```text
crates/bench-core/src/headers/tiff.rs        # PA-12：接受 ORF/RW2 magic
crates/bench-core/src/headers/mod.rs         # 新增 orf/rw2 夹具构造与 1 个单测
crates/bench-core/src/metadata/exif.rs       # PA-12：同样接受 magic；1 个单测
scripts/make-fixtures.ps1                    # 新增
scripts/verify-fixtures.ps1                  # 新增
TESTING.md                                   # §2.6 + 计数更新
docs/PARSER_AUDIT.md                         # PA-12 行 + §9
HANDOFF.md                                   # 状态、目录、下一步
README.md                                    # 状态与开发命令
HANDOFF_IMAGE_BENCH_2026-12-05_PHASE5_FIXTURES.md  # 本文件
```

**本会话之前就存在的未提交项**

- `HANDOFF.md` 的 3 行状态修正（Linux 107→114、最新交接指针）。
- 未跟踪的 `HANDOFF_IMAGE_BENCH_2026-12-05_PHASE5.md`（上一份交接，保留作历史）。

**提交状态：** 功能提交 `0eacefe` 已推送；CI run #9 三个 job 全绿。后续文档确认提交完成后，HEAD 以 `git log -1` 为准。

## 4. 验证记录（2026-12-05）

**测试**

```text
Linux 沙箱（Rust 1.75 临时副本，PA-12 修复后）: 116 passed / 0 failed
  core 73（headers 16、metadata::exif 14）、CLI 单元 18、黑盒 25
Windows x64（Rust stable）: 115 passed / 0 failed
Linux MSRV 1.85: 116 passed / 0 failed
```

`RUSTFLAGS="-D warnings"` 在沙箱和 Windows 宿主机均通过。CI run #9 的 `rust`、`msrv`、`versions` 全绿。

**夹具与 CLI（沙箱，等价字节）**

- 15 个 valid：格式 / 尺寸 / `damaged` / `extension_matches` 全对；ORF/RW2 修复后 `damaged = false`。
- 8 个 meta：JPEG EXIF 全字段、GPS `31.2304 / 121.4737 / 12.3`、PNG eXIf + tEXt、WebP EXIF、TIFF EXIF（4032×3024）、GIF 注释、iCCP 21 B、XMP 12 B、损坏 EXIF → `corrupt` + `METADATA_PARSE_FAILED`。
- 6 个 spoofed、9 个 damaged、路径 / `--max-files` / `--max-depth` / 混合 partial 全部符合。
- Windows PowerShell 5.1 实际执行 `verify-fixtures.ps1`：**210 项检查、0 失败、0 跳过**；`identify` / `meta` 全量 schema 通过；两次 `identify` 输出逐字节相等；夹具 SHA-256 / 大小 / mtime 未变。

**关键哈希（PS 输出应与这些一致；长路径文件名除外）**

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `valid/sample.png` | 45 | `f8dcd1afc667bb63b2a0cc65c9078bdeaa891f6a98ebe6e2cb67e476a8647e94` |
| `valid/sample.webp` | 26 | `28b2280861bae480d2c83b56833033d453791f1a94095d3766f75774b10292d9` |
| `valid/sample.tif` | 38 | `cc405c4706b694875aea3406dbd1496b42a73349b29c38fa2128b1a85dcfb57e` |
| `meta/jpeg_exif_gps.jpg` | 485 | `2c156591eed71022ac64aa3ce712cdf91d73b1ba0599880a285b75df8fe5570d` |
| `meta/tiff_exif.tif` | 452 | `772838cb59999688adcc9f8d9286560b98276cf6c6b8a4fd555de0279c6cdd52` |
| `meta/png_exif_text.png` | 542 | `7706444506051e290e76941bd91f571c6e68f3cace8bfa2c6a66021f58bb9df5` |
| `damaged/cyclic_ifd.tif` | 38 | `504a372a1e9e934c4dad6ba30c8ab3c25075bc2b2e02ee3e656469a9f1f492ab` |
| `damaged/multiple_ispe.avif` | 92 | `8d2401e56e0f3cc9efe274d7fa71d2bf63bd44d0cf1213f3b64b7afdb57c5e3d` |

如果宿主机 manifest 的哈希与表中不一致，说明 PowerShell 生成的字节有偏差，先查 `BinaryWriter.Write([byte])` 的重载、字节数组字面量是否有 >255 的数值、以及 `New-WebpChunk` / `New-PngChunk` 的 padding。

**未验证**

- 两份 `.ps1` 在 PowerShell 5.1 下的实际执行（最大的未验证项）。
- Windows 115 / Linux MSRV 116、CI run。
- 真实 ORF/RW2 文件、其它非 JPEG 真实语料。
- `cargo audit`、fuzz、属性测试、真实并发修改、无权限输入、junction / 长路径 / UNC、release 构建、Skill 宿主机实测。

## 5. 新会话第一步（按顺序）

1. 读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`（§2.6）、`docs/PARSER_AUDIT.md`（PA-12 / §9）、本文件。
2. 宿主机确认 `cargo test --workspace`：预期 **115 passed**；`--version` = `image-bench 0.1.0`。
3. 宿主机跑夹具与校验：

   ```powershell
   cd D:\Projects\MicroToolsLab\image-bench
   cargo build --workspace
   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-fixtures.ps1
   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\verify-fixtures.ps1
   ```

   预期：生成 52 个文件 + `manifest.tsv`；verify 报 `Failures: 0`。若 schema 被 SKIP，确认 `python -c "from jsonschema import Draft202012Validator"` 可用；否则 `pip install "jsonschema>=4"`。
4. 用上表核对 manifest 中的关键哈希；不一致先修 PS 生成器，不要改期望值。
5. 提交并推 CI；确认 Windows 115、Linux MSRV 116、versions OK。把 run 链接写进 `TESTING.md` §2.3 与 `HANDOFF.md`。
6. 继续 Phase 5：`cargo audit`（宿主机）、Skill 宿主机实测 + `verify-skill.ps1`、真实并发修改用例、属性测试、两个 fuzz target、性能实测、无权限 / junction / UNC 实测。
7. Phase 6 发布：0.1.0、静态 CRT、`dumpbin`、SHA256SUMS、Skill ZIP、Release、干净环境冒烟。

## 6. 环境与坑

- **沙箱没有 PowerShell 和宿主机 cargo。** Rust 1.75 工具链在 `/tmp/rustroot`；`CARGO_HOME` 不要用旧的共享目录。
- **本次发现 `/tmp` 持久化且旧目录归 `nobody`**：`/tmp/bench-p5`、`/tmp/cargo-home3` 等可能可读不可写。需要新建自己的工作目录并复制缓存：

  ```bash
  export WORK=/tmp/fx-$UID
  rm -rf "$WORK"; mkdir -p "$WORK"
  cp -a <mount>/image-bench "$WORK/image-bench"
  cd "$WORK/image-bench" && rm -rf .git target Cargo.lock
  sed -i 's|serde = { version = "1"|serde = { version = "=1.0.197"|' Cargo.toml
  sed -i 's|serde_json = "1"|serde_json = "=1.0.114"|' Cargo.toml
  sed -i 's|thiserror = "2"|thiserror = "=2.0.0"|' Cargo.toml
  sed -i 's|clap = { version = "4"|clap = { version = "=4.4.18"|' Cargo.toml
  sed -i 's|rust-version = "1.85"|rust-version = "1.75"|' Cargo.toml
  cp -a /tmp/cargo-home3 "$WORK/cargo-home" 2>/dev/null || mkdir -p "$WORK/cargo-home"
  chmod -R u+w "$WORK/cargo-home"
  export PATH=/tmp/rustroot/usr/bin:$PATH
  export LD_LIBRARY_PATH=/tmp/rustroot/usr/lib/x86_64-linux-gnu:/tmp/rustroot/usr/lib/rustlib/x86_64-unknown-linux-gnu/lib
  export CARGO_HOME="$WORK/cargo-home"
  RUSTFLAGS="-D warnings" cargo test --workspace --offline
  ```

  如果没有可复制的 cargo 缓存，去掉 `--offline`，让 cargo 联网取依赖（本会话的沙箱可以联网装 pip / npm 包）。

- **不要在 FUSE 挂载上跑 `git init` / `git status`**；只读 `.git/refs`、`.git/logs/HEAD` 可以。
- **PowerShell 脚本检查**：沙箱可 `pip install tree-sitter tree-sitter-powershell`，再用 tree-sitter 解析 `scripts/*.ps1` 查语法；这只证明语法，不证明运行。
- **PS 5.1 坑**：`Join-Path` 不认绝对子路径；`$ErrorActionPreference="Stop"` 下原生命令 stderr 抛 `NativeCommandError`；脚本含非 ASCII 时用 UTF-8 BOM；`BinaryWriter.Write` 对 `[byte]` / `byte[]` 要显式转换；字节数组字面量里不能出现 >255 的数值（本次曾把 350 直接写进 `[byte[]]`，已改为 `0x5E, 0x01`）。
- **OneDrive 按需物化**：首次读取可能报 `os error 389`，是瞬时错误，不要判损坏。
- **沙箱前端检查能力**：tsc 可跑；vite / vitest 因 win32 二进制不行；cargo 未预装，可 apt 解包 1.75。

## 7. 边界

- 不改 `image-viewer`。
- 不引入 `image` crate；不解码像素；不写文件。
- 不与 Image Viewer 共享代码，只共享契约。
- 不改已确认的 SPEC 语义；要改先改 SPEC 并写修订记录，再改代码。
- 不把「有代码 / 有骨架 / 跑过一次」写成「已验证」；未测试项明确标未测试。
