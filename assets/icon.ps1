$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$image=[Drawing.Bitmap]::new("$PSScriptRoot\Fadely.png")
$left=$image.Width; $top=$image.Height; $right=$bottom=0
for($y=0;$y -lt $image.Height;$y+=3){
 for($x=0;$x -lt $image.Width;$x+=3){
  if($image.GetPixel($x,$y).A -gt 180){
   $left=[Math]::Min($left,$x);$top=[Math]::Min($top,$y)
   $right=[Math]::Max($right,$x);$bottom=[Math]::Max($bottom,$y)
  }
 }
}
$side=[Math]::Max($right-$left,$bottom-$top)+14
$rect=[Drawing.Rectangle]::new(($left+$right-$side)/2,($top+$bottom-$side)/2,$side,$side)
$sizes=16,20,24,32,40,48,64,128,256
$writer=[IO.BinaryWriter]::new([IO.File]::Create("$PSScriptRoot\Fadely.ico"))
$writer.Write([uint16]0);$writer.Write([uint16]1);$writer.Write([uint16]$sizes.Count)
$offset=6+16*$sizes.Count
$frames=@()
foreach($n in $sizes){
 $b=[Drawing.Bitmap]::new($n,$n)
 $g=[Drawing.Graphics]::FromImage($b)
 $g.InterpolationMode='HighQualityBicubic';$g.PixelOffsetMode='HighQuality'
 $g.DrawImage($image,[Drawing.Rectangle]::new(0,0,$n,$n),$rect,[Drawing.GraphicsUnit]::Pixel)
 $stream=[IO.MemoryStream]::new();$b.Save($stream,[Drawing.Imaging.ImageFormat]::Png)
 $writer.Write([byte]($n%256));$writer.Write([byte]($n%256));$writer.Write([uint16]0)
 $writer.Write([uint16]1);$writer.Write([uint16]32);$writer.Write([int]$stream.Length);$writer.Write([int]$offset)
 $offset+=$stream.Length;$frames+=,($stream.ToArray())
 $stream.Dispose();$g.Dispose();$b.Dispose()
}
foreach($frame in $frames){$writer.Write([byte[]]$frame)}
$writer.Dispose();$image.Dispose()
