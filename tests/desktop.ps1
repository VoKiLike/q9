$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$exe=(Resolve-Path release\Q9\Q9.exe).Path
if(Get-Process Q9 -ErrorAction SilentlyContinue){throw 'Use a clean session without another Q9 process.'}
$p=Start-Process -FilePath $exe -ArgumentList '--tray' -WindowStyle Hidden -PassThru
try{
    Start-Sleep -Seconds 2
    $p.Refresh()
    if($p.HasExited){throw "Unexpected exit $($p.ExitCode)"}
    $cpu=$p.TotalProcessorTime
    Start-Sleep -Seconds 2
    $p.Refresh()
    Write-Output "Tray working set MiB $([math]::Round($p.WorkingSet64/1MB,1)), private MiB $([math]::Round($p.PrivateMemorySize64/1MB,1)), 2s CPU ms $(($p.TotalProcessorTime-$cpu).TotalMilliseconds)"
    $second=Start-Process -FilePath $exe -WindowStyle Hidden -PassThru
    if(!($second.WaitForExit(4000)) -or $second.ExitCode -ne 0){throw 'Second instance failed'}
    for($i=0;$i -lt 30;$i++){
        Start-Sleep -Milliseconds 120
        $p.Refresh()
        if($p.MainWindowHandle -ne 0 -and $p.MainWindowTitle.StartsWith("Q9")){break}
    }
    if($p.MainWindowHandle -eq 0){throw 'Settings did not open'}
    $window=[Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle)
    $buttons=@{}
    foreach($name in 'Demo','Fix','Commas','Run','Zoom','Minimize','Close','ExitApp'){
        $cond=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::AutomationIdProperty,$name)
        $element=$window.FindFirst([Windows.Automation.TreeScope]::Descendants,$cond)
        if(!$element){throw "Control missing $name"}
        $buttons[$name]=$element
    }
    $states=$window.GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern)
    foreach($state in 'Maximized','Normal','Minimized'){
        $id=if($state -eq 'Minimized'){'Minimize'}else{'Zoom'}
        $buttons[$id].GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
        Start-Sleep -Milliseconds 450
        if($states.Current.WindowVisualState.ToString() -ne $state){throw "Unexpected window state, expected $state"}
    }
    $states.SetWindowVisualState([Windows.Automation.WindowVisualState]::Normal)
    Start-Sleep -Milliseconds 350
    $buttons['ExitApp'].GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    if(!$p.WaitForExit(5000) -or $p.ExitCode){throw 'Exit failed'}
    Write-Output 'Tray, singleton, main window, maximize, restore, minimize, clean exit PASS'
}finally{
    if(!$p.HasExited){$p.Kill()}
}
