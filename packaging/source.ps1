# Explicit allowlist keeps local test state, embeddings for training, caches,
# foreign checkout files and user paths out of the public source archive.
$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root=(Get-Location).Path
New-Item -ItemType Directory -Force (Join-Path $root 'release') | Out-Null
$out=Join-Path $root 'release\Q9-1.1.0-source.zip'
$files=@('AGENTS.md','agent.md','Cargo.toml','Cargo.lock','build.ps1','.gitattributes','.gitignore','.clang-format','README.md','README.ru.md','NOTICE.md','LICENSE','data\model.bin','data\trigrams.bin','data\ranker.bin','data\gate.bin','data\variants.bin','tools\train_gate.py','tools\variants.py','tools\gate_data.py','tools\adapt_ranker.py','tools\diagnose.py','tools\holdout.py','tools\train_comma.py','tools\train_ranker.py','tools\morphology.py','tools\make_pairs.py','data\words.bin','tools\expand_corpus.py','tools\prepare_eval.py','tools\benchmark_q9.py','tools\evaluate.py','tools\verify_model.py','tools\prepare_q9.py','tools\rusk_model.py','tools\build_dict.py')
$files+=@('tools\layout_sound.py','tools\train_layout.py','data\layout.bin','tools\fetch_corpus.py','tools\make_corpus.py')
foreach($part in 'agent','core','desktop','docs','licenses','packaging','tests','assets'){
    $files+=Get-ChildItem -LiteralPath $part -Recurse -File | Where-Object {  $_.Name -notin @("SESSION.md","NEXT_AGENT_PROMPT.md") -and $_.Extension -in @('.rs','.rc','.cs','.xaml','.manifest','.py','.ps1','.md','.html','.txt','.ttf','.toml','.iss','.ico','.path','.png','.gif','.wav') } | ForEach-Object {$_.FullName.Substring($root.Length+1)}
}
$zip=[IO.Compression.ZipArchive]::new([IO.File]::Open($out,'Create'),[IO.Compression.ZipArchiveMode]::Create)
try{
    foreach($file in $files){
        [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,(Join-Path $root $file),('Q9/'+$file.Replace('\','/'))) | Out-Null
    }
}finally{$zip.Dispose()}
