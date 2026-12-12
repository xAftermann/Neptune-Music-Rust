$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $scriptDir
node (Join-Path $scriptDir "scripts\start.js") @args
