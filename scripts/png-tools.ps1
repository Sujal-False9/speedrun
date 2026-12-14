#requires -Version 5
<#
.SYNOPSIS
  Helpers for comparing renders with the Electron reference screenshots.
.EXAMPLE
  ./scripts/png-tools.ps1 -Pixel reference/rune/launcher/launcher-root-empty-dark.png 5,5
  ./scripts/png-tools.ps1 -Crop a.png,b.png -Rect 60,230,700,120 -Zoom 2 -Out crop.png
#>
param(
  [string]$Pixel,
  [int[]]$At,
  [string[]]$Crop,
  [string[]]$Diff,
  [int[]]$Rect,
  [double]$Zoom = 1,
  [string]$Out
)
Add-Type -AssemblyName System.Drawing

function Open-Bitmap([string]$p) {
  $full = (Resolve-Path $p).Path
  $bytes = [IO.File]::ReadAllBytes($full)
  $ms = New-Object IO.MemoryStream (, $bytes)
  return New-Object Drawing.Bitmap $ms
}

if ($Pixel) {
  $b = Open-Bitmap $Pixel
  $c = $b.GetPixel($At[0], $At[1])
  "{0}x{1} pixel({2},{3}) = A{4} R{5} G{6} B{7}" -f $b.Width, $b.Height, $At[0], $At[1], $c.A, $c.R, $c.G, $c.B
  $b.Dispose()
  return
}

if ($Diff) {
  # Amplified absolute difference of two same-size PNGs, and a score. Pixels off by more than 24 are blue.
  Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @"
using System; using System.Drawing; using System.Drawing.Imaging;
public static class PngDiff {
  public static string Run(Bitmap a, Bitmap b, string outPath) {
    int w = a.Width, h = a.Height;
    var r = new Bitmap(w, h, PixelFormat.Format32bppArgb);
    var ra = a.LockBits(new Rectangle(0,0,w,h), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
    var rb = b.LockBits(new Rectangle(0,0,w,h), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
    var rr = r.LockBits(new Rectangle(0,0,w,h), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
    var pa = new byte[ra.Stride*h]; var pb = new byte[rb.Stride*h]; var pr = new byte[rr.Stride*h];
    System.Runtime.InteropServices.Marshal.Copy(ra.Scan0, pa, 0, pa.Length);
    System.Runtime.InteropServices.Marshal.Copy(rb.Scan0, pb, 0, pb.Length);
    long sum = 0; int diff = 0;
    for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
      int i = y*ra.Stride + x*4; int d = 0;
      for (int c = 0; c < 4; c++) d = Math.Max(d, Math.Abs(pa[i+c]-pb[i+c]));
      sum += d; if (d > 24) diff++;
      byte v = (byte)Math.Min(255, d*3);
      pr[i] = v; pr[i+1] = v; pr[i+2] = v; pr[i+3] = 255;
      if (d > 24) { pr[i] = 255; pr[i+1] = 80; pr[i+2] = 40; }
    }
    System.Runtime.InteropServices.Marshal.Copy(pr, 0, rr.Scan0, pr.Length);
    a.UnlockBits(ra); b.UnlockBits(rb); r.UnlockBits(rr);
    r.Save(outPath, ImageFormat.Png);
    return string.Format("mean {0:F3}  pixels over 24: {1} ({2:F2}%)", sum/(double)(w*h), diff, 100.0*diff/(w*h));
  }
}
"@
  $ba = Open-Bitmap $Diff[0]; $bb = Open-Bitmap $Diff[1]
  [PngDiff]::Run($ba, $bb, (Join-Path (Get-Location) $Out))
  return
}

if ($Crop) {
  # Stack the same rectangle of each image vertically, each on a white backdrop, scaled by -Zoom.
  $x, $y, $w, $h = $Rect
  $zw = [int]($w * $Zoom); $zh = [int]($h * $Zoom)
  $canvas = New-Object Drawing.Bitmap $zw, ($zh * $Crop.Count + 4 * ($Crop.Count - 1))
  $g = [Drawing.Graphics]::FromImage($canvas)
  $g.Clear([Drawing.Color]::FromArgb(255, 255, 0, 255))
  $g.InterpolationMode = 'NearestNeighbor'
  $g.PixelOffsetMode = 'Half'
  for ($i = 0; $i -lt $Crop.Count; $i++) {
    $b = Open-Bitmap $Crop[$i]
    $top = $i * ($zh + 4)
    $g.FillRectangle([Drawing.Brushes]::White, 0, $top, $zw, $zh)
    $g.DrawImage($b, (New-Object Drawing.Rectangle 0, $top, $zw, $zh), $x, $y, $w, $h, [Drawing.GraphicsUnit]::Pixel)
    $b.Dispose()
  }
  $canvas.Save((Join-Path (Get-Location) $Out), [Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $canvas.Dispose()
}

