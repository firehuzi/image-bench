# Image Bench — 解析器安全审计

**审计对象：** `bench-core` 的格式嗅探、头部解析器（Phase 1，已实现），以及 Phase 2 将实现的元数据解析器（设计约束）
**审计依据：** `docs/SPEC_V0.1.md` §10.1、§10.2、§10.3、§13.4
**审计日期：** 2026-12-05
**审计方式：** 逐文件静态审查（commit 工作区状态），不运行代码
**审计结论：** 自研最小 EXIF / TIFF IFD 解析器**放行**，前提是 Phase 2 实现满足 §4 的强制约束；不引入任何第三方 EXIF / 图像解析库。

> 本文是 Phase 2 的开工闸门。SPEC §20.4 规定：只有完成本审计并满足 §10.2 六条，才允许自研解析器进入实现；引入第三方库的门槛相同。本审计只覆盖解析路径，不覆盖 Phase 3 的 CLI、遍历与文件打开逻辑。

---

## 0. 六条结论摘要

| # | SPEC §10.2 问题 | 结论 | 等级 |
| --- | --- | --- | --- |
| 1 | 是否只通过 `BoundedReader` 读取，有无绕过路径 | 是。所有头部解析器签名持 `&mut BoundedReader`；`bench-core` 内无 `File::open`、无 `std::fs`、无网络。ISO BMFF 例外地解析一个由 `read_prefix` 产出的有界切片，见 PA-2 | 通过（有备注） |
| 2 | 是否存在按未校验长度分配 | 否。`read_at` 在三次边界检查后才 `vec![0; len]`；两处 `Vec::with_capacity` 的上限均来自 `Limits` 而非文件声明值 | 通过 |
| 3 | IFD / box / chunk 链的环检测与深度上限 | PNG / GIF / WebP / ISO BMFF 链单调前进且有计数上限；**TIFF IFD 链没有按偏移去重**，仅靠 64 页上限兜底。Phase 2 的嵌套 IFD 必须自带 visited 集与深度上限（PA-1） | **有条件通过** |
| 4 | 可 panic 的路径 | 未发现非测试代码中的 `unwrap` / `expect` / `panic!` / 索引越界；UTF-8 与 UTF-16 均用 lossy 转换；未使用 `unsafe`。缺少 fuzz / 属性测试，因此是「未发现」而非「已证明」 | 有条件通过 |
| 5 | 依赖版本是否锁定、有无已知公告 | `Cargo.lock` 存在，版本确定；无 EXIF / `image` 类依赖。宿主机 cargo-audit 0.23.0：32 依赖、1,617 公告、0 vulnerabilities / 0 warnings | 通过 |
| 6 | fuzz target 是否覆盖解析入口 | 无。`fuzz/` 目录不存在，属性测试未写。属 Phase 5 交付物 | 未覆盖（已知缺口） |

---

## 1. 范围、方法与局限

**覆盖的文件**

| 文件 | 审查内容 |
| --- | --- |
| `reader/bounded.rs` | 读取、预算、边界、分配 |
| `reader/limits.rs` | 默认值与硬上限、钳制 |
| `detection/magic.rs`、`detection/format.rs` | 纯字节判定、索引范围 |
| `headers/*.rs`（jpeg / png / gif / webp / tiff / bmp / ico / iso_bmff / psd / svg） | 段 / chunk / box / IFD 循环与索引 |
| `headers/mod.rs` | 分发、字节序辅助函数 |
| `errors.rs` | 错误构造，无解析逻辑 |
| `metadata/mod.rs` | 空模块（Phase 2） |
| `crates/cli/src/main.rs` | 确认 CLI 未接解析、无文件访问 |
| `Cargo.toml`、`crates/*/Cargo.toml`、`Cargo.lock` | 依赖面 |

**方法**

- 按「不可信输入 → 偏移 / 长度 / 计数 → 读取 → 索引 / 算术 → 输出」逐环节核对边界。
- 对每个循环确认三件事：迭代变量是否严格前进、是否有计数上限、上限是否来自 `Limits` 而不是文件声明值。
- 对每个切片确认：长度是否在切片前由 `read_at` / 显式检查保证。

