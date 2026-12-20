$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
& .\build.ps1 -Tests
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:exe /platform:x64 /codepage:65001 /r:System.Windows.Forms.dll /r:System.Drawing.dll /out:target\q9-tests\InputTest.exe tests\InputTest.cs
if($LASTEXITCODE){throw 'Compile error'}
& .\target\q9-tests\InputTest.exe
if($LASTEXITCODE){throw "Failed tests: $LASTEXITCODE"}
