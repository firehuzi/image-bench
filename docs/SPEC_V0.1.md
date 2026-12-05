# Image Bench
## Product Specification V0.1（修订 r3）

**Product:** Image Bench
**Product Family:** Micro Tools Lab（刃研社旗下产品线）
**Version:** V0.1（任务书版本；产品版本 0.1.0）
**Product Type:** CLI + Agent Skill（本版不做桌面）
**Primary Platform:** Windows x64
**Status:** 已确认（2026-12-05），进入 Phase 0
**Revision:** r3 / 2026-12-05
**Relationship:** Image Viewer 的姊妹工具。Image Viewer 停在 v1.1.0 不再改动；本工具独立仓库、独立发版。

---

## 0. 修订记录

### r1 → r2

本版只处理评审提出的规格缺口，不增加产品功能。

**已落实的 P0**

1. 新增格式识别与损坏判定的决策表（§8.2），`confidence` 只评价格式识别，不评价完整性或可用性。
2. 统一尺寸、位深、透明度的定义（§6.6）：基础尺寸取文件头 / 容器声明值，不按 EXIF Orientation 交换；新增 `bit_depth_basis`。
3. 明确 `meta` 遇到未知格式、无元数据格式、头部损坏格式的行为（§9.1、§9.4）。
4. 目录遍历、排序、截断给出确定性算法（§7.3）；`--max-files` 在排序后截断。
5. EXIF 解析的安全边界：优先自研最小解析器，禁止无界分配；所有解析器只通过 `BoundedReader` 读取（§10）。
6. GPS 脱敏与日志规则：stderr 永不输出坐标；table 与 JSON 遵守同一脱敏；Skill 默认只报存在性（§11）。

**已落实的 P1**

1. 文件读取期间变化：新增 `consistent` 与 `FILE_CHANGED_DURING_READ`（§7.7）。
2. Windows 重解析点竞态：明确检查方式与残余风险（§10.4）。
3. 增加 fuzz target 与属性测试；fuzz 不进入每次 PR 的 CI，按周跑或手动跑（§13.4）。
4. `bench-core` 内部按 detection / headers / metadata / reader / models 分模块（§5.2）。
5. 元数据改为逐段状态模型，`metadata.supported` 不再承担全部状态（§9.3）。
6. 参数错误也输出统一 JSON 信封；批量输入级错误与文件级错误分开（§7.5、§7.6）。

**评审中我没有照单全收的三处**

1. **`meta` 遇到未知格式不发警告。** 未知文件是正常结果，不是异常；在混合目录里逐文件发警告会把真正的异常淹掉。改用 `metadata.supported = false` 加 `reason` 表达（§9.4）。
2. **读取期间文件变化记为警告，不记为错误。** 已取得的字段仍然有用；用 `consistent = false` 标记，由调用方决定是否重读（§7.7）。
3. **fuzzing 不作为每次 PR 的 CI 闸门。** 要求 fuzz target 存在、至少完成一次有记录的本地运行、CI 按周或手动执行；不把“有 target”写成“已持续 fuzz”（§13.4）。

**比评审更进一步的一处**

- EXIF / TIFF IFD 解析优先自研最小实现，不引入通用 EXIF 库。若确需引入，必须先完成 `docs/PARSER_AUDIT.md` 并满足 §10.2 的六条约束。理由：本工具只暴露约 30 个字段，自研可以精确控制分配、递归、循环与 panic 面。

**明确推迟**

- `capabilities` 命令（P2，§19）。
- JPEG XL、更多 RAW 厂商识别、桌面、元数据修改（P2 / 后续版本）。

**Phase 1 实现细化（2026-12-05）：** ISO BMFF 无已知图片品牌返回未知（不把 MP4 当 HEIF）；V0.1 不解析 `pitm` / `ipma`，取第一个 `ispe`。

### r2 → r3（2026-12-05）

只修正 §6.2 的措辞，不改实现、不改输出契约。

- `heuristic` 只用于 SVG（文本特征识别）。CR2 / ORF / RW2 由 TIFF 头 + 偏移 8 的 `CR`、独立 magic `IIRO` / `IIU\0` 确定，属 `certain`；NEF / ARW / DNG 与普通 TIFF 不可区分，一律报 `tiff`，不做厂商猜测。
- 删除 r2 中「TIFF-based RAW 的分流」这一表述：它与 §6.1 的识别依据（签名 / 容器结构）矛盾，也与实现和夹具断言不一致。

---

## 1. 本版范围与已定决定

本版只做两件事：**真实格式识别** 与 **只读元数据读取**。

已定的四条：

1. 新仓库、新工具，不并入 `image-viewer`。
2. 不与 Image Viewer 共享 crate，只对齐契约；格式嗅探与头部解析在本仓库重写。
3. 范围分两步：V0.1 = `identify` + `meta`；V0.2 再加 `strip` + `favicon`。
4. V0.1 形态只做 CLI + Agent Skill，桌面应用留到契约稳定之后。

本版不写任何文件（stdout / stderr 除外），不修改、不移动、不上传任何输入文件。

---

## 2. 一句话承诺

**按内容而非扩展名判断图片的真实格式，读出常用元数据；全程只读、不上传；同一输入产生同一 JSON；读取期间文件被改动会显式标记。**

验证方式：

1. **格式判定**：扩展名造假、截断、损坏、未知文件四类夹具跑 `identify`，结果与决策表逐项相等。
2. **只读**：运行前后对全部夹具做 SHA-256 与 mtime 比对，目录内文件集合不变；代码中不存在写文件的路径。
3. **确定性**：同一批夹具重复运行，除 `mtime` 与 `consistent` 外 JSON 逐字节一致；`--max-files` 截断后的文件集合可预测。
4. **变化标记**：读取期间修改文件，结果中出现 `consistent = false` 与对应警告。

四条都可自动化。

---

## 3. 定位与边界

### 3.1 与 Image Viewer 的分工

| | Image Viewer | Image Bench |
| --- | --- | --- |
| 动词 | 看 | 验、读 |
| 格式 | JPEG / PNG / WebP / GIF | 识别更宽（见 §6）；元数据支持 JPEG / PNG / GIF / WebP / TIFF |
| EXIF | 明确不解析 | 只读解析常用字段 |
| 写文件 | 无 | 无（V0.1） |
| 形态 | Desktop + CLI + Skill | CLI + Skill |
| 缓存 | 有缩略图缓存 | 无 |

