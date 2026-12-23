param([string]$Previous)
$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
$key='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{09DAE0E2-415D-4190-B48A-26869DBBAF91}_is1'
if(Test-Path $key){throw 'Q9 already installed. Use a clean test account.'}
$dir=Join-Path ([IO.Path]::GetTempPath()) ("Q9-Install-Test-"+[guid]::NewGuid().ToString('N'))
if(Test-Path -LiteralPath $dir){throw 'Unexpected directory'}
if(Get-Process Q9,Q9Panel -ErrorAction SilentlyContinue){throw 'Use a clean session without Q9'}
$config=Join-Path $env:LOCALAPPDATA 'QBiX\Q9\settings.json'
$before=if(Test-Path $config){(Get-FileHash $config).Hash}else{'absent'}
if($Previous){
    $p=Start-Process -FilePath (Resolve-Path $Previous) -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOICONS /DIR=""$dir""" -WindowStyle Hidden -Wait -PassThru
    if($p.ExitCode -or !(Test-Path "$dir\Q9.exe")){throw 'Previous installation failed'}
    Set-Content "$dir\preserve-test.txt" 'not managed by installer'
}
$setup=(Resolve-Path .\release\Q9-1.1.0-setup-x64.exe).Path
$arguments=if($Previous){'/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOICONS /Q9UPDATE=2'}else{"/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOICONS /DIR=""$dir"""}
$p=Start-Process -FilePath $setup -ArgumentList $arguments -WindowStyle Hidden -Wait -PassThru
if($p.ExitCode){throw "Setup failed $($p.ExitCode)"}
try{
    if($Previous -and !(Test-Path "$dir\preserve-test.txt")){throw 'Unmanaged file lost'}
    $after=if(Test-Path $config){(Get-FileHash $config).Hash}else{'absent'}
    if($before -ne $after){throw 'Settings changed during upgrade'}
    if((Get-ItemProperty $key).DisplayVersion -ne '1.1.0'){throw 'Incorrect installed version'}
    $root=(Resolve-Path release\Q9).Path
    Get-ChildItem $root -File -Recurse | ForEach-Object {
        $rel=$_.FullName.Substring($root.Length+1)
        if((Get-FileHash -LiteralPath $_.FullName).Hash -ne (Get-FileHash -LiteralPath (Join-Path $dir $rel)).Hash){throw "File mismatch $rel"}
    }
    Push-Location $dir
    try{& .\rusklm.exe info; if($LASTEXITCODE){throw 'CLI failed'}}finally{Pop-Location}
}finally{
    if(Test-Path -LiteralPath "$dir\preserve-test.txt"){Remove-Item -LiteralPath "$dir\preserve-test.txt"}
    $uninstall=Join-Path $dir 'unins000.exe'
    if(Test-Path -LiteralPath $uninstall){
        $p=Start-Process -FilePath $uninstall -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -WindowStyle Hidden -Wait -PassThru
        if($p.ExitCode){throw "Uninstall failed $($p.ExitCode)"}
    }
}
if((Test-Path $key) -or (Test-Path (Join-Path $dir 'Q9.exe'))){throw 'Uninstall incomplete'}
Write-Output 'Installer roundtrip PASS'
