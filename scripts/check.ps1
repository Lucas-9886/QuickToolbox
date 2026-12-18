# 一键质量闸门：前端类型检查 → 前端构建 → Rust 单元测试；任何一步失败即返回非 0
$ErrorActionPreference = 'Continue'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

Write-Host '==> [1/3] vue-tsc --noEmit' -ForegroundColor Cyan
& npm run typecheck
if ($LASTEXITCODE -ne 0) { Write-Host 'typecheck FAILED' -ForegroundColor Red; exit $LASTEXITCODE }

Write-Host '==> [2/3] vite build' -ForegroundColor Cyan
& npm run build
if ($LASTEXITCODE -ne 0) { Write-Host 'vite build FAILED' -ForegroundColor Red; exit $LASTEXITCODE }

Write-Host '==> [3/3] cargo test --lib' -ForegroundColor Cyan
Push-Location (Join-Path $root 'src-tauri')
& cargo test --lib
$code = $LASTEXITCODE
Pop-Location
if ($code -ne 0) { Write-Host 'cargo test FAILED' -ForegroundColor Red; exit $code }

Write-Host 'ALL CHECKS PASSED' -ForegroundColor Green
exit 0