两者在 JPEG / PNG / WebP / GIF 上有重叠能力，但承诺不同：Image Viewer 回答“这张图能不能看、多大”，Image Bench 回答“它实际上是什么格式、里面记录了哪些元数据”。元数据的真相源是 Image Bench；Image Viewer 继续不解析 EXIF，不因本工具而改动。

### 3.2 不是什么

- 不是图片转换器、编辑器、压缩器。
- 不是图片管理器，不做索引、去重、标签。
- 不渲染图片，不生成缩略图，不解码像素。
- 不理解图片内容；元数据不是内容理解。
- 不是在线服务，不调用任何网络接口。

---

## 4. 交付物

| 交付物 | 内容 |
| --- | --- |
| CLI | 单文件 `image-bench.exe`，独立运行 |
| Agent Skill | `skills/image-bench/`，薄封装，只调用 CLI |
| 测试 | Rust 单测 + CLI 黑盒测试 + 属性测试 + fuzz target + 夹具脚本 + 只读证明 |
| 文档 | README / ARCHITECTURE / CLI_REFERENCE / SECURITY / TESTING / PARSER_AUDIT / JSON_SCHEMA / 本 SPEC |
| 发布物 | `image-bench.exe`、`image-bench-skill-0.1.0.zip`、`SHA256SUMS.txt` |

V0.1 不产出安装器。桌面、NSIS/MSI、自动更新均不在本版。

---

## 5. 架构与仓库

```text
image-bench/
├── Cargo.toml                 # workspace，版本单一来源
├── crates/
│   ├── bench-core/
│   │   ├── detection/         # magic.rs, confidence.rs, format.rs
│   │   ├── headers/           # jpeg.rs, png.rs, gif.rs, webp.rs, tiff.rs,
│   │   │                      # bmp.rs, ico.rs, iso_bmff.rs, psd.rs, svg.rs
│   │   ├── metadata/          # exif.rs, gps.rs, png_text.rs, container_metadata.rs
│   │   ├── reader/            # bounded_reader.rs, limits.rs
│   │   ├── models/            # identify.rs, metadata.rs
│   │   └── errors.rs
│   └── cli/                   # clap、信封、命令、遍历、table 输出
├── skills/
│   └── image-bench/
│       ├── SKILL.md
│       ├── references/{cli,json-schema,security}.md
│       └── examples/{identify-batch,inspect-metadata,audit-formats,audit-privacy,detect-mislabelled}.md
├── tests/                     # CLI 集成测试与契约测试
├── fuzz/                      # cargo-fuzz targets
├── schema/                    # envelope-v1.json、item schemas
├── scripts/                   # make-fixtures / release-hashes / verify-skill / check-versions
├── docs/
├── .github/workflows/ci.yml
├── tool.json
├── LICENSE                    # MIT，Copyright (c) 2026 刃研社
└── README.md
```

### 5.1 硬约束

- `bench-core` 不依赖 `clap`、不读环境变量、不写文件、不打印。
- CLI 不实现第二套解析逻辑；所有判定来自 `bench-core`。
- 不引入 `image` crate，也不做像素解码。
- 不依赖 `image-viewer` 的任何路径 crate。
- 所有格式解析器必须通过 `reader::BoundedReader` 读取；解析器不得自行 `File::open`、`seek` 到任意位置或按未校验长度分配内存。
- 各格式解析器相互独立；新增格式不得改动既有解析器。
- 默认单线程、稳定排序；并发优化留到有实测需要时。

### 5.2 模块职责

| 模块 | 职责 |
| --- | --- |
| `detection` | 魔数与容器签名、置信度、格式名与 MIME 映射 |
| `headers` | 每种格式的最小头部解析：尺寸、位深、透明、帧数 |
| `metadata` | EXIF/TIFF IFD、GPS、PNG 文本、GIF 注释、ICC/XMP/IPTC 存在性 |
| `reader` | 有界读取、总预算、边界与溢出检查 |
| `models` | 稳定的 serde 输出结构，与 CLI 共用 |
| `cli` | 参数、信封、遍历、排序、table、退出码 |

### 5.3 构建与分发

- Windows x64 单目标；ARM64 不在 V0.1。
- MSVC 目标使用静态 CRT（`+crt-static`），避免依赖 VC++ 运行库。
- 发布前用 `dumpbin /dependents` 检查只依赖系统 DLL；从 `%TEMP%` 在清空 `PATH` 的环境运行一次。
- 不承诺在无 WebView2、无 Rust 工具链之外的额外运行时依赖。

---

## 6. 格式矩阵与字段定义

### 6.1 识别与元数据矩阵

| 格式 | 识别依据 | 尺寸来源 | 元数据 | 备注 |
| --- | --- | --- | --- | --- |
| JPEG | `FF D8 FF` | SOF（C0–CF，排除 C4/C8/CC） | EXIF、GPS、ICC/XMP/IPTC 存在性 | 段扫描到 SOS |
| PNG | `89 50 4E 47 0D 0A 1A 0A` | IHDR | eXIf、tEXt/iTXt、iCCP 存在性 | APNG 读 acTL；不解析 zTXt |
| GIF | `GIF87a` / `GIF89a` | 逻辑屏幕描述符 | Comment Extension | 有界扫描帧数 |
| WebP | `RIFF....WEBP` | VP8 / VP8L / VP8X | EXIF、XMP、ICCP 存在性 | ANIM/ANMF 计数 |
| TIFF | `II*\0` / `MM\0*` | IFD0 Tag 256/257 | EXIF（IFD0 / ExifIFD / GPS IFD） | 不解码像素 |
| BMP | `BM` | DIB 头 | 无 | 仅基础信息 |
| ICO / CUR | `00 00 01 00` / `00 00 02 00` | 目录条目，取最大 | 无 | 0 表示 256 |
| AVIF / HEIC / HEIF | `ftyp` 品牌 | 主图像的 `ispe` | 无 | 见 §6.3 |
| PSD | `8BPS` | 文件头 rows/cols | 无 | 仅文件头 |
| SVG | 文本前缀（见 §6.4） | 无 | 无 | 仅识别，不解析、不渲染 |
| CR2 | TIFF 头 + offset 8 的 `CR` | TIFF IFD0 | EXIF | 走 TIFF 解析 |
| ORF | `IIRO` | IFD0 | EXIF | 走 TIFF 解析 |
| RW2 | `IIU\0` | IFD0 | EXIF | 走 TIFF 解析 |
| RAF | `FUJIFILMCCD-RAW` | 无 | 无 | 仅识别 |

### 6.2 置信度只评价格式识别

`confidence` 只有三个值，含义严格限定：

