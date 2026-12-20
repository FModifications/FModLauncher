$ErrorActionPreference = 'Stop'
$guard = Get-CimInstance -Namespace root\Microsoft\Windows\DeviceGuard -ClassName Win32_DeviceGuard -OperationTimeoutSec 15
$policy = Get-ItemProperty HKLM:\SOFTWARE\Policies\Microsoft\Windows\DeviceGuard -ErrorAction SilentlyContinue
$config = Get-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard -ErrorAction SilentlyContinue
$hvci = Get-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity -ErrorAction SilentlyContinue
$boot = (Get-CimInstance Win32_OperatingSystem -OperationTimeoutSec 15).LastBootUpTime.ToUniversalTime().AddMinutes(-2).ToFileTimeUtc()
[pscustomobject]@{
    vbsStatus = [int]$guard.VirtualizationBasedSecurityStatus
    hvciRunning = @($guard.SecurityServicesRunning) -contains 2
    hvciConfigured = @($guard.SecurityServicesConfigured) -contains 2
    hypervisorPresent = [bool](Get-CimInstance Win32_ComputerSystem -OperationTimeoutSec 15).HypervisorPresent
    firmwareVirtualization = @(Get-CimInstance Win32_Processor -OperationTimeoutSec 15 | ForEach-Object VirtualizationFirmwareEnabled) -notcontains $false
    policyVbs = $policy.EnableVirtualizationBasedSecurity
    policyHvci = $policy.HypervisorEnforcedCodeIntegrity
    vbsEnabled = $config.EnableVirtualizationBasedSecurity
    hvciEnabled = $hvci.Enabled
    changedThisBoot = $hvci.ChangedInBootCycle -gt $boot
} | ConvertTo-Json -Compress
