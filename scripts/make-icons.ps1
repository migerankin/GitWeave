# 生成 GitWeave 应用图标（PNG + ICO），无第三方依赖。
# 用法：powershell -ExecutionPolicy Bypass -File scripts\make-icons.ps1

Add-Type -AssemblyName System.Drawing

$outDir = Join-Path $PSScriptRoot '..\src-tauri\icons'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

function New-IconBitmap([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.Clear([System.Drawing.Color]::Transparent)

    $accent = [System.Drawing.Color]::FromArgb(255, 47, 111, 224)
    $brush = New-Object System.Drawing.SolidBrush($accent)
    $pad = [single]($size * 0.05)
    $radius = [single]($size * 0.2)
    $w = [single]($size - 2 * $pad)
    $d = [single](2 * $radius)
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path.AddArc($pad, $pad, $d, $d, 180, 90)
    $path.AddArc($pad + $w - $d, $pad, $d, $d, 270, 90)
    $path.AddArc($pad + $w - $d, $pad + $w - $d, $d, $d, 0, 90)
    $path.AddArc($pad, $pad + $w - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    $g.FillPath($brush, $path)

    $white = [System.Drawing.Color]::White
    $penWidth = [single]([Math]::Max(1.0, $size * 0.05))
    $pen = New-Object System.Drawing.Pen($white, $penWidth)
    $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round

    $r = [single]($size * 0.085)
    $left = [single]($size * 0.31)
    $right = [single]($size * 0.69)
    $top = [single]($size * 0.29)
    $bottom = [single]($size * 0.71)

    $g.DrawLine($pen, $left, $top + $r, $size * 0.5, $bottom - $r)
    $g.DrawLine($pen, $right, $top + $r, $size * 0.5, $bottom - $r)

    $fill = New-Object System.Drawing.SolidBrush($white)
    $g.FillEllipse($fill, $left - $r, $top - $r, 2 * $r, 2 * $r)
    $g.FillEllipse($fill, $right - $r, $top - $r, 2 * $r, 2 * $r)
    $g.FillEllipse($fill, $size * 0.5 - $r, $bottom - $r, 2 * $r, 2 * $r)

    $pen.Dispose()
    $fill.Dispose()
    $brush.Dispose()
    $g.Dispose()
    return $bmp
}

$sizes = @(16, 24, 32, 48, 64, 128, 256)
$png = @{}

foreach ($s in $sizes) {
    $bmp = New-IconBitmap $s
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $png[$s] = $ms.ToArray()
    $ms.Dispose()
    $bmp.Dispose()
}

[System.IO.File]::WriteAllBytes((Join-Path $outDir '32x32.png'), $png[32])
[System.IO.File]::WriteAllBytes((Join-Path $outDir '128x128.png'), $png[128])
[System.IO.File]::WriteAllBytes((Join-Path $outDir '128x128@2x.png'), $png[256])
[System.IO.File]::WriteAllBytes((Join-Path $outDir 'icon.png'), $png[256])

# 组装 ICO（每个图像以 PNG 形式内嵌，Vista 及以上系统支持）
$ms = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter($ms)
$bw.Write([UInt16]0)
$bw.Write([UInt16]1)
$bw.Write([UInt16]$sizes.Count)

$offset = 6 + 16 * $sizes.Count
foreach ($s in $sizes) {
    $data = $png[$s]
    $dim = [byte]$(if ($s -ge 256) { 0 } else { $s })
    $bw.Write($dim)
    $bw.Write($dim)
    $bw.Write([byte]0)
    $bw.Write([byte]0)
    $bw.Write([UInt16]1)
    $bw.Write([UInt16]32)
    $bw.Write([UInt32]$data.Length)
    $bw.Write([UInt32]$offset)
    $offset += $data.Length
}
foreach ($s in $sizes) {
    $bw.Write($png[$s])
}
$bw.Flush()
[System.IO.File]::WriteAllBytes((Join-Path $outDir 'icon.ico'), $ms.ToArray())
$bw.Dispose()
$ms.Dispose()

Write-Host "图标已生成到 $outDir"