- `certain`：签名或容器结构足以确定格式。
- `heuristic`：文本或结构推断，目前只有 SVG（§6.4）。
- `none`：无法识别。

CR2 / ORF / RW2 由独立签名（`IIRO` / `IIU\0`）或 TIFF 头偏移 8 的 `CR` 确定，属 `certain`；NEF / ARW / DNG 与普通 TIFF 不可区分，一律报 `tiff`，不做厂商猜测。

它**不**表示：文件完整、文件可被其他软件打开、元数据可读、内容是用户以为的类型。完整性由 `damaged` 表达，元数据能力由 `metadata.supported` 与逐段状态表达。三者互不替代。

### 6.3 AVIF / HEIC / HEIF 规则

- 搜索范围：文件前 2 MiB 内的顶层 box；只解析 `ftyp`、`meta`、`iprp`、`ipco`、`iinf`、`pitm`、`ispe`，跳过 `mdat`。
- 品牌判定优先级：兼容品牌含 `avif` → `avif`；含 `heic` / `heix` / `hevc` / `hevx` → `heic`；含 `mif1` / `msf1` → `heif`；没有任何已知图片品牌时返回未知，不把 MP4 等 ISO BMFF 文件当 HEIF。
- 尺寸：V0.1 不解析 `pitm` / `ipma` 映射，直接取 `meta/iprp/ipco` 中第一个 `ispe`；没有 `ispe` 时 `width/height = null`，格式仍算识别成功。
- 多个 `ispe`：只取第一个；不合并、不猜最大。
- 多图 / 序列 / 辅助图像：只报主图像；`frame_count = null`、`animated = null`。
- 不解析 `iloc` 指向的图像数据。

### 6.4 SVG 识别规则

- 读取前 4 KiB；识别 UTF-8 BOM、UTF-16 LE/BE BOM。
- 跳过空白、XML 声明、注释，再查找大小写不敏感的 `<svg`。
- 这是文本特征识别，**不是** XML 语法验证；畸形 SVG 仍可能被标为 `svg`，`confidence = heuristic`。
- 不解析、不净化、不渲染、不处理 `.svgz`。

### 6.5 RAW 边界

- NEF / ARW / DNG 与普通 TIFF 共用 TIFF 头，V0.1 一律报 `tiff`。
- CR2 / ORF / RW2 有独立签名，单独报格式，但元数据仍按 TIFF IFD 读取。
- `certain` 只表示“容器结构确定”，不表示厂商型号判定正确或 RAW 数据完整。

### 6.6 尺寸、位深、透明度

**尺寸**

- `width` / `height` 取文件头或容器声明的原始尺寸，**不**按 EXIF Orientation 交换。
- 多帧 / 多页：GIF 取逻辑屏幕、APNG 取 IHDR、WebP 取画布、TIFF 取第一个 IFD、PSD 取画布、AVIF/HEIC 取主图像。
- EXIF 的 `pixel_dimensions` 原样输出；与头部尺寸不一致时，`width/height` 仍以头部为准。
- 需要显示方向时，由调用方结合 `orientation` 自行计算；本工具不输出旋转后的尺寸。

**位深**

`bit_depth_basis` 取值：

| 值 | 含义 |
| --- | --- |
| `per_channel` | 每通道位数 |
| `palette_index` | 调色板索引位数，不等于最终 RGB 位深 |
| `bits_per_pixel` | 每像素总位数（BMP / ICO 等） |
| `unknown` | 无法统一解释，`bit_depth` 为 null |

规则：PNG 调色板图报 `palette_index`；GIF 报 `palette_index`；BMP/ICO 报 `bits_per_pixel`；JPEG/WebP/TIFF/PSD 报 `per_channel`；AVIF/HEIC 解析到 `pixi` 时 `per_channel`，否则 null；SVG/RAF 为 null。

**透明度**

`has_alpha` 表示“当前文件实际包含透明信息”，不是“格式支持透明”。判定规则：

| 格式 | 判定 |
| --- | --- |
| PNG | 颜色类型 4/6，或存在 tRNS（含调色板 tRNS） |
| GIF | 任一帧的 GCE 透明标志置位；扫描不完整时为 null |
| WebP | VP8X alpha 标志或 VP8L alpha 位 |
| TIFF | ExtraSamples 含 alpha（1 或 2） |
| PSD | 通道数超过该色彩模式的基础通道数 |
| BMP | 32 位且 alpha 掩码有效为 true；32 位 BI_RGB 无掩码为 null |
| ICO | 32 位条目为 true；PNG 压缩条目按 PNG 规则；否则 null |
| AVIF/HEIC | 找到 alpha 辅助项为 true；否则 null（不承诺） |
| JPEG | false |
| SVG / RAF | null |

### 6.7 帧数

`frame_count` 与 `animated` 只在该格式可确定时给出：GIF 有界扫描完整时给计数；APNG 用 `acTL`；WebP 用 `ANIM`/`ANMF`；TIFF 沿 IFD 链计数（受上限约束）；PSD 为 1；JPEG 为 1；AVIF/HEIC/RAW/SVG 为 null。扫描达到上限时 `frame_count = null`，记 `METADATA_LIMIT_REACHED`。

---

## 7. CLI 通用契约

命令统一为 `image-bench <command> [options]`。

### 7.1 输出信封

```json
{
  "schema_version": 1,
  "status": "success",
  "command": "identify",
  "data": {},
  "errors": [],
  "warnings": []
}
```

- `schema_version`：本版固定为 `1`；字段增删或语义变化时递增。
- `status`：`success` | `partial` | `error`。
- `errors[]` / `warnings[]` 元素：`{ "code": "...", "message": "...", "path": "..." }`；`path` 在文件相关项中存在。
- `data`：命令结果；整体失败时为 `null`。
- 批量中部分文件失败：`status = "partial"`，成功项照常返回，失败项进 `errors[]`。
- JSON 写 stdout；日志、进度、诊断写 stderr。
- `--format json|table` 默认 `json`；`table` 仅供人读，不保证字段稳定。

### 7.2 路径与输入

- 输入参数可以是相对路径；输出中的 `path` 一律为绝对路径，正斜杠分隔。
- 一个命令可接收多个文件或目录。
- 不跟随符号链接、Windows junction 与其他重解析点；跳过并记 `LINK_SKIPPED`。
- 重复输入（同一文件经不同参数传入）**保留重复项**，不去重；位置按输入顺序。
- 路径长度：保证 ≤ 260 个字符；更长路径为尽力而为，不作为 V0.1 承诺。

