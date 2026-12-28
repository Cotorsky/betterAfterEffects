[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath "$PSScriptRoot\..\..\..").ProviderPath
$artifact=Join-Path $root 'target\cuda-bokeh'
if(!(Test-Path -LiteralPath $artifact)){New-Item -ItemType Directory -Path $artifact|Out-Null}
$previous=$env:BAE_CUDA_KERNEL
Push-Location -LiteralPath $root
try{
    $env:BAE_CUDA_KERNEL=Join-Path $artifact 'bokeh-sm120.cubin'
    python -X utf8 "$PSScriptRoot\compile.py" "$env:BAE_CUDA_KERNEL"
    if ($LASTEXITCODE -ne 0){throw 'CUDA compilation failed'}
    cargo build --locked --offline --release -p bae-aex-runner --features cuda-bokeh
    if ($LASTEXITCODE -ne 0){throw 'Runner build failed'}
    Get-FileHash -LiteralPath "$root\target\release\bae-aex-runner.exe"
}finally{
    $env:BAE_CUDA_KERNEL=$previous
    Pop-Location
}
