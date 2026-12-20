$bundles = "src-tauri/target/$env:WINDOWS_TARGET/release/bundle"
$msi = @(Get-Item "$bundles/msi/*.msi")
$nsis = @(Get-Item "$bundles/nsis/*-setup.exe")

if ($msi.Count -ne 1 -or $nsis.Count -ne 1) { throw "Expected one MSI and one NSIS installer." }

$msiDir = Join-Path $env:RUNNER_TEMP 'verify-msi'
$nsisDir = Join-Path $env:RUNNER_TEMP 'verify-nsis'
$install = Start-Process msiexec.exe -ArgumentList "/a `"$($msi[0].FullName)`" /qn TARGETDIR=`"$msiDir`"" -PassThru -Wait

if ($install.ExitCode) { throw "Could not unpack the MSI." }

7z x $nsis[0].FullName "-o$nsisDir" 'fmod-launcher.exe'

if ($LASTEXITCODE) { throw "Could not unpack the NSIS installer." }

$launchers = @(Get-ChildItem $msiDir -Recurse -File -Filter 'fmod-launcher.exe')

if ($launchers.Count -ne 1) { throw "Expected one launcher inside the MSI." }

$files = @($msi[0], $nsis[0], $launchers[0], (Get-Item "$nsisDir/fmod-launcher.exe"))

foreach ($file in $files) {
  $signature = Get-AuthenticodeSignature -LiteralPath $file.FullName

  if ($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate) {
    throw "Invalid or missing timestamped signature on $($file.FullName)."
  }

  $usage = $signature.SignerCertificate.Extensions['2.5.29.37']

  if ('1.3.6.1.4.1.311.97.1.0' -notin $usage.EnhancedKeyUsages.Value) {
    throw "Expected an Azure Artifact Signing Public Trust signature on $($file.FullName)."
  }
}
