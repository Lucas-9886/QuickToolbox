# 在当前 PowerShell 会话中加载 QuickToolbox 本机开发环境（不修改系统设置）
# 用法：  . .\scripts\dev-env.ps1
if (-not $env:CARGO_HOME)  { $env:CARGO_HOME  = 'D:\rust\cargo' }
if (-not $env:RUSTUP_HOME) { $env:RUSTUP_HOME = 'D:\rust\rustup' }

foreach ($p in 'D:\nodejs', 'D:\rust\cargo\bin') {
  if ((Test-Path $p) -and (($env:Path -split ';') -notcontains $p)) {
    $env:Path = "$p;$env:Path"
  }
}

Write-Host "QuickToolbox dev env ready"
Write-Host ("  node  : " + (& node --version 2>$null))
Write-Host ("  cargo : " + (& cargo --version 2>$null))