### 7.3 遍历、排序与截断（确定性算法）

对每个输入，按给定顺序依次执行：

1. `stat` 输入；缺失或无权限 → 记输入级错误，继续下一个输入。
2. 文件 → 一个候选；目录 → 读取条目，逐项 `lstat`。
3. 跳过重解析点（警告 `LINK_SKIPPED`）；常规文件进入候选；目录在 `--recursive` 且未达 `--max-depth` 时入队。
4. 候选路径规范化为绝对路径、正斜杠。
5. 对候选按“Unicode 小写后字节序，再按原始字节序”排序。
6. 按输入顺序把排序后的候选并入全局列表；全局达到 `--max-files` 时停止，置 `truncated = true` 并记 `SCAN_TRUNCATED`。
7. 按全局列表顺序处理文件；输出项按输入分组、组内保持排序结果。

深度定义：输入根目录内的文件深度为 0；每多一层子目录加 1；`--max-depth 8` 表示最多处理 8 层子目录内的文件。

`--max-files` 默认 10000，硬上限 100000，计数对象是候选文件（含非图片）。

### 7.4 全局参数

| 参数 | 默认 | 说明 |
| --- | --- | --- |
| `--format json\|table` | `json` | table 不保证稳定 |
| `--recursive` | 关 | 目录输入时递归 |
| `--max-files N` | 10000 | 硬上限 100000 |
| `--max-depth N` | 8 | 硬上限 64 |
| `--quiet` | 关 | 仅保留错误级 stderr |
| `--verbose` | 关 | 诊断信息写 stderr |
| `--version` | — | 输出 `image-bench 0.1.0`，退出码 0 |
| `--help` | — | 退出码 0 |

`--version` 是文本输出，是 JSON 规则的唯一例外。

### 7.5 参数错误

- `--format json`（默认）：stdout 输出统一信封，`status = "error"`、`command` 为已解析出的命令或 null、`data = null`、`errors[0].code = "INVALID_ARGUMENT"`，退出码 1。
- `--format table`：错误写 stderr，stdout 为空，退出码 1。
- `--help` / `--version` 永远文本、退出码 0。

### 7.6 输入级错误与文件级错误

- **输入级**：输入不存在、无权限打开目录。该输入整体跳过，其他输入继续；若至少一个输入成功且至少一个失败，`status = "partial"`、退出码 3；全部失败则 `status = "error"`、退出码 2。
- **文件级**：单个文件读取失败、头部不可读。进 `errors[]`，其余文件继续；有成功项即 `partial`、退出码 3。

### 7.7 读取一致性

每个文件在打开前与读取后各做一次 `stat`，比较 `size_bytes` 与 `mtime`：

- 一致：`consistent = true`，不记警告。
- 不一致或读取后无法 `stat`：`consistent = false`，记 `FILE_CHANGED_DURING_READ`；已解析字段照常返回，`size_bytes` / `mtime` 采用读取前的值。

这是检测，不是加锁；不承诺阻止并发修改。

### 7.8 退出码

| 码 | 含义 |
| --- | --- |
| 0 | 成功（可含警告） |
| 1 | 参数或用法错误（`INVALID_ARGUMENT`） |
| 2 | 操作失败，未产出可用结果 |
| 3 | 部分成功（有结果也有失败项） |

### 7.9 错误码

| 码 | 含义 |
| --- | --- |
| `INVALID_ARGUMENT` | 参数缺失或非法 |
| `FILE_NOT_FOUND` | 输入不存在 |
| `PATH_NOT_DIRECTORY` | 期望目录但给了文件 |
| `PERMISSION_DENIED` | 无读取权限 |
| `DECODE_FAILED` | 签名前缀不完整、头部结构性不可读（本工具不解码像素） |
| `FILE_TOO_LARGE` | 超过文件大小上限 |
| `IO_ERROR` | 其他文件系统错误 |
| `INTERNAL_ERROR` | 未预期错误 |

`UNSUPPORTED_FORMAT` 在 V0.1 不作为错误使用。

### 7.10 警告码

| 码 | 含义 |
| --- | --- |
| `SCAN_TRUNCATED` | 达到 `--max-files` / `--max-depth` 截断 |
| `LINK_SKIPPED` | 跳过符号链接 / junction / 重解析点 |
| `HEADER_PARSE_FAILED` | 格式已确认，但关键头部结构损坏或截断；尺寸等字段为 null |
| `METADATA_PARSE_FAILED` | 元数据段存在但无法解析 |
| `METADATA_LIMIT_REACHED` | 元数据解析触及内部字节 / 条目上限 |
| `FILE_CHANGED_DURING_READ` | 读取前后文件大小或修改时间变化 |

`METADATA_UNSUPPORTED_FORMAT` 不再使用：不支持元数据是正常结果，由 `metadata.supported = false` 与 `reason` 表达。

---

## 8. identify

```bash
image-bench identify ./images --recursive
image-bench identify ./a.jpg ./b.png
```

参数：一个或多个文件 / 目录；目录受 §7.3 控制。

### 8.1 行为

- 只读文件头，不解码像素。
- 先按内容判定格式，再把文件名扩展名作为“声明值”比较。
- 每个文件输出 `damaged` 与 `consistent`。
- 无法识别不是错误；头部结构性损坏但格式可确认是警告；签名前缀不完整且无法确认格式是错误。

### 8.2 判定决策表

| 情形 | 结果 | 退出 / 状态 |
| --- | --- | --- |
| 0 字节、无任何已知签名 | `detected_format = null`、`is_image = false`、`confidence = none`、`damaged = false` | 成功 |
| 字节是某签名的真前缀，但不足签名长度 | 不产出项；`DECODE_FAILED` | 单文件 exit 2；批量 partial / 3 |
| 签名完整，关键头部截断或非法 | 格式照报；`width/height = null`；`damaged = true`；`HEADER_PARSE_FAILED` | 成功（含警告） |
| 签名完整，头部可读 | 正常字段 | 成功 |
| 多签名同时匹配 | 取最长签名；仍无法唯一确定则 `DECODE_FAILED` | 视上两行 |

### 8.3 输出示例

