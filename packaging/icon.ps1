$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationCore,WindowsBase
$shape=[Windows.Media.Geometry]::Parse((Get-Content -Raw assets/Q9.path))
$sizes=@(16,20,24,32,40,48,64,96,128,256)
$stream=[IO.MemoryStream]::new()
$writer=[IO.BinaryWriter]::new($stream)
$writer.Write([int16]0)
$writer.Write([int16]1)
$writer.Write([int16]$sizes.Count)
$frames=@()
$offset=6+16*$sizes.Count
foreach($size in $sizes){
    $v=[Windows.Media.DrawingVisual]::new()
    $ctx=$v.RenderOpen()
    $ctx.PushTransform([Windows.Media.ScaleTransform]::new($size/84,$size/84))
    $ctx.DrawRoundedRectangle([Windows.Media.Brushes]::Black,$null,[Windows.Rect]::new(0,0,84,84),16,16)
    $ctx.PushTransform([Windows.Media.TranslateTransform]::new(10,11))
    $ctx.DrawGeometry([Windows.Media.Brushes]::White,$null,$shape)
    $ctx.Close()
    $frame=[Windows.Media.Imaging.RenderTargetBitmap]::new($size,$size,96,96,[Windows.Media.PixelFormats]::Pbgra32)
    $frame.Render($v)
    $enc=[Windows.Media.Imaging.PngBitmapEncoder]::new()
    $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($frame))
    $ms=[IO.MemoryStream]::new()
    $enc.Save($ms)
    $frames+=,$ms.ToArray()
    $writer.Write([byte]($size%256))
    $writer.Write([byte]($size%256))
    $writer.Write([int16]0)
    $writer.Write([int16]1)
    $writer.Write([int16]32)
    $writer.Write([int]$ms.Length)
    $writer.Write([int]$offset)
    $offset+=$ms.Length
}
foreach($frame in $frames){$writer.Write([byte[]]$frame)}
[IO.File]::WriteAllBytes((Join-Path $pwd 'assets\Q9.ico'),$stream.ToArray())
$writer.Dispose()
