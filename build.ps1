param([switch]$Tests,[switch]$Package,[string]$Iscc="ISCC.exe")
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression
Set-Location $PSScriptRoot
$framework="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
$target=if($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{'target'}
$stage=if($Tests){'target\q9-tests'}else{'release\Q9'}
New-Item -ItemType Directory -Force $stage,"$stage\data","$stage\fonts","$stage\licenses" | Out-Null
& cargo build --locked --release
if($LASTEXITCODE){throw 'Cargo build failed'}
Copy-Item "$target\release\q9_native.dll","$target\release\rusklm.exe" $stage -Force
Copy-Item data\words.bin,data\model.bin "$stage\data" -Force
# WPF may keep a font mapped after a test. Avoid rewriting identical files.
foreach($font in Get-ChildItem assets\fonts\*.ttf){
    if($font.Name -in 'Onest-400.ttf','Onest-600.ttf','ruslandisplay.ttf'){continue}
    $path=Join-Path "$stage\fonts" $font.Name
    if(!(Test-Path -LiteralPath $path) -or
       (Get-FileHash -LiteralPath $path).Hash -ne (Get-FileHash -LiteralPath $font.FullName).Hash){
        Copy-Item -LiteralPath $font.FullName -Destination $path -Force
    }
}
Copy-Item licenses\*.txt "$stage\licenses" -Force
foreach($file in 'README.md','README.ru.md','NOTICE.md','LICENSE'){if(Test-Path $file){Copy-Item $file $stage -Force}}
$refs=@('System','System.Core','System.Windows.Forms','System.Drawing','System.Web.Extensions','System.Xaml','WPF\PresentationFramework','WPF\WindowsBase','WPF\PresentationCore','WPF\UIAutomationClient','WPF\UIAutomationTypes') | ForEach-Object { "/r:$framework\$_.dll" }
$opts=@('/nologo','/target:winexe','/platform:x64','/optimize+','/codepage:65001','/win32manifest:desktop\app.manifest','/win32icon:assets\Q9.ico','/resource:desktop\Window.xaml,Window.xaml','/resource:assets\Q9.path,Q9.path',"/out:$stage\Q9.exe")
if($Tests){$opts+='/define:TEST_INPUT'}
& "$framework\csc.exe" @opts @refs desktop\*.cs
if($LASTEXITCODE){throw 'C# compile failed'}
if($Package){
    if($Tests){throw 'No test builds in release'}
    & $Iscc /Q packaging\Q9.iss
    if($LASTEXITCODE){throw 'ISCC failed'}
    Compress-Archive release\Q9 release\Q9-0.13.1-portable-x64.zip -Force
    & .\packaging\source.ps1
    Get-FileHash release\*.exe,release\*.zip | ForEach-Object {"$($_.Hash.ToLowerInvariant())  $(Split-Path $_.Path -Leaf)"} | Set-Content release\SHA256SUMS.txt -Encoding ascii
}
Write-Output (Resolve-Path "$stage\Q9.exe")
