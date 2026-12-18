# SPDX-License-Identifier: Apache-2.0
#
# Meltemi installer (Windows, PowerShell). Short and auditable on purpose: read
# it before running it, and verify its published hash. It verifies the release
# checksum and refuses on a mismatch — no blind execution.
#
# Manual equivalent (if you prefer not to run this):
#   1. Download meltemi-Windows.zip and SHA256SUMS from the release page.
#   2. Verify: Get-FileHash meltemi-Windows.zip -Algorithm SHA256 against SHA256SUMS.
#   3. Verify its signature: gh attestation verify meltemi-Windows.zip --repo askenaz-dev/meltemi
#      --signer-workflow askenaz-dev/meltemi/.github/workflows/release.yml (docs/release.md).
#   4. Extract meltemi.exe, meltemid.exe and the two meltemi-*-acp.exe adapters
#      into a directory on your PATH. Keep the adapters BESIDE the daemon: that
#      is where it looks for them.
#   5. Create the alias: a `mel.cmd` shim that calls meltemi.exe.
#
# The one thing it changes outside the install directory: it puts that
# directory first on your user PATH (HKCU\Environment) and tells Windows, so a
# new terminal and the desktop app both find meltemi and meltemid.
#
# Usage:
#   $env:MELTEMI_VERSION = "v0.1.0"; ./install.ps1 [-InstallDir <dir>]
# Default install dir: $env:LOCALAPPDATA\Programs\meltemi

param(
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\meltemi"
)
$ErrorActionPreference = "Stop"

$version = if ($env:MELTEMI_VERSION) { $env:MELTEMI_VERSION } else { "latest" }
# Canonical download base — declared once in docs/release.md and verified by
# core/meltemid/tests/release.rs; override only for a local mirror while testing.
$baseUrl = if ($env:MELTEMI_BASE_URL) { $env:MELTEMI_BASE_URL } else { "https://github.com/askenaz-dev/meltemi/releases" }
# The two shapes the host serves: the version-free redirector for the latest
# release, and the tagged path for a pinned one. `latest` is NOT a tag, so
# asking for `download/latest/<asset>` is a 404 — the mistake this guards.
$assetBase = if ($version -eq "latest") { "$baseUrl/latest/download" } else { "$baseUrl/download/$version" }
$asset = "meltemi-Windows.zip"

$tmp = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ("meltemi-" + [System.Guid]::NewGuid()))
try {
    Write-Host "Downloading $asset ($version)..."
    Invoke-WebRequest -Uri "$assetBase/$asset" -OutFile (Join-Path $tmp $asset)
    Invoke-WebRequest -Uri "$assetBase/SHA256SUMS" -OutFile (Join-Path $tmp "SHA256SUMS")

    Write-Host "Verifying checksum..."
    $expected = (Select-String -Path (Join-Path $tmp "SHA256SUMS") -Pattern ([regex]::Escape($asset))).Line.Split(" ")[0].Trim()
    $actual = (Get-FileHash (Join-Path $tmp $asset) -Algorithm SHA256).Hash.ToLower()
    if ($actual -ne $expected.ToLower()) {
        throw "checksum mismatch: refusing to install"
    }

    Write-Host "Installing to $InstallDir..."
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    # Everything in the archive lands in one directory, which is what the daemon
    # expects: it probes its own directory for the ACP adapters that ship with it.
    Expand-Archive -Path (Join-Path $tmp $asset) -DestinationPath $InstallDir -Force
    foreach ($required in @("meltemi.exe", "meltemid.exe", "meltemi-claude-acp.exe", "meltemi-codex-acp.exe")) {
        if (-not (Test-Path (Join-Path $InstallDir $required))) {
            throw "the archive did not contain $required : refusing a partial installation"
        }
    }

    # The short alias `mel` -> meltemi (a .cmd shim on the PATH).
    $shim = "@echo off`r`n`"%~dp0meltemi.exe`" %*`r`n"
    Set-Content -Path (Join-Path $InstallDir "mel.cmd") -Value $shim -NoNewline

    Write-Host "Installed in ${InstallDir}: meltemi.exe, meltemid.exe, the alias 'mel',"
    Write-Host "and the ACP adapters meltemi-claude-acp.exe and meltemi-codex-acp.exe."

    # On the user's PATH. The value is read raw and written back as
    # REG_EXPAND_SZ, so entries such as %USERPROFILE%\bin keep their variables
    # ([Environment]::SetEnvironmentVariable would expand them for good).
    $dir = (Resolve-Path $InstallDir).Path.TrimEnd('\')
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey("Environment")
    try {
        $raw = [string]$key.GetValue("Path", "", [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        $entries = @($raw.Split(";") | Where-Object { $_ })
        $present = $entries | Where-Object { [Environment]::ExpandEnvironmentVariables($_).TrimEnd('\') -eq $dir }
        if ($present) {
            Write-Host "$dir is already on your user PATH."
        }
        else {
            # First, so this installation wins over an older meltemi.exe that
            # is also on the user PATH.
            $key.SetValue("Path", ((@($dir) + $entries) -join ";"), [Microsoft.Win32.RegistryValueKind]::ExpandString)
            # Explorer, and the desktop app it launches, read the new value only
            # once told that the environment changed (WM_SETTINGCHANGE).
            if (-not ("MeltemiInstaller.Native" -as [type])) {
                Add-Type -Namespace MeltemiInstaller -Name Native -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint msg, UIntPtr wParam, string lParam, uint flags, uint timeout, out UIntPtr result);'
            }
            $result = [UIntPtr]::Zero
            [void][MeltemiInstaller.Native]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [UIntPtr]::Zero, "Environment", 2, 5000, [ref]$result)
            Write-Host "Added $dir to your user PATH. Terminals opened from now on find meltemi."
        }
    }
    finally {
        $key.Close()
    }
    # And this shell, so `meltemi` answers right away.
    if (-not ($env:Path.Split(";") | Where-Object { $_.TrimEnd('\') -eq $dir })) {
        $env:Path = "$dir;$env:Path"
    }
}
finally {
    Remove-Item -Recurse -Force $tmp
}
