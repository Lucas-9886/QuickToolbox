# 可选：在当前 PowerShell 会话中加载自定义工具链路径（不修改系统设置）
# 用法：  . .\scripts\dev-env.ps1
# 如果你的 Node.js / Rust 已在系统 PATH 中，无需运行本脚本。
# 否则把下面的路径改成你的实际安装位置（数组，可多个；不需要的留空）。

$qtNodeDir = ""        # 例如 "C:\Program Files\nodejs"
$qtCargoDir = ""       # 例如 "$env:USERPROFILE\.cargo"
$qtRustupDir = ""      # 例如 "$env:USERPROFILE\.rustup"

if ($qtCargoDir)  { $env:CARGO_HOME  = $qtCargoDir }
if ($qtRustupDir) { $env:RUSTUP_HOME = $qtRustupDir }

$extra = @()
if ($qtNodeDir)              { $extra += $qtNodeDir }
if ($qtCargoDir)             { $extra += (Join-Path $qtCargoDir "bin") }
if ($qtRustupDir)            { $extra += (Join-Path $qtRustupDir "bin") }

foreach ($p in $extra) {
  if ((Test-Path $p) -and (($env:Path -split ';') -notcontains $p)) {
    $env:Path = "$p;$env:Path"
  }
}

Write-Host "QuickToolbox dev env ready"
Write-Host ("  node  : " + (& node --version 2>$null))
Write-Host ("  cargo : " + (& cargo --version 2>$null))