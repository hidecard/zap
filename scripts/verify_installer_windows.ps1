param(
  [Parameter(Mandatory = $true)][string]$Archive,
  [Parameter(Mandatory = $true)][string]$ExpectedVersion
)

$ErrorActionPreference = 'Stop'

$work = Join-Path $env:RUNNER_TEMP ("zepa-installer-" + [Guid]::NewGuid().ToString('N'))
$profileRoot = Join-Path $work 'home'
$destination = Join-Path $work 'archive'
New-Item -ItemType Directory -Force -Path $profileRoot, $destination | Out-Null

try {
  Expand-Archive -LiteralPath $Archive -DestinationPath $destination -Force
  $package = Join-Path $destination 'zepa'
  $source = Join-Path $package 'bin\zepa.exe'
  if (-not (Test-Path $source)) { throw 'missing executable in archive' }

  $env:USERPROFILE = $profileRoot
  $env:Path = "$(Join-Path $profileRoot '.zepa\bin');$env:Path"
  $installer = Join-Path $package 'install_windows.bat'
  $uninstaller = Join-Path $package 'uninstall_windows.bat'

  cmd.exe /d /c $installer
  if ($LASTEXITCODE -ne 0) { throw "installer failed with exit code $LASTEXITCODE" }

  $installed = Join-Path $profileRoot '.zepa\bin\zepa.exe'
  if (-not (Test-Path $installed)) { throw 'installer did not create zepa.exe' }
  $version = (& $installed --version | Out-String).Trim()
  if ($version -notmatch [regex]::Escape($ExpectedVersion)) { throw "installed version mismatch: $version" }

  # Reinstalling the same package is the upgrade contract.
  cmd.exe /d /c $installer
  if ($LASTEXITCODE -ne 0) { throw "upgrade failed with exit code $LASTEXITCODE" }
  if (-not (Test-Path $installed)) { throw 'upgrade removed zepa.exe' }

  cmd.exe /d /c $uninstaller
  if ($LASTEXITCODE -ne 0) { throw "uninstaller failed with exit code $LASTEXITCODE" }
  if (Test-Path $installed) { throw 'uninstaller left zepa.exe behind' }

  Write-Host 'Windows installer verification passed: install, version, upgrade, uninstall'
}
finally {
  if (Test-Path $work) { Remove-Item -Recurse -Force $work }
}