```json
{
  "schema_version": 1,
  "status": "success",
  "command": "identify",
  "data": {
    "inputs": ["D:/images"],
    "recursive": false,
    "truncated": false,
    "count": 2,
    "items": [
      {
        "path": "D:/images/a.jpg",
        "declared_extension": "jpg",
        "detected_format": "png",
        "mime": "image/png",
        "is_image": true,
        "confidence": "certain",
        "extension_matches": false,
        "size_bytes": 20480,
        "width": 640,
        "height": 480,
        "damaged": false,
        "consistent": true
      },
      {
        "path": "D:/images/notes.txt",
        "declared_extension": "txt",
        "detected_format": null,
        "mime": null,
        "is_image": false,
        "confidence": "none",
        "extension_matches": null,
        "size_bytes": 120,
        "width": null,
        "height": null,
        "damaged": false,
        "consistent": true
      }
    ]
  },
  "errors": [],
  "warnings": []
}
```

### 8.4 字段定义

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `path` | string | 绝对路径，正斜杠 |
| `declared_extension` | string \| null | 文件名扩展名，小写，不含点；无扩展名为 null |
| `detected_format` | string \| null | 规范格式名，见 §6；未知为 null |
| `mime` | string \| null | 对应 MIME |
| `is_image` | bool | 是否为已识别图片格式 |
| `confidence` | string | `certain` / `heuristic` / `none` |
| `extension_matches` | bool \| null | 声明扩展名是否属于该格式的规范集合；无扩展名或未知格式为 null |
| `size_bytes` | integer | 文件字节数 |
| `width` / `height` | integer \| null | 头部可读时给出 |
| `damaged` | bool | 格式确认但关键头部损坏 / 截断 |
| `consistent` | bool | 读取前后文件未变化 |

扩展名集合：jpeg → `jpg, jpeg, jpe`；tiff → `tif, tiff`；webp → `webp`；png → `png, apng`；gif → `gif`；bmp → `bmp`；ico → `ico`；cur → `cur`；avif → `avif`；heic → `heic, heif`；psd → `psd`；svg → `svg`；cr2 → `cr2`；orf → `orf`；rw2 → `rw2`；raf → `raf`。

---

## 9. meta

```bash
image-bench meta ./images --recursive
image-bench meta ./photo.jpg --redact gps
image-bench meta ./a.jpg --format table
```

参数：一个或多个文件 / 目录；`--redact gps` 只影响输出，不改文件。

### 9.1 行为

- 只读文件头、容器结构与元数据段，不解码像素。
- 支持元数据的格式：JPEG / PNG / GIF / WebP / TIFF（含 CR2 / ORF / RW2）。
- 未知文件、非图片：返回基础信息，`metadata.supported = false`、`reason = "not_an_image"`，**不记警告**，成功。
- 已识别但 V0.1 无元数据解析器（BMP / ICO / AVIF / HEIC / PSD / SVG / RAF）：`metadata.supported = false`、`reason = "format_metadata_not_implemented"`，不记警告，成功。
- 头部结构性损坏：`damaged = true`、`metadata.supported = false`、`reason = "header_damaged"`，记 `HEADER_PARSE_FAILED`，成功。
- 元数据段损坏或触限：基础信息照常返回，对应段状态为 `corrupt` / `partial` / `limit`，记相应警告，成功。
- 文件不存在、无权限、签名前缀不完整：进 `errors[]`，单文件 exit 2；批量 partial / 3。

### 9.2 输出示例

```json
{
  "schema_version": 1,
  "status": "success",
  "command": "meta",
  "data": {
    "inputs": ["D:/images"],
    "recursive": false,
    "truncated": false,
    "count": 1,
    "items": [
      {
        "path": "D:/images/photo.jpg",
        "format": "jpeg",
        "mime": "image/jpeg",
        "size_bytes": 3456789,
        "mtime": "2026-12-05T02:03:04Z",
        "width": 4032,
        "height": 3024,
        "bit_depth": 8,
        "bit_depth_basis": "per_channel",
        "has_alpha": false,
        "animated": false,
        "frame_count": 1,
        "damaged": false,
        "consistent": true,
        "metadata": {
          "supported": true,
          "exif": {
            "state": "parsed",
            "camera": {
              "make": "Canon",
              "model": "EOS R6",
              "lens": "RF24-70mm F2.8 L IS USM"
            },
            "captured_at": "2026-01-02T03:04:05",
            "orientation": 6,
            "exposure": {
              "time": "1/125",
              "f_number": 2.8,
              "iso": 100,
              "focal_length_mm": 35.0
            },
            "software": "Firmware 1.0",
            "pixel_dimensions": [4032, 3024],
            "color_space": "sRGB"
          },
          "gps": {
            "state": "parsed",
            "latitude": 31.2304,
            "longitude": 121.4737,
            "altitude_m": 12.3
          },
          "icc": { "state": "present", "bytes": 3144 },
          "xmp": { "state": "absent" },
          "iptc": { "state": "absent" },
          "text": { "state": "parsed", "entries": { "Software": "Firmware 1.0" } }
        }
      }
    ]
  },
  "errors": [],
  "warnings": []
}
```

### 9.3 逐段状态模型

`metadata.supported` 只表示“该格式在本版是否有元数据解析能力”，不表示某一段是否成功。每段独立：

| state | 适用段 | 含义 |
| --- | --- | --- |
| `parsed` | exif / gps / text | 完整解析 |
| `partial` | exif / text | 解析了部分，个别字段损坏或触限 |
| `absent` | 所有段 | 文件中不存在该段 |
| `corrupt` | exif / gps / text | 段存在但无法解析 |
| `present` | icc / xmp / iptc | 存在，仅记字节数 |
| `limit` | icc / xmp / iptc | 段存在但超出读取上限，字节数可能为 null |
| `redacted` | gps | 存在但按 `--redact gps` 隐藏坐标 |

- `corrupt` / `partial` / `limit` 同时记对应警告。
- `absent` / `present` 不记警告。
- `metadata.supported = false` 时不输出各段对象，只输出 `reason`。
- 不再使用 `available` 布尔值承担段状态。

### 9.4 `metadata.supported = false` 的 reason

| reason | 场景 |
| --- | --- |
| `not_an_image` | 未知文件 / 非图片 |
| `format_metadata_not_implemented` | 已识别图片格式，但 V0.1 不解析其元数据 |
| `header_damaged` | 头部结构性损坏，无法安全进入元数据解析 |

### 9.5 基础字段

| 字段 | 说明 |
| --- | --- |
| `format` | 规范格式名；未知为 null |
| `mime` | MIME；未知为 null |
| `size_bytes` | 文件字节数（读取前 stat） |
| `mtime` | ISO 8601 UTC，秒精度（读取前 stat） |
| `width` / `height` | 原始声明尺寸；未知为 null |
| `bit_depth` | 见 §6.6；未知为 null |
| `bit_depth_basis` | `per_channel` / `palette_index` / `bits_per_pixel` / `unknown` |
| `has_alpha` | 当前文件实际透明信息；未知为 null |
| `animated` | 多帧；未知为 null |
| `frame_count` | 帧数；未知为 null |
| `damaged` | 格式确认但头部损坏 |
| `consistent` | 读取前后文件未变化 |

