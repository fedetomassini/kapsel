<#
Run on an unlocked, clean Windows 11 x64 desktop as a standard (non-administrator) user.
No provider commands are executed. Use the resulting report for release review, not as a signature.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$ZipPath,
    [Parameter(Mandatory = $true)][string]$ChecksumPath,
    [Parameter(Mandatory = $true)][string]$ReportPath,
    [Parameter(Mandatory = $true)][string]$EnvironmentDescription,
    [Parameter(Mandatory = $true)][switch]$ConfirmCleanMachine
)
$ErrorActionPreference = 'Stop'
if (-not $ConfirmCleanMachine) { throw 'A clean-machine declaration is required.' }
if (-not [Environment]::Is64BitProcess) { throw 'Use 64-bit Windows PowerShell.' }
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = New-Object Security.Principal.WindowsPrincipal($identity)
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run as a standard user, not an elevated administrator.'
}
$os = Get-CimInstance Win32_OperatingSystem
if ([int]$os.BuildNumber -lt 22000 -or [int]$os.ProductType -ne 1) { throw 'This release test targets Windows 11 x64.' }
if (@(Get-CimInstance Win32_Processor | Where-Object { $_.Architecture -ne 9 }).Count -gt 0) {
    throw 'Use native x64 Windows, not ARM64/emulation.'
}
if ($EnvironmentDescription.Trim().Length -lt 10) { throw 'Describe the clean OS image without personal identifiers.' }
$zip = (Resolve-Path -LiteralPath $ZipPath).Path
$checksum = (Resolve-Path -LiteralPath $ChecksumPath).Path
$report = [IO.Path]::GetFullPath($ReportPath)
if (Test-Path -LiteralPath $report) { throw 'Refusing to overwrite an existing evidence report.' }
$line = [IO.File]::ReadAllText($checksum).Trim()
if ($line -notmatch '^([a-fA-F0-9]{64})  ([^/\\]+)$') { throw 'Invalid checksum file.' }
$expected = $Matches[1].ToLowerInvariant()
if ($Matches[2] -cne [IO.Path]::GetFileName($zip)) { throw 'Checksum filename mismatch.' }
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
if ($hash -cne $expected) { throw 'ZIP checksum mismatch.' }
$work = Join-Path ([IO.Path]::GetTempPath()) ('Kapsel portable test ' + [Guid]::NewGuid())
[void][IO.Directory]::CreateDirectory($work)
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead($zip)
try {
    foreach ($entry in $archive.Entries) {
        $target = [IO.Path]::GetFullPath((Join-Path $work $entry.FullName))
        if (-not $target.StartsWith($work + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase) -or
            $entry.FullName.Contains('\') -or $entry.FullName.Contains(':')) {
            throw 'Unsafe archive entry.'
        }
    }
} finally { $archive.Dispose() }
[IO.Compression.ZipFile]::ExtractToDirectory($zip, $work)
$executables = @(Get-ChildItem -LiteralPath $work -Directory | ForEach-Object {
    $file = Join-Path $_.FullName 'kapsel.exe'
    if (Test-Path -LiteralPath $file) { Get-Item -LiteralPath $file }
})
if ($executables.Count -ne 1) { throw 'Expected exactly one package root and product executable.' }
$exe = $executables[0].FullName
$package = Split-Path -Parent $exe
$audit = Get-Content -LiteralPath (Join-Path $package 'PACKAGE-AUDIT.json') -Raw | ConvertFrom-Json
if (-not (Test-Path -LiteralPath (Join-Path $package 'kapsel.portable'))) { throw 'Missing marker.' }
if ((Get-Item -LiteralPath (Join-Path $package 'kapsel.portable')).Length -ne 0) { throw 'Invalid marker.' }
if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant() -cne $audit.executable_sha256) {
    throw 'Executable audit hash mismatch.'
}
$data = Join-Path $package 'Data'
if (Test-Path -LiteralPath $data) { throw 'Archive must not contain user Data.' }
$version = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe)
if ($version.FileDescription -cne 'Kapsel' -or $version.ProductName -cne 'Kapsel' -or
    $version.InternalName -cne 'Kapsel' -or $version.OriginalFilename -cne 'kapsel.exe') {
    throw 'Windows application identity mismatch.'
}
if ($version.ProductVersion -cne $audit.version -or $version.FileVersion -cne ($audit.version + '.0')) {
    throw 'Windows version metadata mismatch.'
}
$oldPath = $env:PATH
$oldOverride = $env:KAPSEL_DATA_DIRECTORY
$oldLocal = $env:LOCALAPPDATA
$process = $null
$modules = @()
try {
    $env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
    $env:KAPSEL_DATA_DIRECTORY = Join-Path $work 'Override must remain unused'
    $env:LOCALAPPDATA = Join-Path $work 'LocalAppData must remain unused'
    foreach ($flag in @('--version', '--help')) {
        $stdout = Join-Path $work ($flag.Substring(2) + '.txt')
        $stderr = Join-Path $work ($flag.Substring(2) + '.stderr.txt')
        $process = Start-Process -FilePath $exe -ArgumentList $flag -WorkingDirectory $work -PassThru `
            -RedirectStandardOutput $stdout -RedirectStandardError $stderr
        $null = $process.Handle
        if (-not $process.WaitForExit(15000) -or $process.ExitCode -ne 0) { throw 'CLI check failed.' }
        if (Test-Path -LiteralPath $data) { throw 'CLI wrote user data.' }
    }
    if ((Get-Content -LiteralPath (Join-Path $work 'version.txt') -Raw).Trim() -cne ('Kapsel ' + $audit.version)) {
        throw 'CLI product version mismatch.'
    }
    for ($run = 0; $run -lt 2; $run++) {
        $process = Start-Process -FilePath $exe -WorkingDirectory $work -PassThru
        $deadline = [DateTime]::UtcNow.AddSeconds(25)
        do {
            Start-Sleep -Milliseconds 100
            $process.Refresh()
            if ($process.HasExited) { throw 'GUI exited before creating its window.' }
        } while ($process.MainWindowHandle -eq [IntPtr]::Zero -and [DateTime]::UtcNow -lt $deadline)
        if ($process.MainWindowHandle -eq [IntPtr]::Zero) { throw 'GUI did not open.' }
        if ($process.MainWindowTitle -cne 'Kapsel') { throw 'Unexpected process window instead of the application.' }
        foreach ($module in $process.Modules) {
            $path = $module.FileName
            if ($path.StartsWith($env:SystemRoot + '\', [StringComparison]::OrdinalIgnoreCase)) {
                $modules += $path.Replace($env:SystemRoot, '%WINDOWS%')
            } elseif ($path.StartsWith($package + '\', [StringComparison]::OrdinalIgnoreCase)) {
                $modules += $path.Replace($package, '%PACKAGE%')
            } else { throw ('Runtime module loaded outside Windows/package: ' + $module.ModuleName) }
        }
        if (-not $process.CloseMainWindow()) { throw 'Cannot request a normal close.' }
        if (-not $process.WaitForExit(15000) -or $process.ExitCode -ne 0) { throw 'Normal close/save failed.' }
        $preferences = Join-Path $data 'preferences.json'
        if (-not (Test-Path -LiteralPath $preferences)) { throw 'Portable preferences were not saved.' }
        $settings = Get-Content -LiteralPath $preferences -Raw | ConvertFrom-Json
        if ($run -eq 0) {
            $settings.FavoriteKeys = @('portable-fixture-unknown-key')
            [IO.File]::WriteAllText($preferences, ($settings | ConvertTo-Json -Depth 20),
                (New-Object Text.UTF8Encoding($false)))
            $moved = Join-Path $work 'Relocated package'
            Move-Item -LiteralPath $package -Destination $moved
            $package = $moved
            $exe = Join-Path $package 'kapsel.exe'
            $data = Join-Path $package 'Data'
        } elseif (@($settings.FavoriteKeys) -notcontains 'portable-fixture-unknown-key') {
            throw 'Relocation/restart lost existing preferences.'
        }
    }
    if ((Test-Path -LiteralPath $env:KAPSEL_DATA_DIRECTORY) -or (Test-Path -LiteralPath $env:LOCALAPPDATA)) {
        throw 'Portable test wrote to an override/per-user directory.'
    }
    $result = [ordered]@{
        schema = 1; passed = $true; tested_at_utc = [DateTime]::UtcNow.ToString('o')
        zip_sha256 = $hash; executable_sha256 = $audit.executable_sha256
        version = $audit.version; windows_build = [int]$os.BuildNumber
        product_type = [int]$os.ProductType
        architecture = 'x64'; elevated = $false
        environment_description = $EnvironmentDescription
        clean_machine_declared = $true
        checks = @('checksum', 'metadata', 'CLI-no-writes', 'system-only-PATH',
                   'GUI-startup', 'normal-close-save', 'restart', 'relocation', 'portable-isolation')
        loaded_modules = @($modules | Sort-Object -Unique)
        limitations = @('Operator declaration is required; this script cannot prove that the OS image is clean.',
                        'No real provider execution, multi-DPI, accessibility or comprehensive dynamic-path coverage.')
    }
    $parent = Split-Path -Parent $report
    [void][IO.Directory]::CreateDirectory($parent)
    $json = $result | ConvertTo-Json -Depth 10
    $stream = New-Object IO.FileStream($report, [IO.FileMode]::CreateNew)
    try {
        $bytes = (New-Object Text.UTF8Encoding($false)).GetBytes($json)
        $stream.Write($bytes, 0, $bytes.Length)
    } finally { $stream.Dispose() }
    Write-Output ('PORTABLE_CLEAN_MACHINE_CHECKS_PASSED: ' + $report)
} finally {
    if ($null -ne $process -and -not $process.HasExited) {
        [void]$process.CloseMainWindow()
    }
    $env:PATH = $oldPath
    $env:KAPSEL_DATA_DIRECTORY = $oldOverride
    $env:LOCALAPPDATA = $oldLocal
}
