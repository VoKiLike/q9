param([Parameter(Mandatory=$true)][string]$Exe)
$ErrorActionPreference='Stop'
if(Get-Process Q9,Q9Panel -ErrorAction SilentlyContinue){throw 'Use an isolated session'}
$p=Start-Process -FilePath (Resolve-Path $Exe) -ArgumentList '--tray' -WindowStyle Hidden -PassThru
function Measure-Q9Resources([string]$Phase){
    $apps=@(Get-Process Q9,Q9Panel -ErrorAction SilentlyContinue)
    $start=($apps|Measure-Object -Property CPU -Sum).Sum
    Start-Sleep -Seconds 4
    $apps|ForEach-Object {$_.Refresh()}
    [pscustomobject]@{
        Phase=$Phase
        Processes=$apps.Count
        WorkingMiB=[Math]::Round(($apps|Measure-Object WorkingSet64 -Sum).Sum / 1MB,1)
        PrivateMiB=[Math]::Round(($apps|Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB,1)
        CpuMs=[Math]::Round(1000*(($apps|Measure-Object CPU -Sum).Sum-$start),1)
    }
}
try{
    Start-Sleep -Seconds 2
    if($p.HasExited){throw "Startup failed $($p.ExitCode)"}
    Measure-Q9Resources Tray
    $second=Start-Process -FilePath (Resolve-Path $Exe) -WindowStyle Hidden -PassThru
    if(!$second.WaitForExit(5000)){throw "Singleton failed"}
    Start-Sleep -Seconds 2
    Measure-Q9Resources Open
    $panel=Get-Process Q9Panel -ErrorAction SilentlyContinue
    if($panel){$panel.CloseMainWindow()|Out-Null;$panel.WaitForExit(3000)|Out-Null}
    else{$p.CloseMainWindow()|Out-Null}
    Start-Sleep -Seconds 2
    Measure-Q9Resources Hidden
}finally{
    if(!$p.HasExited){$p.Kill();$p.WaitForExit()}
}