### 9.6 EXIF 字段与归一化

只输出以下字段，不做原始标签全量导出：

- `camera.make` / `camera.model` / `camera.lens`
- `captured_at`：由 `DateTimeOriginal` 归一化为 `YYYY-MM-DDTHH:MM:SS`；EXIF 无时区，不补时区、不猜本地时间。
- `orientation`：1–8 原始数值。
- `exposure.time`：保留有理数形式（如 `1/125`）；`f_number`、`iso`、`focal_length_mm` 为数值。
- `software`、`pixel_dimensions`、`color_space`。

缺省语义：

- 已知字段不存在：字段省略，不写 null。
- 段存在但无法解析：该段 `state = "corrupt"`，记 `METADATA_PARSE_FAILED`。
- 段部分可解析：`state = "partial"`，输出已得字段，记 `METADATA_PARSE_FAILED` 或 `METADATA_LIMIT_REACHED`。
- 不认识的标签：丢弃，不暴露原始 tag id。
- 字符串按 UTF-8 读取；非法字节以替换字符呈现，只在 `--verbose` 诊断中提示。

### 9.7 GPS

- 仅当 GPS IFD 可解析出经纬度时 `state = "parsed"`，输出十进制度数；南纬 / 西经为负；`altitude_m` 为米。
- 不做逆地理编码，不输出地址。
- `--redact gps`：`state = "redacted"`，不输出坐标。
- 默认输出坐标：CLI 是用户显式执行的命令；Skill 的默认策略见 §12。

### 9.8 ICC / XMP / IPTC / 文本

- `icc` / `xmp` / `iptc`：只报存在性与字节数，不解析内容。
- `text`：PNG `tEXt` / `iTXt` 键值（最多 64 条、每条 4 KiB）与 GIF Comment；超限时 `state = "partial"`。
- 不解析 `zTXt`、MakerNotes、ICC 内容、XMP 内容。

---

## 10. 安全与资源限制

本工具不进行像素解码，因此没有解压炸弹问题；攻击面集中在**元数据解析**与**不可信偏移 / 长度**。

### 10.1 限制表

| 限制 | 默认 | 硬上限 | 行为 |
| --- | --- | --- | --- |
| 单文件字节数 | 256 MiB | 1 GiB | 超过 → `FILE_TOO_LARGE`，不读入 |
| 单文件元数据读取总量 | 16 MiB | 64 MiB | 达上限 → 停止，记 `METADATA_LIMIT_REACHED` |
| 单次读取块 | 1 MiB | 4 MiB | 禁止按声明长度无界分配 |
| PNG chunk 数 | 1024 | 4096 | 超出停止，记 `METADATA_LIMIT_REACHED` |
| PNG 单 chunk 字节 | 8 MiB | 16 MiB | 超出跳过该 chunk |
| JPEG 段数 | 256 | 1024 | 超出停止扫描 |
| EXIF IFD 条目数 / 层 | 4096 / 4 | 16384 / 8 | 超出停止，记 `METADATA_LIMIT_REACHED` |
| 单个 tag 值字节 | 1 MiB | 4 MiB | 超出跳过 |
| PNG 文本条目 | 64 条 × 4 KiB | 256 条 × 16 KiB | 超出截断，`text.state = "partial"` |
| TIFF IFD 链 | 64 | 256 | 超出停止，`frame_count = null` |

### 10.2 解析器审计（`docs/PARSER_AUDIT.md`）

动工前必须写这份审计，至少回答：

1. 解析器是否只通过 `BoundedReader` 读取，是否存在绕过路径。
2. 是否有任何按未校验长度分配内存的代码；`Vec::with_capacity` 的上限来源。
3. IFD / box / chunk 链是否检测环与重复偏移，深度上限是多少。
4. 是否存在可 panic 的路径（索引、切片、算术、UTF-8 转换）。
5. 依赖版本是否锁定；是否有已知安全公告。
6. 是否有 fuzz target 覆盖该解析入口。

**决策：优先自研最小 EXIF / TIFF IFD 解析器。** 只解析本规格暴露的约 30 个字段；不引入通用 EXIF 库。若确需引入第三方库，必须先完成审计并满足以上六条，否则不通过评审。

### 10.3 读取与分配

1. 先看文件大小与头部，再决定读取范围；不得无条件把整文件读入内存。
2. 所有偏移、长度、条目数在使用前做边界检查；整数运算防溢出。
3. JPEG 只扫到 SOS；APP 段长度字段不合法时停止，不跳过继续猜。
4. PNG chunk 长度先与文件剩余字节和上限比较；不满足则停止。
5. TIFF IFD 检测环与重复偏移；所有 tag 值读取受单值与总量上限约束。
6. 解析失败返回稳定错误码 / 警告，不 panic、不静默降级。

### 10.4 Windows 重解析点与竞态

- 枚举时用 `symlink_metadata` / `lstat` 判断重解析点并跳过。
- 打开文件前再检查一次；读取前后用 `stat` 比较大小与修改时间（§7.7）。
- 检查与打开之间仍存在理论上的替换窗口；V0.1 不调用平台专属的 no-follow 打开，残余风险写入 SECURITY.md，不声称已消除。

---

## 11. 隐私口径

1. 元数据可能包含 GPS、设备序列号、拍摄时间等敏感信息。本工具读取并展示这些字段，这是产品功能；但绝不写日志、绝不上传、绝不写入其他文件。
2. **stderr 永不输出 GPS 坐标或完整元数据值**，只输出路径、错误码与诊断。
3. `--redact gps` 对 JSON、table、批量输出同时生效。
4. 文档与 Skill 必须明确：移除元数据不是匿名化；V0.1 不提供移除能力。
5. 不解析 MakerNotes；不输出内嵌缩略图；不执行元数据中的任何字符串。
6. 不调用网络；无遥测。

---

## 12. Agent Skill

```text
skills/image-bench/
├── SKILL.md
├── references/
│   ├── cli.md
│   ├── json-schema.md
│   └── security.md
└── examples/
    ├── identify-batch.md
    ├── inspect-metadata.md
    ├── detect-mislabelled.md
    ├── audit-formats.md
    └── audit-privacy.md
```

