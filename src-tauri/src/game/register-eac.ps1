$ErrorActionPreference = 'Stop'
$PSModuleAutoloadingPreference = 'None'

function Test-Setup {
    param($path, $file, $digest)
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $actual = [BitConverter]::ToString($sha.ComputeHash($file)).Replace('-', '')
    } finally {
        $sha.Dispose()
    }

    if ($actual -ne $digest) { return $false }

    Import-Module "$PSHOME\Modules\Microsoft.PowerShell.Security\Microsoft.PowerShell.Security.psd1"
    $signature = Microsoft.PowerShell.Security\Get-AuthenticodeSignature -LiteralPath $path
    if ($signature.Status -ne 'Valid') { return $false }

    $publisher = $signature.SignerCertificate.GetNameInfo('SimpleName', $false)
    return $publisher -in 'EasyAntiCheat Oy', 'Epic Games, Inc.'
}

$install = {
    param($name, [long]$length, $digest, $product)
    $ErrorActionPreference = 'Stop'
    $PSModuleAutoloadingPreference = 'None'
    $parent = [Environment]::GetFolderPath('ProgramFiles')
    $directory = [IO.Path]::Combine($parent, 'FMod-EAC-' + [Guid]::NewGuid().ToString('N'))
    $setup = [IO.Path]::Combine($directory, 'EasyAntiCheat_EOS_Setup.exe')
    $map = [IO.MemoryMappedFiles.MemoryMappedFile]::OpenExisting($name, 'Read')
    try {
        [void][IO.Directory]::CreateDirectory($directory)
        $view = $map.CreateViewStream(0, $length, 'Read')
        $output = [IO.File]::Open($setup, 'CreateNew', 'Write', 'None')
        try {
            $view.CopyTo($output)
        } finally {
            $output.Dispose()
            $view.Dispose()
        }

        $file = [IO.File]::OpenRead($setup)
        try {
            if (!(Test-Setup $setup $file $digest)) { exit 2 }

            $start = [Diagnostics.ProcessStartInfo]::new($setup, "install $product")
            $start.WorkingDirectory = $directory
            $start.UseShellExecute = $false
            $start.EnvironmentVariables['PATH'] = [Environment]::SystemDirectory
            $process = [Diagnostics.Process]::Start($start)
            if (!$process.WaitForExit(120000)) {
                $process.Kill()
                $process.WaitForExit()
                throw 'Easy Anti-Cheat installation timed out.'
            }

            if ($process.ExitCode -ne 0) { exit 1 }

            exit 0
        } finally {
            $file.Dispose()
        }
    } finally {
        $map.Dispose()
        [IO.File]::Delete($setup)
        [IO.Directory]::Delete($directory)
    }
}

$path = $env:FMOD_EAC_FILE
$digest = $env:FMOD_EAC_DIGEST
$product = $env:FMOD_EAC_PRODUCT
if ($digest -cnotmatch '\A[0-9a-f]{64}\z' -or $product -cnotmatch '\A[0-9a-f]{32}\z') { exit 2 }

try {
    $source = [IO.File]::OpenRead($path)
} catch {
    exit 2
}

try {
    if (!(Test-Setup $path $source $digest)) { exit 2 }

    # Give the elevated installer the verified bytes without opening a player-controlled path as administrator.
    $name = 'Local\FMod-EAC-' + [Guid]::NewGuid().ToString('N')
    $security = [IO.MemoryMappedFiles.MemoryMappedFileSecurity]::new()
    $security.SetSecurityDescriptorSddlForm('D:(A;;GR;;;BA)(A;;GR;;;OW)')
    $map = [IO.MemoryMappedFiles.MemoryMappedFile]::CreateFromFile($source, $name, 0, 'Read', $security, 'None', $true)
    try {
        $check = ${function:Test-Setup}
        $command = "function Test-Setup { $check }; & { $install } '$name' $($source.Length) '$digest' '$product'"
        $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($command))
        $start = [Diagnostics.ProcessStartInfo]::new("$PSHOME\powershell.exe", "-NoProfile -NonInteractive -WindowStyle Hidden -EncodedCommand $encoded")
        $start.WorkingDirectory = [Environment]::SystemDirectory
        $start.UseShellExecute = $true
        $start.Verb = 'runas'
        $process = [Diagnostics.Process]::Start($start)
        $process.WaitForExit()
        exit $process.ExitCode
    } catch {
        if ($_.Exception.GetBaseException().NativeErrorCode -eq 1223) { exit 3 }

        throw
    } finally {
        $map.Dispose()
    }
} finally {
    $source.Dispose()
}