**局限（必须如实记录）**

1. 本次审计**没有运行** `cargo test`。沙箱无 cargo / rustc；Phase 1 记录为 32/32 通过（见 `TESTING.md`），本次未复跑。
2. 未在 Windows x64、宿主机 stable 工具链、真实图片语料上验证。
3. 静态审查不能替代 fuzz；「未发现 panic 路径」不等于「不存在 panic 路径」。
4. 本审计描述的是**当前工作区**代码，不包含尚未写的 Phase 2 解析器；对它们只能给约束，不能给结论。

---

## 2. 六条逐项

### 2.1 是否只通过 BoundedReader 读取

- `bench-core` 全仓库没有 `std::fs`、`File::open`、`Seek` 之外的 I/O；所有解析器入口是 `parse<R: Read + Seek>(reader: &mut BoundedReader<R>)`（`headers/jpeg.rs:9`、`png.rs:11`、`gif.rs:9`、`webp.rs:9`、`tiff.rs:22`、`bmp.rs:9`、`ico.rs:9`、`psd.rs:9`、`svg.rs:9`）。
- 唯一不持 `BoundedReader` 的解析器是 `headers/iso_bmff.rs:10`：它接收 `&[u8]`，但该切片由 `headers/mod.rs:96` 的 `reader.read_prefix(max_bmff_prefix)` 产出，长度受 `max_bmff_prefix`（默认 2 MiB、硬上限 2 MiB）与总预算约束。**没有绕过文件读取**，但它是唯一「在 BoundedReader 之外做偏移算术」的路径，记 PA-2。
- `detection/magic.rs` 是纯函数，接收调用方给的 prefix，不读文件。Phase 3 接线时必须同样经由 `BoundedReader::read_prefix` 取前缀（建议 4 KiB，SVG 判定所需）。
- `BoundedReader::read_at`（`reader/bounded.rs:62-92`）的检查顺序：零长特判 → `checked_add` 防溢出 → 不越过 `file_len` → 不超过 `max_read_chunk` → 不超过总预算 → 才 seek / 分配 / `read_exact`。顺序正确，先校验后分配。
- `read_prefix`（`reader/bounded.rs:95-109`）按 chunk 循环，累计量仍受 `read_at` 的预算约束；即使调用方传 `usize::MAX`，最坏在总预算处失败，内存不会超过预算。

**结论：通过。** 唯一备注是 ISO BMFF 的切片内算术，见 §3 PA-2。

### 2.2 按未校验长度分配

- `read_at` 的 `vec![0u8; len]`（`bounded.rs:86`）在 §2.1 列出的全部检查之后执行，`len ≤ max_read_chunk ≤ 4 MiB`。
- `read_prefix` 的 `out.extend_from_slice` 逐块增长，总量受 16 MiB 默认预算约束。
- `tiff::read_ifd` 的 `Vec::with_capacity(cap)`（`tiff.rs:230`）：`cap = count.min(max_entries)`，`count` 来自文件（u16，最大 65535），`max_entries` 默认 4096、硬上限 16384。上限来自 `Limits`，不是文件声明值。实际读取字节数 `cap*12+4 ≤ ~196 KiB`，先做 `start + needed > file_len` 检查。
- `ico::parse` 的读取量 `cap*16`，`cap = count.min(1024)`（`ico.rs:28-33`），上限是代码常量而非文件值。
- `magic::detect_bmff` 的 `brands: Vec<[u8;4]>` 增长受 prefix 长度 / 4 限制（`magic.rs:139-148`），prefix 由调用方限界。
- 不存在 `Vec::with_capacity(文件里的 u32)`、`String::with_capacity(声明长度)` 之类的写法。

**结论：通过。**

### 2.3 环与深度

