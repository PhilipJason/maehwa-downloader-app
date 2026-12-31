param([Parameter(Mandatory=$true)][string]$Tag, [Parameter(Mandatory=$true)][string]$Repository)
$ErrorActionPreference = 'Stop'
$version = (Get-Content -Raw 'package.json' | ConvertFrom-Json).version
if ($Tag -ne "v$version") { throw "Tag must match package version: v$version" }
$bundle = 'src-tauri/target/release/bundle/nsis'
$installers = @(Get-ChildItem -LiteralPath $bundle -Filter '*-setup.exe' -File)
if ($installers.Count -ne 1) { throw 'Expected one NSIS installer.' }
$installer = $installers[0]
$signature = Get-Item -LiteralPath ($installer.FullName + '.sig')
$manifest = [ordered]@{
  version = $version
  notes = "MAEHWA Downloader $Tag"
  pub_date = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
  platforms = @{
    'windows-x86_64' = @{
      signature = (Get-Content -Raw -LiteralPath $signature.FullName).Trim()
      url = "https://github.com/$Repository/releases/download/$Tag/$([Uri]::EscapeDataString($installer.Name))"
    }
  }
}
[IO.File]::WriteAllText((Join-Path $bundle 'latest.json'), ($manifest | ConvertTo-Json -Depth 8))