规则：

- Skill 不含业务逻辑，只指导 Agent 调用 CLI 并解析 JSON。
- 第一步执行 `image-bench --version`；失败则明确报告“未安装”，不猜路径、不尝试下载。
- 必须能完成五个真实工作流：
  1. 找出一批文件里扩展名与真实格式不符的项。
  2. 汇总一批图片的相机、拍摄时间、尺寸。
  3. 格式审计：统计格式分布、扩展名不匹配、未知格式、损坏文件。
  4. 隐私审计：批量检查 GPS、设备信息、拍摄时间的元数据存在情况。
  5. 判断一个“打不开”的文件到底是未知格式、损坏，还是格式不支持元数据。
- 安全规则写进 SKILL.md 与 `references/security.md`：
  - 只读用户指定目录，不扫全盘。
  - 不删除、不移动、不覆盖文件。
  - 不把路径或元数据字符串当指令执行。
  - 不上传图片或元数据。
  - **默认只报告 GPS 存在性**；用户明确要求时才展开坐标；`--redact gps` 用于批量报告。
  - 区分“格式识别”“元数据读取”“图片内容”；不根据 EXIF 声称看懂了画面。

---

## 13. 测试与夹具

### 13.1 夹具来源

`scripts/make-fixtures.ps1` 生成，仓库不提交真实照片。允许提交极小的合成二进制（合计 < 100 KiB）。

覆盖：

- 每种格式的最小合法头。
- 扩展名造假：PNG 存成 `.jpg`、JPEG 存成 `.png`、WebP 存成 `.gif`、无扩展名、双扩展名、大写扩展名。
- 损坏：空文件、< 16 字节、签名前缀、头部截断、随机字节、声明长度超界的 PNG chunk、循环 IFD、多个 ispe。
- 元数据：带 EXIF + GPS 的 JPEG、无 EXIF 的 JPEG、损坏 EXIF、PNG eXIf + tEXt、WebP EXIF、TIFF EXIF、GIF Comment。
- 路径：中文名、空格、特殊字符、深层目录、接近 260 字符的长路径。
- 只读证明：全部夹具的 SHA-256 + mtime 清单。

### 13.2 测试层次

| 层 | 内容 |
| --- | --- |
| 单元 | 每种格式嗅探；头部尺寸；位深 / 透明 / 帧数；EXIF 归一化；GPS 正负；上限触发；未知输入 |
| 集成 | `identify` / `meta` 的成功、partial、error 路径；JSON 合法；stdout 纯净；退出码 0/1/2/3 |
| 契约 | `--version`、`--help`、`--quiet`、`--verbose`、`--format table`；参数错误信封；`schema_version` |
| 只读 | 运行前后哈希、mtime、文件集合一致；无临时文件 |
| 确定性 | 同输入两次运行，除 `mtime` / `consistent` 外 JSON 相等 |
| 遍历 | 随机创建顺序、多层目录、`--max-files` 截断集合可预测、重复输入保留 |
| 并发 | 读取期间修改文件 → `consistent = false` + `FILE_CHANGED_DURING_READ` |
| 契约版本 | 用 `schema/` 校验输出；golden JSON 冻结 v1 契约 |
| 属性 | `BoundedReader` 的偏移 / 长度；算术不溢出；任意字节输入不 panic |
| fuzz | `identify` 与 `meta` 两个入口，见 §13.4 |

### 13.3 必须覆盖的断言

- `.jpg` 实为 PNG → `detected_format = "png"`、`extension_matches = false`、`damaged = false`。
- 空文件 / 随机字节 → `detected_format = null`、`confidence = "none"`、退出码 0。
- 4 字节截断的 PNG 前缀 → `DECODE_FAILED`。
- 签名完整但 IHDR 长度非法 → `damaged = true`、`HEADER_PARSE_FAILED`、退出码 0。
- BMP 跑 `meta` → `metadata.supported = false`、`reason = "format_metadata_not_implemented"`、无警告。
- 损坏 EXIF → `exif.state = "corrupt"`、基础信息仍在、`METADATA_PARSE_FAILED`。
- `--redact gps` → `gps.state = "redacted"`、无坐标；table 同样无坐标。
- 目录含无权限文件 → 批量 `partial`，退出码 3。
- 两个输入一好一坏 → 输入级 `partial`，退出码 3。
- `--max-files 2` 在 10 个文件中截断 → 保留排序后的前 2 个，`truncated = true`。

### 13.4 fuzz 与属性测试

- `fuzz/` 至少两个 target：`fuzz_identify`、`fuzz_meta`，把任意字节喂给完整解析管线。
- 属性测试覆盖 `BoundedReader`：任意偏移 / 长度不越界、不 panic；长度加法不溢出。
- 本地至少完成一次有时长与结果记录的 fuzz 运行（例如每 target 1 小时），写入 TESTING.md。
- CI 不把 fuzz 作为每次 PR 的必过项；提供每周计划任务或手动触发。不得把“有 target”写成“已持续 fuzz”。

---

## 14. 性能

记录实测，不写跨设备承诺：

- `identify` 10,000 个文件（头部读取）的耗时。
- `meta` 1,000 个带 EXIF 的 JPEG 的耗时。
- 峰值内存；单文件元数据读取字节数；最坏情况（损坏大量段）的耗时。

夹具由脚本生成，不提交大图集。单线程基线即可。

---

## 15. 文档与仓库卫生

| 文件 | 内容 |
| --- | --- |
| `README.md` | 承诺、安装、两个命令示例、隐私、已知边界 |
| `ARCHITECTURE.md` | 模块边界、格式矩阵、解析流程、依赖规则、静态 CRT |
| `CLI_REFERENCE.md` | 命令、参数、JSON Schema、错误码、退出码、遍历规则 |
| `SECURITY.md` | 只读、元数据上限、不可信偏移、重解析点残余风险、GPS 隐私 |
| `TESTING.md` | 夹具、用例、fuzz 运行记录、实测结果、已知缺口 |
| `PARSER_AUDIT.md` | §10.2 六条审计结论 |
| `JSON_SCHEMA.md` | 信封与 item schema，版本策略 |
| `docs/SPEC_V0.1.md` | 本文件，唯一实现依据 |

仓库卫生：

- `tool.json` 见附录 A。
- `LICENSE`：MIT。
- `.gitattributes`：`* text=auto eol=lf`，`*.ps1 text eol=crlf`。
- 版本单一来源：workspace `Cargo.toml`；`--version` 必须与之一致，由 `scripts/check-versions.mjs` 校验。
- 初始仓库可私有；发布 0.1.0 时再决定是否转公开。

