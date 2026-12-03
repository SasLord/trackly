<#
  logon-install.ps1 - скрипт входа GPO: тихо ставит Trackly Link с сетевой шары, если Link ещё не установлен.

  Работает от обычного пользователя, права администратора не нужны: установка идёт в профиль
  пользователя (ADR 0005). Если Link уже стоит, скрипт ничего не делает: дальше Link обновляется сам
  (сервер Trackly назначает сборку, клиент ставит её тихо в простое).

  Запуск (Windows PowerShell 5.1, PowerShell 7 на ПК может не быть):
    powershell -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "\\fileserver\trackly-link$\logon-install.ps1" -SharePath "\\fileserver\trackly-link$"

  Имя сервера в UNC-пути пишите без точек (короткое имя): с FQDN Windows считает шару интернетом
  и показывает окно предупреждения безопасности, которое подвешивает скрытую установку.
  Значения в примере вымышленные.
#>
[CmdletBinding()]
param(
  # UNC-путь к шаре с установщиком (пример: вымышленное имя без точек)
  [Parameter(Mandatory = $true)]
  [string]$SharePath,
  # Имя файла установщика на шаре
  [string]$InstallerName = 'trackly-link-setup.exe',
  # Сколько секунд ждать завершения установщика
  [int]$TimeoutSec = 180
)
$ErrorActionPreference = 'Stop'

$log = Join-Path $env:TEMP 'trackly-link-logon.log'
function Write-Result([string]$text) {
  # Одна строка на запуск, без имени пользователя и адресов
  try { Add-Content -LiteralPath $log -Value ((Get-Date -Format 's') + ' ' + $text) -Encoding UTF8 } catch {}
}

# Каталог установки по ADR 0005: %LOCALAPPDATA%\Trackly Link\trackly-link.exe
$exe = Join-Path $env:LOCALAPPDATA 'Trackly Link\trackly-link.exe'
if (Test-Path -LiteralPath $exe) {
  Write-Result 'уже установлен, ничего не делаем'
  exit 0
}

$source = Join-Path $SharePath $InstallerName
$local  = Join-Path $env:TEMP $InstallerName
try {
  if (-not (Test-Path -LiteralPath $source)) {
    Write-Result 'ошибка: установщик на шаре не найден'
    exit 1
  }
  # Копия в локальную папку, затем снятие Mark-of-the-Web: иначе окно «Неизвестный издатель»
  # подвесит скрытую установку
  Copy-Item -LiteralPath $source -Destination $local -Force
  Unblock-File -LiteralPath $local

  # /S: тихая установка на пользователя; без /D=, каталог выбирает установщик
  $proc = Start-Process -FilePath $local -ArgumentList '/S' -PassThru
  if (-not $proc.WaitForExit($TimeoutSec * 1000)) {
    Write-Result "ошибка: установщик не завершился за $TimeoutSec с"
    exit 2
  }
  if ($proc.ExitCode -ne 0) {
    Write-Result "ошибка: код возврата установщика $($proc.ExitCode)"
    exit 3
  }
  if (Test-Path -LiteralPath $exe) { Write-Result 'установлен' } else { Write-Result 'ошибка: после установки exe не найден'; exit 4 }
}
catch {
  Write-Result ('ошибка: ' + $_.Exception.GetType().Name)
  exit 5
}
finally {
  Remove-Item -LiteralPath $local -Force -ErrorAction SilentlyContinue
}
exit 0
