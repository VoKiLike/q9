$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
& .\build.ps1 -Tests
if(!$Q9Python){$Q9Python='python.exe'}
& $Q9Python tests/panel.py
if($LASTEXITCODE){throw 'Desktop integration test failed'}