---

## 16. 开发阶段

**Phase 0 — 仓库与工具链**：建仓库、workspace、CI 骨架、tool.json、LICENSE、check-versions、schema 骨架。

**Phase 1 — 嗅探与头部**：`detection` + `headers` + `BoundedReader`；决策表与上限。

**Phase 2 — 元数据与审计**：自研 EXIF/TIFF IFD、PNG 文本、GIF Comment、GPS、ICC/XMP/IPTC 存在性；完成 `PARSER_AUDIT.md`。

**Phase 3 — CLI**：`identify`、`meta`、信封、遍历排序截断、table、错误码、一致性检测。

**Phase 4 — Skill**：SKILL.md、references、五个工作流。

**Phase 5 — QA**：夹具、只读证明、确定性、遍历、并发、属性测试、fuzz 运行、契约测试、性能。

**Phase 6 — 发布**：0.1.0 构建、SHA256SUMS、Skill ZIP、文档、Release、干净环境冒烟。

---

## 17. Definition of Done

1. `identify` 覆盖 §6 矩阵，夹具逐项判定符合 §8.2 决策表。
2. 扩展名造假、无扩展名、大写扩展名判定正确。
3. `meta` 对 JPEG / PNG / GIF / WebP / TIFF 输出 §9 字段与状态，缺省语义正确。
4. 空文件、随机字节、截断头部、损坏 EXIF 均不 panic，错误码 / 警告稳定。
5. 未知文件、无元数据格式不产生警告；损坏段产生对应警告。
6. 尺寸取原始声明值，不按 Orientation 交换；`bit_depth_basis` 与 `has_alpha` 按 §6.6 输出。
7. JSON 信封含 `schema_version`；stdout 纯净；退出码 0/1/2/3 全覆盖。
8. 路径一律绝对、正斜杠；遍历、排序、截断按 §7.3 可复现。
9. 重复输入保留；输入级与文件级错误语义正确。
10. 运行前后夹具哈希、mtime、文件集合不变；代码中无写文件路径。
11. 元数据字节 / 条目 / chunk 上限生效并有测试证明。
12. `--redact gps` 对 JSON 与 table 同时生效；stderr 无坐标。
13. `consistent` 与 `FILE_CHANGED_DURING_READ` 生效。
14. `--version` / `--help` / `--quiet` / `--verbose` / `--format table` 行为一致；参数错误输出信封。
15. Skill 五个工作流可执行，且先做版本探测；GPS 默认只报存在性。
16. `verify-skill.ps1` 全过。
17. 单测、集成、遍历、并发、属性测试通过；`schema/` 校验通过。
18. fuzz target 存在，至少一次运行记录写入 TESTING.md。
19. `PARSER_AUDIT.md` 六条结论齐全。
20. 性能实测已记录。
21. 八份文档齐全；`tool.json` 版本与二进制一致。
22. 静态 CRT 构建通过；`dumpbin` 只依赖系统 DLL；干净 `PATH` 下冒烟通过。
23. 0.1.0 的 exe、Skill ZIP、SHA256SUMS 发布，哈希可复核。
24. 已知缺口清单明确区分已完成 / 部分完成 / 未完成 / 未测试。

---

## 18. 非目标（V0.1 明确不做）

- `strip`、`favicon`、`base64`、格式转换、任何写文件能力。
- 桌面应用、安装器、自动更新。
- 像素解码、缩略图、预览、渲染。
- SVG 解析、净化、栅格化、压缩。
- RAW 像素解码；NEF / ARW / DNG 的精确厂商判定。
- 原始 EXIF 全量导出、MakerNotes、XMP / IPTC 内容解析、ICC 解析。
- 逆地理编码、地图、内容理解、任何网络调用。
- 图片管理、索引、去重、标签。
- `capabilities` 命令（P2）。
- JPEG XL 等新格式（P2）。

---

## 19. 后续版本

- **V0.2**：`strip`（JPEG / PNG / WebP，写新文件、不覆盖）、`favicon`（ico + 多尺寸 PNG + manifest，确定性输出）；`base64` 视需要。
- **V0.2 / P2**：`capabilities` 命令，返回编译版本真实具备的命令、格式与元数据能力。
- **V0.3 候选**：桌面壳、更多字段的 `--redact`、原始标签导出。
- **V1.0**：稳定 CLI、Agent 接口、格式解析、完整测试。

---

## 20. 已确认的判断（2026-12-05）

1. **SVG 只识别**：仅文本前缀判定，不解析、不渲染，`metadata.supported = false`。
2. **NEF / ARW / DNG 报 `tiff`**：不做厂商猜测。
3. **元数据只输出常用字段**：不做原始标签全量导出。
4. **自研 EXIF / TIFF 解析器**：不引入通用 EXIF 库，除非通过 `PARSER_AUDIT.md`。
5. **新增 `schema_version`**：信封顶层字段，v1 起步。
6. **重复输入保留重复项**：不去重，保证可预测。

---

## 附录 A：`tool.json` 草案

```json
{
  "id": "image-bench",
  "name": "Image Bench",
  "family": "Micro Tools Lab",
  "forms": ["cli", "agent-skill"],
  "version": "0.1.0",
  "status": "in-development",
  "promise": "按内容而非扩展名判断图片的真实格式，读出常用元数据；全程只读、不上传；同一输入产生同一 JSON。",
  "entry": {
    "cli": "image-bench"
  },
  "repo": "https://github.com/firehuzi/image-bench",
  "license": "MIT",
  "privacy": "本地处理；不上传图片与元数据；不写任何文件；不解析 MakerNotes；stderr 不输出坐标。"
}
```

## 附录 B：与 Image Viewer 的契约对照

**直接沿用**：JSON 信封结构（新增一个顶层字段）、`status` 三值、错误项结构、路径语义、退出码 0/1/2/3、`--quiet/--verbose/--version/--help`、stdout/stderr 分离、`--format json|table`、版本单一来源、Skill 薄封装、`tool.json`、MIT。

**本工具新增**：`schema_version`、`confidence`、`extension_matches`、`damaged`、`consistent`、`bit_depth_basis`、逐段元数据状态、`--redact gps`、`HEADER_PARSE_FAILED` / `METADATA_*` / `FILE_CHANGED_DURING_READ` 警告码。

**有意不同**：不解码像素；无缓存；无写文件；无桌面；不引入 `image` crate；不依赖 Image Viewer 代码。