| 链 | 前进性 | 上限 | 环检测 |
| --- | --- | --- | --- |
| PNG chunk（`png.rs:33-102`） | `next = offset + 8 + data_len + 4`，至少 +12，严格前进 | `max_png_chunks` 1024 / 硬 4096 | 顺序扫描，结构上不可回跳；不需要 |
| GIF block（`gif.rs:49-139`、`162-186`） | 每轮 `offset += 1` 以上；子块跳过会前进 | `max_gif_blocks` 65536 / 硬 100000 | 顺序扫描；不需要 |
| WebP chunk（`webp.rs:42-136`） | `next = offset + 8 + padded`，至少 +8 | `max_webp_chunks` 1024 / 硬 4096 | 顺序扫描；不需要 |
| ISO BMFF box（`iso_bmff.rs:67-92`、`97-118`） | `box_end ≥ position + 8`，严格前进 | `max_bmff_boxes` 1000 / 硬 4096 | 顺序扫描；不需要。嵌套是固定三层（meta → iprp → ipco），不递归；`max_bmff_depth` 声明了但**未被使用**（PA-3） |
| TIFF IFD 链（`tiff.rs:63-88`） | `current` 来自条目的 `next` 指针，**不保证前进** | `max_tiff_ifds` 64 / 硬 256 | **无**。自指或互指的 IFD 会持续到页数上限，然后 `limit_hit = true`、`frame_count = null`，不崩溃但也不识别为环（PA-1）。条目数超限时，`next` 指针的读取位置也算错（PA-11） |

`tiff.rs` 当前只沿 IFD0 的 `next` 链走，不跟随 `ExifIFD`（34665）或 `GPS`（34853）指针，所以嵌套深度问题是 Phase 2 才出现的。SPEC §10.3.5 明确要求 TIFF IFD「检测环与重复偏移」。**Phase 2 的 IFD walker 必须带 visited 偏移集与深度计数**，不能照搬当前 `read_ifd` 的写法。

**结论：有条件通过。** 头部解析器靠计数上限保证终止，可接受；元数据解析器在开工前必须补环检测，见 §4 R3。

### 2.4 panic 路径

`grep` 结果：`unwrap` / `expect` / `panic!` 仅出现在 `#[cfg(test)]` 模块（`reader/bounded.rs:157-236`、`headers/mod.rs:138-431`）。非测试代码中：

- **索引**：所有 `head[i]` / `raw[..]` / `slice[..]` 之前都有 `read_at(n)` 的定长读取或 `file_len` 检查。典型如 `jpeg.rs:85-88`（先 `payload_len >= 5` 再读 5 字节）、`png.rs:43-72`（8 字节头、13 字节 IHDR）、`bmp.rs:27-34`（DIB=12 时先查 `file_len >= 26`）、`ico.rs:30-37`（先查 `6 + cap*16 ≤ file_len`）、`iso_bmff.rs:82-85`（`payload + 12 ≤ next`）。
- **算术**：危险位置用 `checked_add` / `saturating_add`（`bounded.rs:70-72`、`png.rs:47-50`、`webp.rs:56-63`、`tiff.rs:163、208-220`、`iso_bmff.rs:43、121、134、147`）。少数 `offset + 2` 一类写法未用 checked 运算（`jpeg.rs:44、70`、`gif.rs:108`），但 `offset ≤ file_len ≤ 1 GiB`，u64 不会溢出，属于可接受写法。
- **类型 / 切片不变量**：`tiff.rs:166` 的 `entry.value_field[..element_size as usize]` 依赖「`element_size ≥ 1` 且本分支只在 `total ≤ 4` 时进入」这一隐含前提；`tiff.rs:180` 的 `bytes[0]` 依赖 `count ≥ 1`。当前逻辑成立，但写成 `.get(..)` 并在失败时返回 `None` 更稳（PA-4）。
- **UTF-8 / UTF-16**：`magic.rs:220-245` 使用 `String::from_utf8_lossy` 与 `String::from_utf16_lossy`，不会 panic。
- **除零**：Phase 1 头部解析没有除法；Phase 2 的 rational 解析必须显式处理分母为 0（§4 R6）。
- **`unsafe`**：全仓库无。

**结论：有条件通过。** 静态审查未发现可达 panic 路径，但没有 fuzz / 属性测试证明「任意字节能输入不 panic」。在 Phase 5 补齐前，输出只能是「未发现」，不能写成「已证明」。

### 2.5 依赖版本与公告

