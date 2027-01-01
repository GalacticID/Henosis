# Membuat dist\Henosis-Setup.exe, dist\Henosis.exe, dan dist\SHA256SUMS.txt
# dari target\release\Henosis.exe. Dipakai workflow build dan release.
$ErrorActionPreference = 'Stop'
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value

# Inno Setup dengan versi dan checksum tetap supaya hasil build tidak berubah sendiri.
$setup = Join-Path $env:RUNNER_TEMP 'innosetup.exe'
$inno = Join-Path $env:RUNNER_TEMP 'inno'
Invoke-WebRequest 'https://github.com/jrsoftware/issrc/releases/download/is-6_6_1/innosetup-6.6.1.exe' -OutFile $setup
if ((Get-FileHash $setup -Algorithm SHA256).Hash -ne 'd243ce440c02705530699554fb9612b9b2bd7a2a90629cdb7f41e66f5faeb91f') {
    throw 'Checksum Inno Setup tidak cocok'
}
Start-Process $setup -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', "/DIR=$inno" -Wait

& (Join-Path $inno 'ISCC.exe') "/DAppVersion=$version" 'installer\henosis.iss'
if ($LASTEXITCODE -ne 0) { throw 'Installer gagal dikompilasi' }

Copy-Item 'target\release\Henosis.exe' 'dist\Henosis.exe'
Get-ChildItem dist\*.exe |
    ForEach-Object { '{0}  {1}' -f (Get-FileHash $_ -Algorithm SHA256).Hash.ToLower(), $_.Name } |
    Set-Content dist\SHA256SUMS.txt -Encoding ascii
