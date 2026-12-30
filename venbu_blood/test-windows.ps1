$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    blood check
    if ($LASTEXITCODE) { throw 'check' }
    blood test --engine vm
    if ($LASTEXITCODE) { throw 'tests' }
    blood build --dev -o VenbuBlood.exe
    if ($LASTEXITCODE) { throw 'build' }
    $result = & .\VenbuBlood.exe 32 24 120 8 1 21 1 0 0 28
    if ($LASTEXITCODE -or $result.Count -ne 2 -or $result[0] -ne 'max_workers=12' -or $result[1] -ne '-Xms1G -Xmx4G -XX:+UseZGC -XX:+ZGenerational') { throw 'JVM plan mismatch' }
    $result
} finally { Pop-Location }
