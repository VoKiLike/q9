$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
$key='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{09DAE0E2-415D-4190-B48A-26869DBBAF91}_is1'
if(Test-Path $key){throw 'Q9 already installed. Use a clean test account.'}
$dir=Join-Path ([IO.Path]::GetTempPath()) ("Q9-Install-Test-"+[guid]::NewGuid().ToString('N'))
if(Test-Path -LiteralPath $dir){throw 'Unexpected directory'}
$setup=(Resolve-Path .\release\Q9-0.13.1-setup-x64.exe).Path
$p=Start-Process -FilePath $setup -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOICONS /DIR=""$dir""" -WindowStyle Hidden -Wait -PassThru
if($p.ExitCode){throw "Setup failed $($p.ExitCode)"}
try{
    $root=(Resolve-Path release\Q9).Path
    Get-ChildItem $root -File -Recurse | ForEach-Object {
        $rel=$_.FullName.Substring($root.Length+1)
        if((Get-FileHash -LiteralPath $_.FullName).Hash -ne (Get-FileHash -LiteralPath (Join-Path $dir $rel)).Hash){throw "File mismatch $rel"}
    }
    Push-Location $dir
    try{& .\rusklm.exe info; if($LASTEXITCODE){throw 'CLI failed'}}finally{Pop-Location}
}finally{
    $uninstall=Join-Path $dir 'unins000.exe'
    if(Test-Path -LiteralPath $uninstall){
        $p=Start-Process -FilePath $uninstall -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -WindowStyle Hidden -Wait -PassThru
        if($p.ExitCode){throw "Uninstall failed $($p.ExitCode)"}
    }
}
if((Test-Path $key) -or (Test-Path (Join-Path $dir 'Q9.exe'))){throw 'Uninstall incomplete'}
Write-Output 'Installer roundtrip PASS'
