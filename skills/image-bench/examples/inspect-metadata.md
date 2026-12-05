# 工作流：读取单张（或少量）照片的元数据

**适用：** 用户问某张照片的相机、镜头、拍摄时间、曝光、尺寸，或想确认里面有没有 GPS。

## 步骤

1. 运行（默认隐藏坐标）：

```bash
image-bench meta "<FILE>" --redact gps
```

2. 从 `data.items[0]` 读取：

- 基础：`format`、`mime`、`width` × `height`、`bit_depth` 与 `bit_depth_basis`、`has_alpha`、`animated`、`frame_count`。
- 相机：`metadata.exif.camera.make` / `model` / `lens`。
- 时间：`metadata.exif.captured_at`（格式 `YYYY-MM-DDTHH:MM:SS`，无时区）。
- 曝光：`metadata.exif.exposure.time` / `f_number` / `iso` / `focal_length_mm`。
- 其他：`software`、`orientation`、`pixel_dimensions`、`color_space`。
- GPS：`metadata.gps.state`。

3. 字段可能被省略（不是 null）。读取前先判断键是否存在：

- `metadata.supported = false` → 只报告 `reason`：`not_an_image` / `format_metadata_not_implemented` / `header_damaged`。
- `metadata.exif.state`：`parsed` / `partial` / `absent` / `corrupt`。`corrupt` 时基础尺寸仍可信，EXIF 字段不可用。
- `metadata.gps.state`：`parsed` / `redacted` / `absent` / `corrupt`。用 `--redact gps` 时，有坐标的段是 `redacted`；本来就有的段仍是 `absent`。

## GPS 的展开

- 默认只说「有 GPS / 无 GPS」。
- 用户明确要求坐标时，才对**单个文件**重新运行不带 `--redact` 的命令，并且只报告被问到的 `latitude` / `longitude` / `altitude_m`。
- 不要因为「顺便」就展开坐标；不要对批量结果去掉脱敏。

## 输出模板

```
photo.jpg：JPEG，4032×3024，8 bit/通道
相机：Canon EOS R6，RF24-70mm F2.8 L IS USM
拍摄：2026-01-02 03:04:05（EXIF 原值，无时区）
曝光：1/125 s，f/2.8，ISO 100，35 mm
GPS：有（坐标已按要求隐藏）
```

## 注意

- `captured_at` 是相机记录的本地时间，不补时区，不要换算成其他时区。
- `pixel_dimensions` 可能与头部 `width` / `height` 不同；尺寸以头部为准。
- 不要根据 EXIF 推断画面内容。
