<#
  link-update-spike.ps1 - спайк фазы 45: запуск установщика Link ИЗ-ПОД работающего процесса.

  Проверяет допущения A3/A4 (тихая установка поверх запущенного Link), D-12 (даунгрейд),
  D-06 (релонч скрытым). Работает от обычного пользователя, без прав администратора.
  Ничего не удаляет и не пишет вне -LogPath. Имя компьютера и учётной записи не печатает:
  только версии и булевы признаки.

  Пример:
    pwsh -File scripts\link-update-spike.ps1 -Installer .\<установщик>.exe -LogPath .\spike.log
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)][string]$Installer,
  [Parameter(Mandatory = $true)][string]$LogPath
)
$ErrorActionPreference = 'Stop'

$procName  = 'trackly-link'
$target    = Join-Path $env:LOCALAPPDATA 'Trackly Link'
$exe       = Join-Path $target 'trackly-link.exe'
$uninstKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Trackly Link'
$runKey    = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$startMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'

Set-Content -LiteralPath $LogPath -Value '' -Encoding UTF8
function Log($msg) {
  $line = '{0}  {1}' -f (Get-Date -Format 'HH:mm:ss'), $msg
  Write-Host $line
  Add-Content -LiteralPath $LogPath -Value $line -Encoding UTF8
}

function Get-InstalledVersion {
  try {
    $p = Get-ItemProperty $uninstKey -ErrorAction Stop
    if ($p.DisplayVersion) { return [string]$p.DisplayVersion }
  } catch {}
  if (Test-Path $exe) { return [string](Get-Item $exe).VersionInfo.ProductVersion }
  return 'не найдена'
}

function Get-LinkState {
  $procs = @(Get-Process -Name $procName -ErrorAction SilentlyContinue)
  $visible = @($procs | Where-Object { $_.MainWindowTitle -and $_.MainWindowTitle.Trim().Length -gt 0 })
  [pscustomobject]@{ Count = $procs.Count; VisibleWindow = ($visible.Count -gt 0) }
}

if (-not (Test-Path -LiteralPath $Installer)) { throw 'Установщик не найден' }

Log '--- ДО установки ---'
Log ("версия установленного Link: " + (Get-InstalledVersion))
$before = Get-LinkState
Log ("процессов $procName : $($before.Count); видимое окно: $($before.VisibleWindow)")

$args2 = @('/S', '/UPDATE', '/R', '/ARGS', '--minimized')
Log ("запуск установщика, аргументы: " + ($args2 -join ' '))
$p = Start-Process -FilePath $Installer -ArgumentList $args2 -WindowStyle Hidden -PassThru
if (-not $p.WaitForExit(120000)) {
  Log 'ТАЙМАУТ: установщик не завершился за 120 с (возможно, ждёт окно)'
  $exitCode = 'timeout'
} else {
  $exitCode = $p.ExitCode
}
Log ("код возврата установщика: $exitCode")

Start-Sleep -Seconds 15

Log '--- ПОСЛЕ установки (через 15 с) ---'
Log ("версия установленного Link: " + (Get-InstalledVersion))
$after = Get-LinkState
Log ("процесс $procName запущен: $($after.Count -gt 0) (штук: $($after.Count))")
Log ("у процесса видимое окно: $($after.VisibleWindow)")
$lnk = Get-ChildItem -Path $startMenu -Recurse -Filter '*Trackly Link*.lnk' -ErrorAction SilentlyContinue | Select-Object -First 1
Log ("ярлык в меню Пуск есть: $([bool]$lnk)")
$runVal = $null
try { $runVal = (Get-ItemProperty $runKey -ErrorAction Stop).PSObject.Properties |
  Where-Object { $_.Value -is [string] -and $_.Value -like '*trackly-link*' } | Select-Object -First 1 } catch {}
Log ("значение автозапуска Run есть: $([bool]$runVal)")
$dataDirs = @(Get-ChildItem -Path $env:APPDATA, $env:LOCALAPPDATA -Directory -Filter '*Trackly*Link*' -ErrorAction SilentlyContinue)
Log ("каталогов данных Link (по маске): $($dataDirs.Count); пересоздание данных проверьте глазами по состоянию регистрации")
Log "журнал: $LogPath"
