# Image Bench JSON 结构（v1）

`schema_version = 1`。本文件描述 CLI 实际输出的字段、类型与省略规则。机器可读的 schema 在仓库 `schema/`：信封 `envelope-v1.json`，`identify` 的 `data` 为 `identify-v1.json`，`meta` 的 `data` 为 `meta-v1.json`。三者不一致时以 schema 与实现为准，并回改本文件。

## 1. 信封

每条命令在 stdout 输出一行 JSON：

```json
{
  "schema_version": 1,
  "status": "success",
  "command": "identify",
  "data": { },
  "errors": [],
  "warnings": []
}
```

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `schema_version` | integer | 固定 `1` |
| `status` | string | `success` / `partial` / `error` |
| `command` | string \| null | `identify` / `meta`；参数错误时可能为 null |
| `data` | object \| null | `status = "error"` 时为 `null` |
| `errors` | array | 每项 `{ code, message, path? }` |
| `warnings` | array | 同上；`path` 只在文件相关项存在 |

`status` 判定：无错误 → `success`；有错误且有成功项 → `partial`；有错误且无成功项 → `error`。

## 2. identify

`data` 结构：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `inputs` | string[] | 规范化后的绝对路径、正斜杠，按输入顺序 |
| `recursive` | bool | 本次是否递归 |
| `truncated` | bool | 是否因 `--max-files` / `--max-depth` 截断 |
| `count` | integer | `items` 长度 |
| `items` | array | 每个文件一项 |

item 字段：

| 字段 | 类型 | null 条件 |
| --- | --- | --- |
| `path` | string | 永不 null |
| `declared_extension` | string \| null | 无扩展名 |
| `detected_format` | string \| null | 无法识别 |
| `mime` | string \| null | 无法识别 |
| `is_image` | bool | — |
| `confidence` | string | `certain` / `heuristic` / `none` |
| `extension_matches` | bool \| null | 无扩展名或格式未知 |
| `size_bytes` | integer | — |
| `width` / `height` | integer \| null | 头部不可读或该格式无尺寸 |
| `damaged` | bool | — |
| `consistent` | bool | — |

说明：

- `confidence` 只评价格式识别：签名或容器结构确定是 `certain`；当前实现里只有 SVG 是 `heuristic`；无法识别是 `none`。它不表示文件完整或可打开。
- `extension_matches` 比较 `declared_extension` 与该格式的规范扩展名集合；扩展名不区分大小写。
- `damaged = true` 表示格式已确认但关键头部损坏 / 截断；此时 `width` / `height` 常为 null，并伴随 `HEADER_PARSE_FAILED` 警告。
- `consistent = false` 表示读取前后文件大小或 mtime 变化，伴随 `FILE_CHANGED_DURING_READ`。

## 3. meta

`data` 结构与 identify 相同（`inputs` / `recursive` / `truncated` / `count` / `items`）。item 字段：

| 字段 | 类型 | null 条件 |
| --- | --- | --- |
| `path` | string | 永不 null |
| `format` | string \| null | 未知格式 |
| `mime` | string \| null | 未知格式 |
| `size_bytes` | integer | 读取前 stat |
| `mtime` | string \| null | 无法取得修改时间；ISO 8601 UTC，秒精度，如 `2026-12-05T02:03:04Z` |
| `width` / `height` | integer \| null | 未知 |
| `bit_depth` | integer \| null | 未知 |
| `bit_depth_basis` | string | 总存在：`per_channel` / `palette_index` / `bits_per_pixel` / `unknown` |
| `has_alpha` | bool \| null | 无法判断（null 不等于 false） |
| `animated` | bool \| null | 无法判断 |
| `frame_count` | integer \| null | 无法确定或扫描触限 |
| `damaged` | bool | — |
| `consistent` | bool | — |
| `metadata` | object | 总存在 |

## 4. metadata

### 4.1 supported = false

```json
"metadata": { "supported": false, "reason": "not_an_image" }
```

此时**不输出**任何段对象，只有 `reason`：