`Cargo.lock` 是 v3 锁文件，存在且完整。核心与 CLI 的直接依赖只有 `serde`、`thiserror`、`clap`；**没有 EXIF 库、没有 `image` crate、没有任何像素解码依赖**。

| crate | 锁定版本 | 用途 |
| --- | --- | --- |
| `serde` / `serde_core` | 1.0.229 | 输出模型（Phase 3） |
| `thiserror` / `thiserror-impl` | 2.0.21 | `BenchError` |
| `clap` / `clap_builder` | 4.6.10 | CLI |
| `clap_derive` | 4.6.9 | CLI |
| `clap_lex` | 1.1.2 | clap 传递依赖 |
| `anstream` / `anstyle*` | 1.0.1 / 1.0.x | clap 传递依赖 |
| `windows-sys` / `windows-link` | 0.101.0 | clap 传递依赖（Windows 终端） |
| `proc-macro2` / `quote` / `syn` | 1.0.107 / 1.0.47 / 3.0.10 | 过程宏 |
| `unicode-ident` / `utf8parse` / `strsim` / `heck` | 1.0.27 / 0.2.2 / 0.11.1 / 0.5.0 | 传递依赖 |

备注：

1. `serde_json = "1"` 在 `Cargo.toml` 的 workspace 依赖里声明了，但没有任何成员引用，因此 **`Cargo.lock` 里没有 `serde_json`**。Phase 3 接线时它才会进入锁文件；届时需要重新审计其版本。
2. `rust-version = "1.80"`（`Cargo.toml:11`），但 Phase 1 的验证是在 Rust 1.75 临时副本上做的，且副本把 `clap` / `thiserror` 钉旧。**仓库锁文件与验证环境不是同一组版本**（PA-5）。在宿主机 stable 上跑通前，不能声称「1.80 构建通过」。
3. 宿主机已运行 `cargo audit` 0.23.0：完整 crates.io 索引、1,617 条 RustSec 公告、32 个依赖，0 vulnerabilities / 0 warnings。记录见 `TESTING.md` §2.8。

**结论：有条件通过。** 依赖面很小、无不透明二进制、无解析类第三方库；缺一次工具扫描。

### 2.6 fuzz 覆盖

- `fuzz/` 目录不存在，`cargo-fuzz` 配置不存在，无 `fuzz_identify` / `fuzz_meta` target。
- 没有属性测试（如 proptest / quickcheck）。Phase 1 的 32 个单测都是手写夹具。
- SPEC §13.4 要求：两个 target 把任意字节喂给完整解析管线；`BoundedReader` 的偏移 / 长度属性测试；本地至少一次有记录的 fuzz 运行；CI 按周或手动跑。
- 阶段归属：Phase 5。**不得**把「有单测」写成「已 fuzz」。

**结论：未覆盖，已知缺口。** 在 Phase 5 完成前，§2.4 的「未发现 panic」保持这个措辞。

---

## 3. 发现清单

