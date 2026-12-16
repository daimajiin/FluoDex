param(
    [Parameter(Mandatory = $true)]
    [string] $Executable
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$executablePath = (Resolve-Path -LiteralPath $Executable).Path
if (!(Test-Path -LiteralPath $executablePath -PathType Leaf)) {
    throw "Windows executable not found: $Executable"
}

# GitHub Windows runners have Visual Studio's MSVC tools. The Developer
# Command Prompt need not be active: locate DUMPBIN via PATH or vswhere.
$command = Get-Command dumpbin.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
if ($null -ne $command) {
    $dumpbin = $command.Source
} else {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (!(Test-Path -LiteralPath $vswhere -PathType Leaf)) {
        throw 'Cannot verify Windows CRT imports: vswhere.exe not found.'
    }
    $locations = @(& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe')
    if ($LASTEXITCODE -ne 0) {
        throw "vswhere failed with code $LASTEXITCODE"
    }
    $dumpbin = $locations | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
    if ([string]::IsNullOrWhiteSpace($dumpbin)) {
        throw 'Cannot verify Windows CRT imports: DUMPBIN not found.'
    }
}

# /IMPORTS covers both normal imports and delay-loaded DLL imports.
Write-Host "Checking DLL imports of $executablePath"
Write-Host "Using $dumpbin"
$importOutput = @(& $dumpbin /NOLOGO /IMPORTS $executablePath 2>&1)
if ($LASTEXITCODE -ne 0) {
    $importOutput | Write-Host
    throw "DUMPBIN /IMPORTS failed with code $LASTEXITCODE"
}

# Collect DLL names on their own lines or elsewhere in the DUMPBIN report.
# Refuse to pass an empty/unreadable import table.
$dlls = @(
    foreach ($line in $importOutput) {
        foreach ($match in [regex]::Matches([string]$line, '(?i)\b[A-Z0-9_.-]+\.dll\b')) {
            $match.Value.ToLowerInvariant()
        }
    }
)
$dlls = @($dlls | Sort-Object -Unique)
if ($dlls.Count -eq 0) {
    $importOutput | Write-Host
    throw 'DUMPBIN returned no imported DLLs; cannot confirm the runtime linkage.'
}
Write-Host 'Imported DLLs:'
$dlls | ForEach-Object { Write-Host "  $_" }

# Versioned Visual C++ Redistributable libraries must not appear in the EXE's
# normal or delayed imports. Windows system DLLs (e.g. msvcrt.dll,
# ucrtbase.dll, kernel32.dll and api-ms-win-* API sets) are not the separate
# VC Redistributable and may still be imported.
$externalRuntime = @($dlls | Where-Object {
    $_ -match '^(?:vcruntime\d|msvcp\d|msvcr\d|concrt\d|vcomp\d|vcamp\d|vccorlib\d|mfcm?\d).*\.dll$'
})
if ($externalRuntime.Count -gt 0) {
    throw "Windows build still needs Visual C++ Redistributable: $($externalRuntime -join ', '). Check the +crt-static flag and native libraries."
}
Write-Host 'PASS: no versioned Visual C++ Redistributable DLLs are imported.'
