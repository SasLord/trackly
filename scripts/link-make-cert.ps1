# link-make-cert.ps1: выпуск проектного самоподписанного сертификата подписи кода Trackly Link.
# Результат: trackly-link-signing.pfx, trackly-link-signing.cer, trackly-link-signing.pfx.b64.
# PFX и b64 НЕ коммитить. Содержимое b64 кладётся в секрет GitHub LINK_SIGN_PFX_BASE64,
# пароль в LINK_SIGN_PFX_PASSWORD.
param(
    [Parameter(Mandatory = $true)][System.Security.SecureString]$Password,
    [Parameter(Mandatory = $true)][string]$OutDir
)

$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$cert = New-SelfSignedCertificate `
    -Type CodeSigningCert `
    -Subject 'CN=Trackly Link' `
    -KeyAlgorithm RSA `
    -KeyLength 3072 `
    -HashAlgorithm SHA256 `
    -NotAfter (Get-Date).AddYears(10) `
    -CertStoreLocation 'Cert:\CurrentUser\My'

$pfx = Join-Path $OutDir 'trackly-link-signing.pfx'
$cer = Join-Path $OutDir 'trackly-link-signing.cer'
Export-PfxCertificate -Cert $cert -FilePath $pfx -Password $Password | Out-Null
Export-Certificate -Cert $cert -FilePath $cer | Out-Null
[Convert]::ToBase64String([System.IO.File]::ReadAllBytes($pfx)) | Set-Content -Path "$pfx.b64" -NoNewline -Encoding ascii

Write-Host "Готово: $pfx, $cer, $pfx.b64"
Write-Host 'Не коммитьте .pfx и .b64. Содержимое .b64 положите в секрет LINK_SIGN_PFX_BASE64.'
