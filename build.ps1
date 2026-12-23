param([switch]$Tests,[switch]$Package,[string]$Iscc="ISCC.exe")
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
if($Tests -and $Package){throw "Test binaries cannot be packaged"}
$target=if($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{'target'}
$stage=if($Tests){'target\q9-tests'}else{'release\Q9'}
$flags=@('build','--workspace','--locked','--release')
if($Tests){$flags+='--features';$flags+='q9-desktop/test-input'}
& cargo @flags
if($LASTEXITCODE){throw 'Cargo build failed'}
New-Item -ItemType Directory -Force $stage,"$stage\data","$stage\fonts","$stage\licenses" | Out-Null
foreach($file in 'Q9.exe','Q9Panel.exe','q9_native.dll','rusklm.exe'){
    Copy-Item "$target\release\$file" $stage -Force
}
Copy-Item data\words.bin,data\model.bin "$stage\data" -Force
foreach($file in 'Unbounded-400.ttf','unbounded.ttf','q9slavonic.ttf','pressstart2p.ttf'){
    Copy-Item "assets\fonts\$file" "$stage\fonts" -Force
}
Copy-Item licenses\*.txt "$stage\licenses" -Force
Copy-Item README.md,README.ru.md,NOTICE.md,LICENSE $stage -Force
if($Package){
    & $Iscc /Q packaging\Q9.iss
    if($LASTEXITCODE){throw 'ISCC failed'}
    Compress-Archive release\Q9 release\Q9-1.1.0-portable-x64.zip -Force
    & .\packaging\source.ps1
    Get-FileHash release\Q9-1.1.0-*.exe,release\Q9-1.1.0-*.zip | ForEach-Object {"$($_.Hash.ToLowerInvariant())  $(Split-Path $_.Path -Leaf)"} | Set-Content release\SHA256SUMS.txt -Encoding ascii
}
Write-Output (Resolve-Path "$stage\Q9.exe")
