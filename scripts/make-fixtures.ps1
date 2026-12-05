#requires -Version 5.1
<#
.SYNOPSIS
  生成 Image Bench 的测试夹具。

.DESCRIPTION
  在输出目录下生成：
    valid/    每种格式的最小合法头部
    meta/     EXIF/GPS、PNG 文本、GIF 注释、ICC/XMP 样本
    spoofed/  扩展名造假的文件
    damaged/  空、截断、越界长度、循环 IFD、重复 ispe
    paths/    中文名、空格、特殊字符、深层目录、接近 MAX_PATH 的长路径
    many/     10 个文件，用于 --max-files 截断测试
    manifest.tsv  相对路径、字节数、SHA-256、mtime

  只写 OutDir，不碰仓库其它位置；不生成真实照片。夹具是合成最小结构，
  用于验证判定逻辑，不用于性能测试。

.PARAMETER OutDir
  输出目录。默认 <仓库根>/target/fixtures（已被 .gitignore 忽略）。

.PARAMETER Force
  当 OutDir 看起来不是本脚本生成时仍然替换它。
#>
[CmdletBinding()]
param(
    [string]$OutDir,
    [switch]$Force
)

$ErrorActionPreference = 'Stop'

if (-not $OutDir) {
    $repoRoot = Split-Path -Parent $PSScriptRoot
    $OutDir = [System.IO.Path]::Combine($repoRoot, 'target', 'fixtures')
}
$OutDir = [System.IO.Path]::GetFullPath($OutDir)

# ---------- 输出目录 ----------

if (Test-Path -LiteralPath $OutDir) {
    $marker = [System.IO.Path]::Combine($OutDir, 'manifest.tsv')
    $count = @(Get-ChildItem -LiteralPath $OutDir -Force).Count
    if (-not (Test-Path -LiteralPath $marker) -and $count -gt 0 -and -not $Force) {
        throw "拒绝替换 '$OutDir'：目录非空且没有 manifest.tsv。确认后加 -Force。"
    }
    Remove-Item -LiteralPath $OutDir -Recurse -Force
}
New-Item -ItemType Directory -Path $OutDir -Force | Out-Null

# ---------- 基础写入工具 ----------

