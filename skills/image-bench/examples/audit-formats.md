# 工作流：格式审计与「打不开」的文件

**适用：** 统计格式分布、扩展名不符、未知与损坏文件；或用户给一个「打不开」的文件，要判断问题在哪。

## A. 目录格式审计

1. 运行：

```bash
image-bench identify "<DIR>" --recursive
image-bench meta "<DIR>" --recursive --redact gps
```

`identify` 提供格式与完整性；`meta` 提供元数据支持情况。只需要格式时跑第一条即可。

2. 汇总：

- 格式分布：按 `detected_format` 计数，`null` 单列。
- 扩展名不符：`extension_matches = false` 的项（详见 `detect-mislabelled.md`）。
- 未知：`detected_format = null`，`confidence = "none"`。
- 头部损坏：`damaged = true`，通常伴随 `HEADER_PARSE_FAILED`。
- 读取期间变化：`consistent = false`，伴随 `FILE_CHANGED_DURING_READ`。
- 失败项：`errors[]`（如 `DECODE_FAILED`、`FILE_NOT_FOUND`、`FILE_TOO_LARGE`）。
- 完整性声明：`truncated = true` 时统计只覆盖部分候选。

## B. 判断一个「打不开」的文件

按顺序检查，命中即停：

| 观察 | 结论 |
| --- | --- |
| `errors[]` 有 `DECODE_FAILED`，`data = null` | 字节像某个签名但签名不完整，无法确认格式。文件可能被截断。 |
| `detected_format = null`、`confidence = "none"` | 未知格式或根本不是图片。 |
| `detected_format` 有值，`damaged = true` | 格式确认，但关键头部损坏或截断，尺寸等字段可能为 null。 |
| `meta` 的 `metadata.supported = false`，`reason = "format_metadata_not_implemented"` | 格式识别正常，只是本版不读这种格式的元数据。与「打不开」无关。 |
| `metadata.exif.state = "corrupt"` 或 `gps.state = "corrupt"` | 元数据段损坏，但容器结构可能仍然可读；不能据此断定图片打不开。 |
| 以上都不成立 | 本工具无法解释为什么打不开：它不解码像素，不判断能否渲染。如实告知，并建议用户用能解码像素的软件进一步确认。 |

C. 命令示例

```bash
image-bench identify "<FILE>" --verbose
image-bench meta "<FILE>" --redact gps --verbose
```

`--verbose` 只把读取字节数等诊断写到 stderr，不改变 JSON。

## 注意

- 「格式识别成功」与「图片能打开」是两件事；不要把 `confidence = "certain"` 当成可打开证明。
- 「头部损坏」与「元数据损坏」是两回事：前者影响尺寸，后者只影响某些段。
- 未知格式是正常结果，不记警告；不要把它写成错误。
- `--max-files` 截断的 `SCAN_TRUNCATED` 警告不含 `path`；`--max-depth` 的警告带第一个被截断目录的 `path`。