| reason | 场景 |
| --- | --- |
| `not_an_image` | 未知文件 / 非图片 |
| `format_metadata_not_implemented` | 已识别格式，但 V0.1 不解析其元数据 |
| `header_damaged` | 头部结构性损坏，不进入元数据解析 |

`not_an_image` 与 `format_metadata_not_implemented` 不记警告；`header_damaged` 记 `HEADER_PARSE_FAILED`。

### 4.2 supported = true

六个段对象都会出现：`exif`、`gps`、`icc`、`xmp`、`iptc`、`text`。

**exif**

```json
"exif": {
  "state": "parsed",
  "camera": { "make": "Canon", "model": "EOS R6", "lens": "RF24-70mm F2.8 L IS USM" },
  "captured_at": "2026-01-02T03:04:05",
  "orientation": 6,
  "exposure": { "time": "1/125", "f_number": 2.8, "iso": 100, "focal_length_mm": 35.0 },
  "software": "Firmware 1.0",
  "pixel_dimensions": [4032, 3024],
  "color_space": "sRGB"
}
```

- `state`：`parsed` / `partial` / `absent` / `corrupt`。
- `camera` 仅在 make / model / lens 至少一项存在时出现；内部字段逐个省略。
- `exposure` 仅在四项至少一项存在时出现。
- `captured_at` 由 EXIF `DateTimeOriginal` 归一化为 `YYYY-MM-DDTHH:MM:SS`，无时区。
- `time` 保留最简分数形式（如 `1/125`、`2`）。
- 其余字段缺失即省略，**不写 null**。

**gps**

```json
"gps": { "state": "parsed", "latitude": 31.2304, "longitude": 121.4737, "altitude_m": 12.3 }
```

- `state`：`parsed` / `absent` / `corrupt` / `redacted`。
- 南纬、西经为负；`altitude_m` 为米。
- 缺半球参考不猜正负，判 `corrupt`。
- `--redact gps` 且该段有坐标或已解析时：`state = "redacted"`，`latitude` / `longitude` / `altitude_m` 全部省略。原本 `absent` 的段仍是 `absent`。

**icc / xmp / iptc**

```json
"icc": { "state": "present", "bytes": 3144 }
```

- `state`：`present` / `absent` / `limit`。
- 只报告存在性与字节数，不解析内容；`bytes` 在未知时省略。

**text**

```json
"text": { "state": "parsed", "entries": { "Software": "Firmware 1.0" } }
```

- `state`：`parsed` / `partial` / `absent` / `corrupt`。
- `entries` 是 JSON 对象；键为文本键名，值为文本内容；没有条目时整个 `entries` 省略。
- 重复键保留文件顺序中的最后一个值；键顺序确定，但调用方应按键名访问，不要依赖顺序。

## 5. 状态与警告对应

| state | 是否记警告 |
| --- | --- |
| `partial` | 记 `METADATA_PARSE_FAILED` 或 `METADATA_LIMIT_REACHED` |
| `corrupt` | 记 `METADATA_PARSE_FAILED` |
| `limit` | 记 `METADATA_LIMIT_REACHED` |
| `absent` | 不记 |
| `present` | 不记 |
| `redacted` | 不记 |

## 6. 省略与 null 的规则

- 顶层 item 的 `detected_format` / `mime` / `width` / `height` / `mtime` 等未知字段输出 **null**。
- `metadata.supported = false` 时省略全部段对象。
- EXIF 内部可选字段、`camera` / `exposure` 子对象、`bytes`、`entries`、`reason` 在无值时**省略**，不是 null。
- 判断字段是否存在请用「键不存在」而不是「值为 null」。

## 7. 可靠解析步骤

1. 解析 stdout 为 JSON；解析失败时检查退出码与 stderr，不要尝试解析 `--format table` 的输出。
2. 校验 `schema_version == 1`。
3. 按 `status` 分支：`error` 读 `errors[]`；`partial` 同时使用 `data.items` 与 `errors[]`。
4. 逐项读取字段；对可能省略的键做存在性判断。
5. 输出中已是绝对路径，直接引用。

## 8. 示例：未知文件

```json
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
```

## 9. 示例：不支持的元数据格式

```json
"metadata": { "supported": false, "reason": "format_metadata_not_implemented" }
```