| ID | 发现 | 严重度 | 处置 |
| --- | --- | --- | --- |
| PA-1 | TIFF IFD 链无偏移去重 / 环检测，只靠 64 页上限终止（`tiff.rs:63-88`） | 中（对头部低，对 Phase 2 高） | 在 Phase 2 新建的 IFD walker 中实现 visited 集 + 深度上限；不要求回头改头部解析器，但两者若共享代码必须同时满足 |
| PA-2 | `iso_bmff::parse` 在切片上做偏移算术，是唯一绕开 `BoundedReader` 的解析入口（`iso_bmff.rs:10`、`headers/mod.rs:93-97`） | 低 | 保留（prefix 有界）；在 Phase 2 不复制该模式：元数据解析一律走 reader |
| PA-3 | `Limits::max_bmff_depth` 声明但未被任何代码使用，`clamped()` 仍钳制它（`limits.rs:40、67、113`） | 低（死配置，易误导） | Phase 2 或 Phase 3 明确取舍：要么 BMFF 解析用上它，要么在注释里写明「深度由固定三层结构保证」，避免审计时误以为有深度防护 |
| PA-4 | `tiff::first_value` 对 `value_field` 的切片依赖隐含不变量（`tiff.rs:165-181`） | 低 | Phase 2 的 tag 取值统一用 `.get(..)` + `Option`，不复制隐含不变量 |
| PA-5 | 仓库声明 MSRV 1.80，验证环境是 1.75 + 钉旧依赖（`Cargo.toml:11`、`TESTING.md`） | 低（诚实性） | 宿主机 stable 复跑后更新 `TESTING.md`；在那之前不声称 1.80 通过 |
| PA-6 | JPEG 头解析在第一个 SOF 处 `break`（`jpeg.rs:83-92`），拿不到 SOF 之后的 APP 段 | 设计约束（非缺陷） | Phase 2 需要独立的 JPEG 段枚举器；不得改动 `jpeg::parse` 的既有输出（SPEC §5.1 解析器独立） |
| PA-7 | PNG 头解析不记录 `eXIf` / `iCCP` / `tEXt` 的位置与长度（`png.rs:62-98`） | 设计约束（非缺陷） | Phase 2 另写 chunk 扫描，或抽出共享迭代器；共享时 Phase 1 的 14 个头部测试必须保持通过 |
| PA-8 | 所有格式都不校验 CRC / checksum（PNG CRC、GIF 无、JPEG 无） | 接受风险 | SPEC 未要求；在 `SECURITY.md` 写明「长度合法但内容损坏的数据会按结构解析，段状态由解析失败决定」 |
| PA-9 | 单文件 16 MiB 读取预算由 detection / header / metadata 共用；ISO BMFF 前缀一次可占 2 MiB | 低 | Phase 3 接线时明确各阶段读取量并在 `--verbose` 记录 `used()`；避免大前缀挤掉元数据预算 |
| PA-10 | 无 fuzz / 属性测试 | 已知缺口 | Phase 5；不要写成已覆盖 |
| PA-11 | IFD 条目数超过 `max_ifd_entries` 时，`read_ifd` 只读 `cap` 条，却在 `cap*12` 处读 `next` 指针（`tiff.rs:256-261`）。真实 `next` 位于 `count*12`，因此截断分支读到的是第 cap+1 个条目的前 4 字节，可能顺着垃圾偏移继续走 | 低（仅病态文件；`limit_hit` 已置位，`frame_count = null`，不 panic） | 头部解析器本轮不改；**Phase 2 的 walker 必须在截断时停止，不读 next**，或在超限前一次性校验 `count*12+4` 是否在文件内 |
| PA-12 | `headers/tiff.rs` 与 `metadata/exif.rs` 都硬性要求 TIFF magic = 42，而 ORF 用 `RO`、RW2 用 `U\0` 取代了 magic 字（`tiff.rs:45`、`exif.rs:140`）。结果是 ORF/RW2 被认出格式后一律 `damaged = true`、元数据 `header_damaged`，与 SPEC §6.1 的“ORF/RW2 走 TIFF IFD、读 EXIF”不符 | 中（真实格式全量失败，不只是病态文件） | 已修（2026-12-05）：格式已由签名检测确定，两处解析器在 42 之外接受 `0x4F52`（ORF）与 `0x0055`（RW2）；新增 2 个单测。见 §9 |

---

## 4. Phase 2 强制约束（放行条件）

以下约束是对 `metadata/exif.rs`、`gps.rs`、`png_text.rs`、`container_metadata.rs` 的硬要求，评审时逐条核对。

**R1 — 读取**
所有文件字节必须经 `BoundedReader`（`read_at` / `read_prefix` / `u*_at`）。禁止 `File::open`、禁止 `Seek` 到 reader 之外、禁止在 `bench-core` 里出现 `std::fs`。JPEG APP / PNG chunk / WebP chunk 的偏移与长度来自已读缓冲区，不得据此直接 seek 一个独立文件句柄。

**R2 — 分配**
任何 `Vec::with_capacity` / `vec![0; n]` 的 `n` 必须同时满足：来自 `Limits` 常量或经 `min(limits)` 收缩、且与 `reader.len()` 做过边界比较。禁止用文件里的 count 直接分配。单次领取的 tag 值不超过 `max_tag_bytes`（默认 1 MiB）。

