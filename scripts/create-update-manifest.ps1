param([Parameter(Mandatory=$true)][string]$Tag, [Parameter(Mandatory=$true)][string]$Repository)
$ErrorActionPreference = 'Stop'
$version = (Get-Content -Raw 'package.json' | ConvertFrom-Json).version
if ($Tag -ne "v$version") { throw "Tag must match package version: v$version" }
$bundle = 'src-tauri/target/release/bundle/nsis'
$installers = @(Get-ChildItem -LiteralPath $bundle -Filter '*-setup.exe' -File)
if ($installers.Count -ne 1) { throw 'Expected one NSIS installer.' }
$installer = $installers[0]
$signature = Get-Item -LiteralPath ($installer.FullName + '.sig')
# GitHub replaces spaces in uploaded asset names with dots. Use the same
# filename locally so the updater URL always points at the published asset.
$safeName = $installer.Name -replace ' ', '.'
if ($safeName -ne $installer.Name) {
  $safePath = Join-Path $installer.DirectoryName $safeName
  if ((Test-Path -LiteralPath $safePath) -or (Test-Path -LiteralPath ($safePath + '.sig'))) {
    throw 'Normalized release asset name already exists.'
  }
  Move-Item -LiteralPath $installer.FullName -Destination $safePath
  Move-Item -LiteralPath $signature.FullName -Destination ($safePath + '.sig')
  $installer = Get-Item -LiteralPath $safePath
  $signature = Get-Item -LiteralPath ($safePath + '.sig')
}
$manifest = [ordered]@{
  version = $version
  notes = "Maehwa Deducere $Tag"
  pub_date = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
  platforms = @{
    'windows-x86_64' = @{
      signature = (Get-Content -Raw -LiteralPath $signature.FullName).Trim()
      url = "https://github.com/$Repository/releases/download/$Tag/$([Uri]::EscapeDataString($installer.Name))"
    }
  }
}
[IO.File]::WriteAllText((Join-Path $bundle 'latest.json'), ($manifest | ConvertTo-Json -Depth 8))
