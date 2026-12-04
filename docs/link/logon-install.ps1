<#
  logon-install.ps1 - скрипт входа GPO: тихо ставит Trackly Link с сетевой шары, если Link ещё не установлен.

  Работает от обычного пользователя, права администратора не нужны: установка идёт в профиль
  пользователя (ADR 0005). Если Link уже стоит, скрипт ничего не делает: дальше Link обновляется сам
  (сервер Trackly назначает сборку, клиент ставит её тихо в простое).

  Запуск (Windows PowerShell 5.1, PowerShell 7 на ПК может не быть):
    powershell -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "\\fileserver\trackly-link$\logon-install.ps1" -SharePath "\\fileserver\trackly-link$" -ExpectedThumbprint "<отпечаток сертификата подписи>"

  Перед запуском установщика проверяется подпись Authenticode: сертификат подписанта обязан иметь
  отпечаток -ExpectedThumbprint (SHA-1, регистр, пробелы и двоеточия не важны). Иначе установщик не
  запускается. Кто получит запись в шару, подменить установщик без закрытого ключа не сможет.
  Как получить отпечаток из docs/link/trackly-link-signing.cer: см. docs/LINK-DEPLOY.md.

  Коды возврата: 1 нет установщика, 2 таймаут, 3 ошибка установщика, 4 нет exe после установки,
  5 непредвиденная ошибка, 6 подпись отсутствует или чужая, 7 -ExpectedThumbprint не отпечаток.

  Имя сервера в UNC-пути пишите без точек (короткое имя): с FQDN Windows считает шару интернетом
  и показывает окно предупреждения безопасности, которое подвешивает скрытую установку.
  Значения в примере вымышленные.
#>
[CmdletBinding()]
param(
  # UNC-путь к шаре с установщиком (пример: вымышленное имя без точек)
  [Parameter(Mandatory = $true)]
  [string]$SharePath,
  # Отпечаток (SHA-1) сертификата подписи Authenticode установщика; значение берётся из .cer
  [Parameter(Mandatory = $true)]
  [string]$ExpectedThumbprint,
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

# Отпечаток без пробелов, двоеточий и невидимых символов (при копировании из certmgr они бывают)
$expected = ($ExpectedThumbprint -replace '[^0-9A-Fa-f]', '').ToUpperInvariant()
if ($expected.Length -ne 40) {
  Write-Result 'ошибка: ExpectedThumbprint не похож на отпечаток SHA-1'
  exit 7
}

$source = Join-Path $SharePath $InstallerName
# Непредсказуемый подкаталог: путь в %TEMP% нельзя занять заранее
$workDir = Join-Path $env:TEMP ([guid]::NewGuid().ToString('N'))
$local   = Join-Path $workDir $InstallerName
try {
  if (-not (Test-Path -LiteralPath $source)) {
    Write-Result 'ошибка: установщик на шаре не найден'
    exit 1
  }
  # Копия в локальную папку, затем снятие Mark-of-the-Web: иначе окно «Неизвестный издатель»
  # подвесит скрытую установку
  New-Item -ItemType Directory -Path $workDir -Force | Out-Null
  Copy-Item -LiteralPath $source -Destination $local -Force

  # Проверка подписи ДО снятия Mark-of-the-Web и запуска. Статус цепочки не требуем (корень
  # самоподписанный, на ПК его может не быть в доверенных): важны сам подписант и целостность файла.
  $sig = Get-AuthenticodeSignature -LiteralPath $local
  $actual = if ($sig.SignerCertificate) { ($sig.SignerCertificate.Thumbprint -replace '[^0-9A-Fa-f]', '').ToUpperInvariant() } else { '' }
  if (-not $sig.SignerCertificate -or $sig.Status -eq 'HashMismatch' -or $actual -ne $expected) {
    Write-Result "ошибка: подпись установщика отсутствует или чужая (статус $($sig.Status))"
    exit 6
  }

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
  Remove-Item -LiteralPath $workDir -Recurse -Force -ErrorAction SilentlyContinue
}
exit 0