**R3 — IFD 遍历**
- IFD0 → ExifIFD（34665）→ GPS IFD（34853）三层，深度计数 ≤ `max_ifd_depth`（默认 4，硬 8）。
- 维护已访问偏移集合（`HashSet<u64>` 或排序 `Vec<u64>`），重复偏移立即停止并把该段记为 `corrupt`（或 `partial`，若已取得字段）。
- 每层条目数 ≤ `max_ifd_entries`（默认 4096，硬 16384）；超出时停止该层并记 `METADATA_LIMIT_REACHED`。
- IFD 偏移、条目表长度、下一条目偏移的加法一律 `checked_add`；任何越界返回 `None`，不向下读。

**R4 — 类型与 tag 白名单**
只解析 SPEC §9.6 / §9.7 的字段：Make 271、Model 272、LensModel 42036、DateTimeOriginal 36867、Orientation 274、ExposureTime 33434、FNumber 33437、ISO 34855、FocalLength 37386、Software 305、PixelXDimension 40962、PixelYDimension 40963、ColorSpace 40961；GPS：LatitudeRef 1、Latitude 2、LongitudeRef 3、Longitude 4、AltitudeRef 5、Altitude 6、ExifIFD 34665、GPSIFD 34853、ExifVersion 36864（可选）。类型不符（例如 SHOULD 是 ASCII 却给了 SHORT）→ 丢弃该字段并把段记为 `partial`，不猜。不暴露原始 tag id，不解析 MakerNotes。

**R5 — 字符串**
ASCII / UTF-8 字符串按字节读入后 `from_utf8_lossy`；去掉尾部 `\0` 与空格；长度超过 `max_tag_bytes` 时丢弃并记 `partial`。不做编码猜测。

**R6 — rational**
`RATIONAL` / `SRATIONAL` 读取 8 字节；分母为 0 → 该字段省略，段仍可为 `parsed`（字段缺失不是段损坏）。`ExposureTime` 输出最简分数字符串（如 `1/125`、`2`）；`FNumber`、`FocalLength`、`ISO`、`PixelXDimension` 输出数值。浮点转换不得 panic（不做 `as` 截断以外的假设）。

**R7 — DateTimeOriginal**
接受 `YYYY:MM:DD HH:MM:SS`，校验月 / 日 / 时 / 分 / 秒范围（闰年按公历），输出 `YYYY-MM-DDTHH:MM:SS`。不补时区、不猜本地时间。格式不符 → 字段省略，段 `partial`。

**R8 — GPS**
`GPSLatitudeRef` `N/S`、`GPSLongitudeRef` `E/W`；南纬 / 西经取负；度分秒转十进制度（度 + 分/60 + 秒/3600）；`GPSAltitudeRef = 1` 时海拔取负。缺经纬度 → `gps.state` 不得为 `parsed`。

**R9 — PNG 文本**
`tEXt`：Latin-1（按字节到 `char`）键值；`iTXt`：UTF-8，压缩标志为 1 的条目不 inflate、跳过该条目，并在有跳过时把 `text.state` 记为 `partial`。最多 64 条 × 每条 4 KiB（硬上限 256 × 16 KiB）；超出截断并记 `METADATA_LIMIT_REACHED`。`zTXt` 不解析。GIF Comment 以 `text` 呈现，与 PNG 文本共用条目上限。

**R10 — ICC / XMP / IPTC**
只报存在性与字节数：JPEG 的 APP2 `ICC_PROFILE`、APP1 `http://ns.adobe.com/xap/1.0/`、APP13 `Photoshop 3.0` 下的 8BIM 0x0404；PNG 的 `iCCP`、`eXIf`；WebP 的 `ICCP`、`EXIF`、`XMP `。字节数超过读取上限 → `limit` 且 bytes 可为 null。不解析内容。分段存储的 ICC（多 APP2）只累加字节数与存在性，不拼接内容。

