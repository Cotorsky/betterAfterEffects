[CmdletBinding()]
param([ValidateSet("Install","Restore","Check")][string]$Action="Check",[string]$Binary=(Join-Path $PSScriptRoot "..\target\release\cotorsky_bokeh.dll"),[string]$Expected="")
$ErrorActionPreference="Stop"
$aeRoot=Join-Path $env:ProgramFiles "Adobe\Adobe After Effects 2027\Support Files"
$plug=Join-Path $aeRoot "Plug-ins\Crossphere Bokeh v1.4.0"
$store=Join-Path $aeRoot 'CotorskyBokehStore'
$local=Join-Path $env:LOCALAPPDATA 'CotorskyBokeh'
$backup=Join-Path $local 'backup-20261228\AE2027\Bokeh.aex'
$manifest=Join-Path $local 'installed.sha256'
$stock=Join-Path $plug 'Bokeh.aex'
$active=Join-Path $plug 'CotorskyBokeh.aex'
$original=Join-Path $store 'Bokeh.native'
$staging=Join-Path $store 'adapter.new'
$previous=Join-Path $store 'adapter.prev'
$reference='f07b52f025c9500a1ea37b7d8568a9cae567b31bfa68a68e84475d1a062150b1'
function Read-EffectHash([string]$File) {
 if(Test-Path -LiteralPath $File -PathType Leaf){ return (Get-FileHash -Algorithm SHA256 -LiteralPath $File).Hash.ToLowerInvariant() }
 return ""
}
foreach($p in @($aeRoot,$plug,$store)){
 if((Test-Path -LiteralPath $p) -and ((Get-Item -LiteralPath $p).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Unexpected redirected path $p"}
}
if((Read-EffectHash $backup) -ne $reference){throw "Missing verified offline original"}
$installed=Test-Path -LiteralPath $active
if($installed){
 if((Test-Path -LiteralPath $stock) -or (Read-EffectHash $original) -ne $reference -or (Read-EffectHash $active) -ne ([IO.File]::ReadAllText($manifest).Trim())){throw "Unexpected installation state"}
} elseif ((Read-EffectHash $stock) -ne $reference -or (Test-Path -LiteralPath $original)){throw 'Unexpected original'}
if($Action -ne "Check"){
 $open=Get-Process -Name 'AfterFX*','aerender*','bae*' -ErrorAction SilentlyContinue|Where-Object { !$_.Path -or $_.Path.StartsWith("$aeRoot\",[StringComparison]::OrdinalIgnoreCase) -or $_.Path.StartsWith("$env:LOCALAPPDATA\Programs\BAE\",[StringComparison]::OrdinalIgnoreCase) }
 if($open){throw "AE 2027 or BAE is in use. No changes."}
}
if($Action -eq "Install"){
 if($Expected -notmatch '^[0-9a-fA-F]{64}$' -or (Read-EffectHash $Binary) -ne $Expected){throw "Expected adapter hash required"}
 if(!(Test-Path -LiteralPath $store)){[IO.Directory]::CreateDirectory($store)|Out-Null}
 if(Test-Path -LiteralPath $staging){throw "Unfinished staging"}
 [IO.File]::Copy($Binary,$staging,$false)
 if((Read-EffectHash $staging) -ne $Expected){throw 'Copy error'}
 if($installed){
   [IO.File]::Replace($staging,$active,$previous)
 }else{
   Move-Item -LiteralPath $stock -Destination $original -ErrorAction Stop
   try{Move-Item -LiteralPath $staging -Destination $active -ErrorAction Stop}
   catch{Move-Item -LiteralPath $original -Destination $stock; throw}
 }
 if((Read-EffectHash $active) -ne $Expected -or (Read-EffectHash $original) -ne $reference){throw 'Check failed'}
 [IO.File]::WriteAllText($manifest,$Expected.ToLowerInvariant())
}
if($Action -eq "Restore" -and $installed){
 $saved=Join-Path $local ("restored-"+(Get-Date -Format yyyyMMdd-HHmmss)+".bin")
 Move-Item -LiteralPath $active -Destination $saved -ErrorAction Stop
 try{Move-Item -LiteralPath $original -Destination $stock -ErrorAction Stop}
 catch{Move-Item -LiteralPath $saved -Destination $active;throw}
 if((Read-EffectHash $stock) -ne $reference){throw 'Bad restoration'}
}
[PSCustomObject]@{Adapter=(Read-EffectHash $active); Companion=(Read-EffectHash $original);Native=(Read-EffectHash $stock);Backup=(Read-EffectHash $backup)}|Format-List
