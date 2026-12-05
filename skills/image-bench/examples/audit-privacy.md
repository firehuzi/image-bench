# 工作流：GPS / 设备 / 拍摄时间隐私审计

**适用：** 用户准备发布或分享一批图片，想知道里面带有哪些可识别个人或地点的元数据。

## 步骤

1. 批量运行，强制脱敏：

```bash
image-bench meta "<DIR>" --recursive --redact gps
```

`--redact gps` 让坐标不进入输出；本来没有 GPS 的项仍是 `absent`。

2. 逐项判断（键存在性优先）：

- GPS 存在：`metadata.gps` 存在且 `state != "absent"`。包括 `parsed` / `redacted` / `corrupt`；`corrupt` 也说明文件里写了 GPS 段。
- 设备信息：`metadata.exif.camera` 存在，且有 `make` / `model` / `lens` 中任意一项。
- 拍摄时间：`metadata.exif.captured_at` 存在。
- 软件痕迹：`metadata.exif.software` 存在。
- 文本条目：`metadata.text.entries` 存在且非空（PNG tEXt / iTXt 与 GIF 注释）。
- 其他存在性：`metadata.icc.state = "present"`、`xmp`、`iptc`（只报存在，不解析内容）。

3. 聚合报告：

- 总数、含 GPS 数、含设备信息数、含拍摄时间数、含文本条目数。
- 给出比例与少量示例路径（路径本身也可能敏感，按用户要求决定是否展示）。
- 按格式分组时，注意 BMP / ICO / AVIF / HEIC / PSD / SVG / RAF 在 V0.1 `metadata.supported = false`，不能据此判断「没有元数据」。

## 输出模板

```
审计 <N> 个文件：
- GPS 元数据：38（92%）
- 设备信息（机型/镜头）：40
- 拍摄时间：39
- 软件字段：12
- 文本条目：5
其中 3 个文件因格式不支持元数据读取，未纳入判断。
```

## 注意

- 绝不输出坐标；用户明确要求某个文件的坐标时，按单文件流程处理，并确认这是用户确实需要的。
- 「元数据存在」不等于「地点或设备真实」；工具只读文件里写了什么。
- 本工具不能移除元数据，移除元数据也不等于匿名化；不要说「已经清理干净」。
- 不要为了审计而复制、移动或上传文件。
- 汇报时区分「格式识别」「元数据读取」「图片内容」三件事。