**R11 — 状态与警告**
按 SPEC §9.3 输出：`parsed` / `partial` / `absent` / `corrupt` / `present` / `limit` / `redacted`。`corrupt` / `partial` / `limit` 必须附对应警告；`absent` / `present` 不附。`redacted` 只在 CLI 层由 `--redact gps` 产生，元数据层永远给原始值——**元数据层不得读环境变量或命令行**（`bench-core` 硬约束）。

**R12 — 不 panic**
新代码禁止 `unwrap` / `expect` / `panic!` / 数组下标越界 / `unsafe`。所有切片用 `.get(..)`；所有算术用 `checked_*` / `saturating_*`；UTF-8 用 lossy。测试模块不受此限。

**R13 — 可测试性**
每个解析器必须能用 `BoundedReader::from_bytes` 直接构造输入，不依赖临时文件。损坏 EXIF、循环 IFD、GPS 正负、超限条目、分母为零、压缩 iTXt 至少各一个测试。

---

## 5. 未验证清单

以下内容本次审计**没有**验证，任何文档与交接都不得写成通过：

- `cargo test --workspace`（本次沙箱无 cargo；Phase 1 记录 32/32 未复跑）。
- Windows x64、宿主机 stable、MSRV 1.80。
- 真实图片语料；现有夹具是手写最小头部。
- 长路径、Windows 重解析点、符号链接。
- CLI 实际行为（`identify` / `meta` 仍 `exit 2`）。
- fuzz 运行；属性测试。
- `cargo audit` / 依赖安全公告的工具扫描。
- Phase 2 解析器本身（尚未实现）。

---

## 6. 结论与放行决定

1. **Phase 1 解析器**在 Q1（读取路径）、Q2（分配）两项通过；Q3（链终止）在头部解析范围内通过，但 TIFF IFD 缺环检测，必须在元数据解析器中补齐；Q4（panic）静态审查未发现可达路径，待 fuzz 证明。
2. **自研最小 EXIF / TIFF IFD 解析器放行**，条件是 §4 的 R1–R13 全部落实并通过评审。不引入任何第三方 EXIF 库。
3. **依赖面可接受**：仅 serde / thiserror / clap 及其传递依赖，无解析类第三方库；发行前补跑 `cargo audit`。
4. **fuzz 是 Phase 5 闸门**：两个 target 未落地前，不得声称「任意字节输入不 panic」。
5. 本审计的结论只对当前工作区代码有效；每次改动 `reader/`、`headers/` 或新增元数据解析器后，应重新核对 PA-1 至 PA-10 是否仍然成立。

---

---

## 7. Phase 2 实现核对（2026-12-05）

Phase 2 已按 §4 实现。逐条核对：

| 约束 | 状态 | 证据 |
| --- | --- | --- |
| R1 只经 `BoundedReader` | 通过 | `metadata/exif.rs`、`gps.rs`（不读文件）、`png_text.rs`、`container_metadata.rs`；无 `std::fs` / `File::open` |
| R2 分配上限 | 通过 | IFD 条目 `cap = count.min(max_ifd_entries)`；tag 值 ≤ `max_tag_bytes`；PNG 文本 ≤ 8 KiB 读取窗口；GIF 注释累积 ≤ 4 KiB |
| R3 环与深度 | 通过 | `visited: Vec<u64>`；只走 IFD0 → ExifIFD → GPS IFD；**不读 `next` 指针**，PA-11 不适用；条目超限即停 |
| R4 tag 白名单 | 通过 | 仅 SPEC §9.6 / §9.7 的 tag；未知 tag 丢弃；类型不符记 partial |
| R5 字符串 | 通过 | `from_utf8_lossy`，首个 NUL 截断，尾部空格裁剪 |
| R6 rational | 通过 | 分母为零字段省略、不计错；曝光时间约分；FNumber / FocalLength ≤ 0 记 partial |
| R7 时间 | 通过 | 严格 19 字符、闰年与范围校验 |
| R8 GPS | 通过 | 十进制度、南纬西经为负、海拔 ref=1 为负；缺半球参考判 corrupt 不猜 |
| R9 PNG 文本 | 通过 | 64 × 4 KiB（硬 256 × 16 KiB）；压缩 iTXt 跳过并 partial；不碰 zTXt |
| R10 ICC / XMP / IPTC | 通过 | 只报存在性 + 字节数；IPTC 通过 8BIM `0x0404` 定位。备注：因为不读内容，`limit` 状态目前不会被产生，保留给以后需要读内容的场景 |
| R11 状态与警告 | 通过 | 逐段状态；`redacted` 只在 CLI；`absent` / `present` 不记警告 |
| R12 不 panic | 通过（静态） | 非测试代码无 `unwrap` / `expect` / `panic!` / `unsafe`；`RUSTFLAGS="-D warnings"` 通过；fuzz 仍缺 |
| R13 可测试性 | 通过 | 64 个单测，全部可用 `BoundedReader::from_bytes` 构造；损坏 EXIF、循环指针、超限、GPS 正负、分母为零、压缩 iTXt 均有覆盖 |

