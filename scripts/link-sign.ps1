# link-sign.ps1: подпись Authenticode для bundle.windows.signCommand (Tauri, Trackly Link).
# Секреты только из окружения: LINK_SIGN_PFX_BASE64, LINK_SIGN_PFX_PASSWORD.
# Без секретов файл остаётся неподписанным и скрипт завершается кодом 0 (D-03).
# При заданных секретах любая ошибка подписи даёт ненулевой код (T-45-05).
param(
    [Parameter(Mandatory = $true)][string]$File
)

$ErrorActionPreference = 'Stop'
$name = Split-Path -Leaf $File
Write-Host "link-sign: вызван для $name"

if ([string]::IsNullOrEmpty($env:LINK_SIGN_PFX_BASE64) -or [string]::IsNullOrEmpty($env:LINK_SIGN_PFX_PASSWORD)) {
    Write-Host "link-sign: секреты подписи не заданы, файл остаётся неподписанным: $name"
    exit 0
}

$tmpRoot = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [System.IO.Path]::GetTempPath() }
$pfx = Join-Path $tmpRoot ("link-sign-" + [guid]::NewGuid().ToString('N') + '.pfx')

try {
    [System.IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:LINK_SIGN_PFX_BASE64))

    $signtool = $null
    $cmd = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($cmd) { $signtool = $cmd.Source }
    if (-not $signtool) {
        $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
        if (Test-Path $kits) {
            $signtool = Get-ChildItem -Path $kits -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -match '\\x64\\' } |
                Sort-Object FullName -Descending |
                Select-Object -First 1 -ExpandProperty FullName
        }
    }
    if (-not $signtool) { throw 'link-sign: signtool.exe не найден (нужен Windows SDK)' }

    $timestampServers = @('http://timestamp.digicert.com', 'http://timestamp.sectigo.com')
    $signed = $false
    foreach ($ts in $timestampServers) {
        # Пароль передаётся signtool, но сама команда в вывод не печатается.
        & $signtool sign /fd sha256 /tr $ts /td sha256 /f $pfx /p $env:LINK_SIGN_PFX_PASSWORD $File | Out-Null
        if ($LASTEXITCODE -eq 0) { $signed = $true; break }
        Write-Host "link-sign: служба времени $ts недоступна или отказала, пробую запасную"
    }
    if (-not $signed) { throw "link-sign: не удалось подписать $name" }
    Write-Host "link-sign: подписан $name"
}
finally {
    if (Test-Path $pfx) { Remove-Item -Force $pfx -ErrorAction SilentlyContinue }
}