function Write-Fixture([string]$Relative, [byte[]]$Bytes) {
    $path = [System.IO.Path]::Combine($OutDir, $Relative)
    $dir = [System.IO.Path]::GetDirectoryName($path)
    if (-not (Test-Path -LiteralPath $dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
    [System.IO.File]::WriteAllBytes($path, $Bytes)
}

function Write-Le16([System.IO.BinaryWriter]$Writer, [long]$Value) {
    $Writer.Write([byte]($Value -band 0xFF))
    $Writer.Write([byte](($Value -shr 8) -band 0xFF))
}

function Write-Le32([System.IO.BinaryWriter]$Writer, [long]$Value) {
    $Writer.Write([byte]($Value -band 0xFF))
    $Writer.Write([byte](($Value -shr 8) -band 0xFF))
    $Writer.Write([byte](($Value -shr 16) -band 0xFF))
    $Writer.Write([byte](($Value -shr 24) -band 0xFF))
}

function Write-Be16([System.IO.BinaryWriter]$Writer, [long]$Value) {
    $Writer.Write([byte](($Value -shr 8) -band 0xFF))
    $Writer.Write([byte]($Value -band 0xFF))
}

function Write-Be32([System.IO.BinaryWriter]$Writer, [long]$Value) {
    $Writer.Write([byte](($Value -shr 24) -band 0xFF))
    $Writer.Write([byte](($Value -shr 16) -band 0xFF))
    $Writer.Write([byte](($Value -shr 8) -band 0xFF))
    $Writer.Write([byte]($Value -band 0xFF))
}

function Get-Le32Bytes([long]$Value) {
    return [byte[]]@(
        ($Value -band 0xFF),
        (($Value -shr 8) -band 0xFF),
        (($Value -shr 16) -band 0xFF),
        (($Value -shr 24) -band 0xFF)
    )
}

function Get-AsciiZBytes([string]$Text) {
    $body = [System.Text.Encoding]::ASCII.GetBytes($Text)
    return [byte[]]($body + [byte[]]@(0))
}

function New-ByteStream {
    return New-Object System.IO.MemoryStream
}

function Complete-Stream([System.IO.MemoryStream]$Stream, [System.IO.BinaryWriter]$Writer) {
    $Writer.Flush()
    $bytes = $Stream.ToArray()
    $Writer.Close()
    return , $bytes
}

# ---------- PNG ----------

function New-PngChunk([string]$Kind, [byte[]]$Data) {
    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    Write-Be32 $w $Data.Length
    $w.Write([System.Text.Encoding]::ASCII.GetBytes($Kind))
    if ($Data.Length -gt 0) { $w.Write($Data) }
    Write-Be32 $w 0
    return , (Complete-Stream $ms $w)
}

function New-PngBytes([int]$Width, [int]$Height, [byte]$Depth, [byte]$Color, [byte[]]$Extra) {
    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    $w.Write([byte[]](0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A))

    $ihdrMs = New-ByteStream
    $ihdrW = New-Object System.IO.BinaryWriter($ihdrMs)
    Write-Be32 $ihdrW $Width
    Write-Be32 $ihdrW $Height
    $ihdrW.Write([byte[]]@($Depth, $Color, 0, 0, 0))
    $ihdr = Complete-Stream $ihdrMs $ihdrW

    $chunk = New-PngChunk 'IHDR' $ihdr
    $w.Write($chunk)
    if ($null -ne $Extra -and $Extra.Length -gt 0) { $w.Write($Extra) }
    $chunk = New-PngChunk 'IEND' ([byte[]]@())
    $w.Write($chunk)
    return , (Complete-Stream $ms $w)
}

# ---------- JPEG ----------

function New-JpegSof([int]$Width, [int]$Height, [byte]$Depth) {
    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    $w.Write([byte[]]@(0xFF, 0xC0))
    Write-Be16 $w 17
    $w.Write([byte]$Depth)
    Write-Be16 $w $Height
    Write-Be16 $w $Width
    $w.Write([byte]3)
    $w.Write([byte[]]@(1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0))
    return , (Complete-Stream $ms $w)
}

function New-JpegBytes([byte[]]$App1Payload) {
    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    $w.Write([byte[]]@(0xFF, 0xD8))
    if ($null -ne $App1Payload) {
        $w.Write([byte[]]@(0xFF, 0xE1))
        Write-Be16 $w (2 + $App1Payload.Length)
        $w.Write($App1Payload)
    }
    $sof = New-JpegSof 2 1 8
    $w.Write($sof)
    $w.Write([byte[]]@(0xFF, 0xD9))
    return , (Complete-Stream $ms $w)
}

# ---------- GIF / WebP / BMP / ICO / PSD / ISO BMFF ----------

function New-GifBytes([bool]$Transparent, [byte[]]$Comment) {
    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    $w.Write([System.Text.Encoding]::ASCII.GetBytes('GIF89a'))
    Write-Le16 $w 2
    Write-Le16 $w 1
    $w.Write([byte[]]@(0x00, 0, 0))
    if ($Transparent) {
        $w.Write([byte[]]@(0x21, 0xF9, 0x04, 0x01, 0, 0, 0, 0x00))
    }
    if ($null -ne $Comment -and $Comment.Length -gt 0) {
        $w.Write([byte[]]@(0x21, 0xFE, [byte]$Comment.Length))
        $w.Write($Comment)
        $w.Write([byte]0)
    }
    $w.Write([byte[]]@(0x2C))
    Write-Le16 $w 0
    Write-Le16 $w 0
    Write-Le16 $w 2
    Write-Le16 $w 1
    $w.Write([byte]0)
    $w.Write([byte[]]@(0x02, 0x01, 0x00, 0x00, 0x3B))
    return , (Complete-Stream $ms $w)
}

function New-WebpChunk([string]$Kind, [byte[]]$Data) {
    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    $w.Write([System.Text.Encoding]::ASCII.GetBytes($Kind))
    Write-Le32 $w $Data.Length
    $w.Write($Data)
    if (($Data.Length % 2) -eq 1) { $w.Write([byte]0) }
    return , (Complete-Stream $ms $w)
}

function New-WebpBytes([byte[]]$ExtraChunks) {
    $vp8lPayload = [byte[]]@(0x2F, 0x01, 0x00, 0x00, 0x10)
    $body = New-ByteStream
    $bw = New-Object System.IO.BinaryWriter($body)
    $bw.Write([System.Text.Encoding]::ASCII.GetBytes('WEBP'))
    $bw.Write((New-WebpChunk 'VP8L' $vp8lPayload))
    if ($null -ne $ExtraChunks -and $ExtraChunks.Length -gt 0) { $bw.Write($ExtraChunks) }
    $bodyBytes = Complete-Stream $body $bw

    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    $w.Write([System.Text.Encoding]::ASCII.GetBytes('RIFF'))
    Write-Le32 $w $bodyBytes.Length
    $w.Write($bodyBytes)
    return , (Complete-Stream $ms $w)
}

function New-BmpBytes([int]$Width, [int]$Height) {
    $bytes = New-Object byte[] 54
    $bytes[0] = 0x42
    $bytes[1] = 0x4D
    [byte[]]$b = Get-Le32Bytes 54
    [Array]::Copy($b, 0, $bytes, 2, 4)
    [Array]::Copy($b, 0, $bytes, 10, 4)
    [byte[]]$b = Get-Le32Bytes 40
    [Array]::Copy($b, 0, $bytes, 14, 4)
    [byte[]]$b = Get-Le32Bytes $Width
    [Array]::Copy($b, 0, $bytes, 18, 4)
    [byte[]]$b = Get-Le32Bytes $Height
    [Array]::Copy($b, 0, $bytes, 22, 4)
    $bytes[26] = 1
    $bytes[28] = 24
    return , $bytes
}

function New-IcoBytes {
    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    $w.Write([byte[]]@(0, 0, 1, 0, 1, 0, 2, 1, 0, 0))
    Write-Le16 $w 1
    Write-Le16 $w 32
    Write-Le32 $w 4
    Write-Le32 $w 22
    $w.Write([byte[]]@(0, 0, 0, 0))
    return , (Complete-Stream $ms $w)
}

function New-PsdBytes([int]$Width, [int]$Height) {
    $bytes = New-Object byte[] 26
    $bytes[0] = 0x38
    $bytes[1] = 0x42
    $bytes[2] = 0x50
    $bytes[3] = 0x53
    $bytes[4] = 0
    $bytes[5] = 1
    $bytes[12] = 0
    $bytes[13] = 3
    [byte[]]$b = @(0, 0, 0, 0, 0, 0, 0, 0)
    $b[0] = [byte](($Height -shr 24) -band 0xFF)
    $b[1] = [byte](($Height -shr 16) -band 0xFF)
    $b[2] = [byte](($Height -shr 8) -band 0xFF)
    $b[3] = [byte]($Height -band 0xFF)
    $b[4] = [byte](($Width -shr 24) -band 0xFF)
    $b[5] = [byte](($Width -shr 16) -band 0xFF)
    $b[6] = [byte](($Width -shr 8) -band 0xFF)
    $b[7] = [byte]($Width -band 0xFF)
    [Array]::Copy($b, 0, $bytes, 14, 8)
    $bytes[22] = 0
    $bytes[23] = 8
    $bytes[24] = 0
    $bytes[25] = 3
    return , $bytes
}

function New-IsoBox([string]$Kind, [byte[]]$Payload) {
    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    Write-Be32 $w (8 + $Payload.Length)
    $w.Write([System.Text.Encoding]::ASCII.GetBytes($Kind))
    if ($Payload.Length -gt 0) { $w.Write($Payload) }
    return , (Complete-Stream $ms $w)
}

function New-Ispe([int]$Width, [int]$Height) {
    $payload = [byte[]]@(0, 0, 0, 0,
        [byte](($Width -shr 24) -band 0xFF), [byte](($Width -shr 16) -band 0xFF),
        [byte](($Width -shr 8) -band 0xFF), [byte]($Width -band 0xFF),
        [byte](($Height -shr 24) -band 0xFF), [byte](($Height -shr 16) -band 0xFF),
        [byte](($Height -shr 8) -band 0xFF), [byte]($Height -band 0xFF))
    return , (New-IsoBox 'ispe' $payload)
}

function New-IsoImage([string]$Brand, [bool]$TwoIspe) {
    $ipcoPayload = New-Ispe 2 1
    if ($TwoIspe) { $ipcoPayload = [byte[]]($ipcoPayload + (New-Ispe 9 9)) }
    $ipco = New-IsoBox 'ipco' $ipcoPayload
    $iprp = New-IsoBox 'iprp' $ipco
    $meta = New-IsoBox 'meta' ([byte[]]@(0, 0, 0, 0) + $iprp)
    $ftypPayload = [System.Text.Encoding]::ASCII.GetBytes($Brand) +
        [byte[]]@(0, 0, 0, 0) +
        [System.Text.Encoding]::ASCII.GetBytes($Brand + 'mif1')
    $ftyp = New-IsoBox 'ftyp' ([byte[]]$ftypPayload)
    return , ([byte[]]($ftyp + $meta))
}

# ---------- TIFF / EXIF ----------

function New-TestEntry([int]$Tag, [int]$Type, [long]$Count, [byte[]]$Data, [bool]$Inline) {
    return @{ Tag = $Tag; Type = $Type; Count = $Count; Data = $Data; Inline = $Inline }
}

function Get-IfdSize($Entries) {
    $dataLength = 0
    foreach ($entry in $Entries) {
        if (-not $entry.Inline) { $dataLength += $entry.Data.Length }
    }
    return 2 + 12 * $Entries.Count + 4 + $dataLength
}

function Write-TiffIfd([System.IO.BinaryWriter]$Writer, [long]$Base, $Entries, [long]$NextPointer) {
    $count = $Entries.Count
    $dataBase = $Base + 2 + 12 * $count + 4
    $dataMs = New-ByteStream
    $dataW = New-Object System.IO.BinaryWriter($dataMs)

    Write-Le16 $Writer $count
    foreach ($entry in $Entries) {
        Write-Le16 $Writer $entry.Tag
        Write-Le16 $Writer $entry.Type
        Write-Le32 $Writer $entry.Count
        if ($entry.Inline) {
            $field = New-Object byte[] 4
            $length = [Math]::Min(4, $entry.Data.Length)
            [Array]::Copy([byte[]]$entry.Data, $field, $length)
            $Writer.Write($field)
        }
        else {
            Write-Le32 $Writer ($dataBase + $dataMs.Length)
            $dataW.Write([byte[]]$entry.Data)
        }
    }
    Write-Le32 $Writer $NextPointer
    $data = Complete-Stream $dataMs $dataW
    if ($data.Length -gt 0) { $Writer.Write($data) }
}

function New-TiffMinimal([int]$Width, [int]$Height, [long]$NextPointer) {
    $entries = @(
        (New-TestEntry 256 4 1 (Get-Le32Bytes $Width) $true),
        (New-TestEntry 257 4 1 (Get-Le32Bytes $Height) $true)
    )
    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    $w.Write([byte[]]@(0x49, 0x49, 0x2A, 0x00))
    Write-Le32 $w 8
    Write-TiffIfd $w 8 $entries $NextPointer
    return , (Complete-Stream $ms $w)
}

function New-TiffExif {
    $make = Get-AsciiZBytes 'Canon'
    $model = Get-AsciiZBytes 'EOS R6'
    $software = Get-AsciiZBytes 'Firmware 1.0'
    $lens = Get-AsciiZBytes 'RF24-70mm F2.8 L IS USM'
    $captured = Get-AsciiZBytes '2026:01:02 03:04:05'

    $ifd0 = New-Object System.Collections.ArrayList
    [void]$ifd0.Add((New-TestEntry 256 4 1 (Get-Le32Bytes 4032) $true))
    [void]$ifd0.Add((New-TestEntry 257 4 1 (Get-Le32Bytes 3024) $true))
    [void]$ifd0.Add((New-TestEntry 271 2 $make.Length $make $false))
    [void]$ifd0.Add((New-TestEntry 272 2 $model.Length $model $false))
    [void]$ifd0.Add((New-TestEntry 274 3 1 ([byte[]]@(6, 0)) $true))
    [void]$ifd0.Add((New-TestEntry 305 2 $software.Length $software $false))
    [void]$ifd0.Add((New-TestEntry 34665 4 1 (Get-Le32Bytes 0) $true))
    [void]$ifd0.Add((New-TestEntry 34853 4 1 (Get-Le32Bytes 0) $true))
    [void]$ifd0.Add((New-TestEntry 40962 4 1 (Get-Le32Bytes 4032) $true))
    [void]$ifd0.Add((New-TestEntry 40963 4 1 (Get-Le32Bytes 3024) $true))

    $exif = New-Object System.Collections.ArrayList
    [void]$exif.Add((New-TestEntry 33434 5 1 ([byte[]]@(1, 0, 0, 0, 125, 0, 0, 0)) $false))
    [void]$exif.Add((New-TestEntry 33437 5 1 ([byte[]]@(28, 0, 0, 0, 10, 0, 0, 0)) $false))
    [void]$exif.Add((New-TestEntry 34855 3 1 ([byte[]]@(100, 0)) $true))
    [void]$exif.Add((New-TestEntry 36867 2 $captured.Length $captured $false))
    [void]$exif.Add((New-TestEntry 37386 5 1 ([byte[]]@(0x5E, 0x01, 0, 0, 10, 0, 0, 0)) $false))
    [void]$exif.Add((New-TestEntry 40961 3 1 ([byte[]]@(1, 0)) $true))
    [void]$exif.Add((New-TestEntry 42036 2 $lens.Length $lens $false))

    $gps = New-Object System.Collections.ArrayList
    [void]$gps.Add((New-TestEntry 1 2 2 ([byte[]]@(0x4E, 0)) $true))
    [void]$gps.Add((New-TestEntry 2 5 3 ([byte[]]@(
        31, 0, 0, 0, 1, 0, 0, 0,
        13, 0, 0, 0, 1, 0, 0, 0,
        0x50, 0x13, 0, 0, 100, 0, 0, 0)) $false))
    [void]$gps.Add((New-TestEntry 3 2 2 ([byte[]]@(0x45, 0)) $true))
    [void]$gps.Add((New-TestEntry 4 5 3 ([byte[]]@(
        121, 0, 0, 0, 1, 0, 0, 0,
        28, 0, 0, 0, 1, 0, 0, 0,
        0xE4, 0x09, 0, 0, 100, 0, 0, 0)) $false))
    [void]$gps.Add((New-TestEntry 5 1 1 ([byte[]]@(0)) $true))
    [void]$gps.Add((New-TestEntry 6 5 1 ([byte[]]@(123, 0, 0, 0, 10, 0, 0, 0)) $false))

    $exifOffset = 8 + (Get-IfdSize $ifd0)
    $gpsOffset = $exifOffset + (Get-IfdSize $exif)
    $ifd0[6].Data = Get-Le32Bytes $exifOffset
    $ifd0[7].Data = Get-Le32Bytes $gpsOffset

    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    $w.Write([byte[]]@(0x49, 0x49, 0x2A, 0x00))
    Write-Le32 $w 8
    Write-TiffIfd $w 8 $ifd0 0
    Write-TiffIfd $w $exifOffset $exif 0
    Write-TiffIfd $w $gpsOffset $gps 0
    return , (Complete-Stream $ms $w)
}

function New-Cr2Bytes {
    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    $w.Write([byte[]]@(0x49, 0x49, 0x2A, 0x00))
    Write-Le32 $w 16
    $w.Write([System.Text.Encoding]::ASCII.GetBytes('CR'))
    $w.Write([byte[]]@(2, 0, 0, 0, 0, 0))
    $entries = @(
        (New-TestEntry 256 4 1 (Get-Le32Bytes 2) $true),
        (New-TestEntry 257 4 1 (Get-Le32Bytes 1) $true)
    )
    Write-TiffIfd $w 16 $entries 0
    return , (Complete-Stream $ms $w)
}

function New-RawMapBytes([byte[]]$Magic) {
    $ms = New-ByteStream
    $w = New-Object System.IO.BinaryWriter($ms)
    $w.Write($Magic)
    Write-Le32 $w 8
    $entries = @(
        (New-TestEntry 256 4 1 (Get-Le32Bytes 2) $true),
        (New-TestEntry 257 4 1 (Get-Le32Bytes 1) $true)
    )
    Write-TiffIfd $w 8 $entries 0
    return , (Complete-Stream $ms $w)
}

# ---------- 生成 ----------

Write-Host "Image Bench fixtures -> $OutDir"

$tiff = New-TiffExif

# valid: 每种格式的最小合法头部
Write-Fixture 'valid/sample.jpg' (New-JpegBytes $null)
Write-Fixture 'valid/sample.png' (New-PngBytes 2 1 8 6 $null)
Write-Fixture 'valid/sample.gif' (New-GifBytes $false $null)
Write-Fixture 'valid/sample.webp' (New-WebpBytes $null)
Write-Fixture 'valid/sample.tif' (New-TiffMinimal 2 1 0)
Write-Fixture 'valid/sample.bmp' (New-BmpBytes 2 1)
Write-Fixture 'valid/sample.ico' (New-IcoBytes)
Write-Fixture 'valid/sample.avif' (New-IsoImage 'avif' $false)
Write-Fixture 'valid/sample.heic' (New-IsoImage 'heic' $false)
Write-Fixture 'valid/sample.psd' (New-PsdBytes 2 1)
Write-Fixture 'valid/sample.svg' ([System.Text.Encoding]::UTF8.GetBytes(
    '<?xml version="1.0"?>' + "`n" + '<!-- fixture -->' + "`n" +
    '<svg xmlns="http://www.w3.org/2000/svg"></svg>' + "`n"))
Write-Fixture 'valid/sample.cr2' (New-Cr2Bytes)
Write-Fixture 'valid/sample.orf' (New-RawMapBytes ([byte[]]@(0x49, 0x49, 0x52, 0x4F)))
Write-Fixture 'valid/sample.rw2' (New-RawMapBytes ([byte[]]@(0x49, 0x49, 0x55, 0x00)))
Write-Fixture 'valid/sample.raf' ([byte[]](
    [System.Text.Encoding]::ASCII.GetBytes('FUJIFILMCCD-RAW 0201') + (New-Object byte[] 32)))

# meta: 元数据样本
$exifApp1 = [byte[]]([System.Text.Encoding]::ASCII.GetBytes("Exif`0`0") + $tiff)
Write-Fixture 'meta/jpeg_exif_gps.jpg' (New-JpegBytes $exifApp1)
Write-Fixture 'meta/jpeg_no_exif.jpg' (New-JpegBytes $null)
$badTiff = [byte[]]@(0x58, 0x58, 0, 0, 0, 0, 0, 0)
$badApp1 = [byte[]]([System.Text.Encoding]::ASCII.GetBytes("Exif`0`0") + $badTiff)
Write-Fixture 'meta/jpeg_corrupt_exif.jpg' (New-JpegBytes $badApp1)

$textChunk = New-PngChunk 'tEXt' ([byte[]](
    [System.Text.Encoding]::ASCII.GetBytes('Software') + [byte[]]@(0) +
    [System.Text.Encoding]::ASCII.GetBytes('Firmware 1.0')))
$exifChunk = New-PngChunk 'eXIf' $tiff
Write-Fixture 'meta/png_exif_text.png' (New-PngBytes 2 1 8 6 ([byte[]]($textChunk + $exifChunk)))

$iccChunk = New-PngChunk 'iCCP' ([byte[]](
    [System.Text.Encoding]::ASCII.GetBytes('icc') + [byte[]]@(0, 0) + (New-Object byte[] 16)))
$xmpChunk = New-PngChunk 'tEXt' ([byte[]](
    [System.Text.Encoding]::ASCII.GetBytes('XML:com.adobe.xmp') + [byte[]]@(0) +
    [System.Text.Encoding]::ASCII.GetBytes('<x:xmpmeta/>')))
Write-Fixture 'meta/png_icc_xmp.png' (New-PngBytes 2 1 8 6 ([byte[]]($iccChunk + $xmpChunk)))

$webpExif = New-WebpChunk 'EXIF' ([byte[]](
    [System.Text.Encoding]::ASCII.GetBytes("Exif`0`0") + $tiff))
Write-Fixture 'meta/webp_exif.webp' (New-WebpBytes $webpExif)
Write-Fixture 'meta/tiff_exif.tif' $tiff
Write-Fixture 'meta/gif_comment.gif' (New-GifBytes $false ([System.Text.Encoding]::ASCII.GetBytes('fixture gif comment')))

# spoofed: 扩展名造假
$png = New-PngBytes 2 1 8 6 $null
$jpg = New-JpegBytes $null
$webp = New-WebpBytes $null
Write-Fixture 'spoofed/png_as_jpg.jpg' $png
Write-Fixture 'spoofed/jpeg_as_png.png' $jpg
Write-Fixture 'spoofed/webp_as_gif.gif' $webp
Write-Fixture 'spoofed/no_extension' $png
Write-Fixture 'spoofed/double_ext.png.jpg' $png
Write-Fixture 'spoofed/uppercase.JPG' $jpg

# damaged: 损坏 / 截断 / 越界
Write-Fixture 'damaged/empty.bin' ([byte[]]@())
Write-Fixture 'damaged/tiny.bin' ([byte[]]@(0x41, 0x42))
Write-Fixture 'damaged/random.bin' ([byte[]](1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16))
Write-Fixture 'damaged/png_truncated_prefix.png' ([byte[]]@(0x89, 0x50, 0x4E, 0x47))
Write-Fixture 'damaged/png_signature_only.png' ([byte[]]@(0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A))
Write-Fixture 'damaged/png_bad_ihdr_length.png' ([byte[]](
    [byte[]]@(0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A) +
    [byte[]]@(0x7F, 0xFF, 0xFF, 0xFF) +
    [System.Text.Encoding]::ASCII.GetBytes('IHDR') +
    (New-Object byte[] 8)))
Write-Fixture 'damaged/cyclic_ifd.tif' (New-TiffMinimal 2 1 8)
Write-Fixture 'damaged/multiple_ispe.avif' (New-IsoImage 'avif' $true)
$truncatedGif = [byte[]]([System.Text.Encoding]::ASCII.GetBytes('GIF89a') +
    [byte[]]@(2, 0, 1, 0, 0, 0, 0, 0x21))
Write-Fixture 'damaged/gif_truncated.gif' $truncatedGif

# paths: 中文名、空格、特殊字符、深层、长路径
$cnDir = ([char]0x4E2D).ToString() + [char]0x6587 + ' ' + [char]0x540D + [char]0x79F0
$cnName = [char]0x56FE + [char]0x7247 + ' ' + [char]0x7A7A + [char]0x683C + '.png'
Write-Fixture ([System.IO.Path]::Combine('paths', $cnDir, $cnName)) $png
Write-Fixture ([System.IO.Path]::Combine('paths', $cnDir, 'a+b&c(d).png')) $png
Write-Fixture ([System.IO.Path]::Combine('paths', 'deep', 'l1', 'l2', 'l3', 'l4', 'l5', 'l6', 'l7', 'l8', 'l9', 'file.png')) $png

$longDir = [System.IO.Path]::Combine($OutDir, 'paths', 'long')
New-Item -ItemType Directory -Path $longDir -Force | Out-Null
$nameLength = 240 - $longDir.Length - 1 - 4
if ($nameLength -lt 8) { $nameLength = 8 }
if ($nameLength -gt 200) { $nameLength = 200 }
if (($longDir.Length + 1 + $nameLength) -gt 250) {
    Write-Warning ("跳过长路径夹具：基础路径已有 {0} 字符，接近 MAX_PATH。" -f $longDir.Length)
}
else {
    $longName = ('L' * $nameLength) + '.png'
    Write-Fixture ([System.IO.Path]::Combine('paths', 'long', $longName)) $png
}

# many: --max-files 截断
for ($i = 1; $i -le 10; $i++) {
    $name = '{0:D2}.png' -f $i
    Write-Fixture ([System.IO.Path]::Combine('many', $name)) $png
}

# ---------- manifest ----------

$rows = New-Object System.Collections.ArrayList
[void]$rows.Add("# rel_path`tbytes`tsha256`tmtime_utc")
$files = Get-ChildItem -LiteralPath $OutDir -Recurse -File | Sort-Object FullName
$total = 0L
foreach ($file in $files) {
    if ($file.Name -eq 'manifest.tsv') { continue }
    $relative = $file.FullName.Substring($OutDir.Length + 1).Replace('\', '/')
    $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $mtime = $file.LastWriteTimeUtc.ToString('yyyy-MM-ddTHH:mm:ssZ',
        [System.Globalization.CultureInfo]::InvariantCulture)
    [void]$rows.Add(("{0}`t{1}`t{2}`t{3}" -f $relative, $file.Length, $hash, $mtime))
    $total += $file.Length
}

$manifestPath = [System.IO.Path]::Combine($OutDir, 'manifest.tsv')
$text = ($rows -join "`n") + "`n"
$utf8 = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($manifestPath, $text, $utf8)

Write-Host ("Generated {0} files, {1} bytes; manifest: {2}" -f $files.Count, $total, $manifestPath)