仍未关闭：fuzz / 属性测试（Phase 5）、真实非 JPEG 语料、Windows 重解析点 / 长路径 / UNC 实测。`cargo audit` 已关闭；这些在 `TESTING.md` 中记录。

---

*审计人：Claude（会话代理）／2026-12-05。Phase 1 部分为静态审查；Phase 2 核对附 64 个单测结果。未运行 fuzz。*

---

## 8. Phase 5 关闭项（2026-12-05）

| ID | 处置 | 证据 |
| --- | --- | --- |
| PA-11 | 已修：条目数超过 `max_ifd_entries` 时只读 `cap` 条，`next` 置 0、`limit_hit = true`，不再在 `cap*12` 读到半个条目 | `headers/tiff.rs`；新增 `tiff_truncated_ifd_stops_instead_of_reading_next_from_entry_bytes`；workspace 107 passed（Linux，Rust 1.75 副本） |
| PA-3 | 已删除 `Limits::max_bmff_depth`、`MAX_BMFF_DEPTH` 与 `clamped()` 对应行；`iso_bmff.rs`、`limits.rs` 注明嵌套固定三层、无递归 | Windows 113 passed、Linux MSRV 114 passed；CI run #7 全绿 |
| PA-5 | 已关闭：MSRV 定为 1.85 并进 CI（`msrv` job，Rust 1.85.0 + `--locked`），CI run #3 三个 job 全绿 | `Cargo.toml`、`.github/workflows/ci.yml`、`TESTING.md` §2.3 |
| PA-10 | 仍未关闭：无 fuzz / 属性测试（Phase 5 余项） | — |

PA-1 / PA-2 / PA-4 / PA-6–PA-9 的结论不变。

---

## 9. PA-12：ORF / RW2 magic（2026-12-05 修复）

**触发方式：** 用真实签名生成最小夹具（`scripts/make-fixtures.ps1`）后发现。ORF 文件以 `IIRO` 开头，RW2 以 `IIU\0` 开头；二者都保留 TIFF 的 IFD 布局，但把 magic 字 42 换成了别值。

**修复：** `headers/tiff.rs` 与 `metadata/exif.rs` 在 magic 42 之外接受：

- `0x4F52`：小端对应 `RO`，大端对应 `OR`（ORF）；
- `0x0055`：小端对应 `U\0`（RW2）。

两处都先由 `detection` 确定格式，再进入 TIFF 解析，因此接受这些 magic 不会把普通 TIFF 误判。普通 TIFF / CR2 的 42 分支不变。

**证据：**

- `headers::orf_and_rw2_accept_their_own_magic_word`：最小 ORF/RW2 头部给出 2×1，`damaged = false`。
- `metadata::exif::orf_and_rw2_magic_words_are_accepted`：`IIRO` / `IIU\0` 的 TIFF 载荷读 `Make = Olympus`，段状态 `parsed`。
- Linux 沙箱（Rust 1.75 副本）：workspace **116 passed**（core 73、CLI 单元 18、黑盒 25），`-D warnings` 干净。Windows 宿主机（Rust stable）：**115 passed**。Linux MSRV 1.85 CI：**116 passed**；run #9 三个 job 全绿。

**仍未验证：** 真实 ORF / RW2 文件；厂商变体、MakerNotes、RAW 数据。合成夹具只证明 magic 分派与 IFD 读取路径。
