[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Stage)
$ErrorActionPreference='Stop'
$manifest=Get-Content -LiteralPath "$PSScriptRoot\entries.json" -Raw -Encoding UTF8 |ConvertFrom-Json
$entry=[IO.Path]::GetFullPath([Environment]::ExpandEnvironmentVariables($manifest.entry))
$dir=Join-Path $env:LOCALAPPDATA 'Programs\BAE'
$main=Join-Path $dir 'bae.exe'
$compiler=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (!(Test-Path -LiteralPath $main -PathType Leaf)){throw 'BAE installation not found'}
if (Test-Path -LiteralPath $Stage){throw 'Use a new stage directory'}
New-Item -ItemType Directory -Path "$Stage\OpenWith"|Out-Null
& $compiler /nologo /target:winexe /platform:anycpu /optimize+ /codepage:65001 /reference:System.Windows.Forms.dll "/out:$Stage\BAE-Panels.exe" "$PSScriptRoot\BAE-Panels.cs"
if ($LASTEXITCODE -ne 0){throw 'Panel launcher compilation failed'}
$icon=Join-Path $env:LOCALAPPDATA 'BAE\PanelRepair\20261228-0027\Explorer-20261228-0105\bae.ico'
$extra=@()
if (Test-Path -LiteralPath $icon){$extra+=("/win32icon:"+$icon)}
& $compiler /nologo /target:winexe /platform:anycpu /optimize+ /codepage:65001 /reference:System.Windows.Forms.dll @extra "/out:$Stage\OpenWith\bae.exe" "$PSScriptRoot\OpenProject.cs"
if ($LASTEXITCODE -ne 0){throw 'Explorer launcher compilation failed'}
$files=@(
    @{src="$Stage\BAE-Panels.exe";dst="$dir\BAE-Panels.exe";key='BAE-Panels.exe'},
    @{src="$Stage\OpenWith\bae.exe";dst="$dir\OpenWith\bae.exe";key='OpenWith/bae.exe'},
    @{src="$Stage\entry.cmd";dst=$entry;key='entry'}
)
Copy-Item -LiteralPath "$PSScriptRoot\..\gpu\BAE-Staged.cmd.in" -Destination "$Stage\entry.cmd"
$links=@([Environment]::GetFolderPath('Desktop'),[Environment]::GetFolderPath('Programs')) | ForEach-Object {Join-Path $_ 'BAE.lnk'}
$shell=New-Object -ComObject WScript.Shell
foreach($file in $links){
    if(Test-Path -LiteralPath $file){
        $link=$shell.CreateShortcut($file)
        if ($link.TargetPath -notin @($entry,"$dir\BAE-Panels.exe") -or $link.Arguments){throw 'Custom shortcut found'}
    }
}
foreach($f in $files){
    $k=$f.key
    if (!(Test-Path -LiteralPath $f.dst -PathType Leaf) -or (Get-FileHash -LiteralPath $f.dst).Hash -ne $manifest.launchers.$k){throw "Unverified installed file $k"}
    $f.sha=(Get-FileHash -LiteralPath $f.src).Hash
}
$done=@()
try{
    foreach($f in $files){
        $f.old=Join-Path $Stage ('previous-'+$done.Count+'.bin')
        [IO.File]::Replace($f.src,$f.dst,$f.old)
        $done+=$f
        if ((Get-FileHash -LiteralPath $f.dst).Hash -ne $f.sha){throw 'Installation hash mismatch'}
    }
    foreach ($file in $links){
        $item=$shell.CreateShortcut($file)
        $item.TargetPath=$entry
        $item.Arguments=''
        $item.WorkingDirectory=Split-Path -LiteralPath $entry
        $item.IconLocation="$main,0"
        $item.WindowStyle=7
        $item.Description='BAE 0.2.6 - Cotorsky Parallel + GPU Staged'
        $item.Save()
    }
}catch{
    foreach($f in $done){[IO.File]::Replace($f.old,$f.dst,$f.src)}
    throw
}
foreach($f in $files){$f.key+' '+$f.sha}
