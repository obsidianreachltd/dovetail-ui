# Installs the `dovetail` command for Dovetail UI on Windows, for this
# user, with no administrator (M31, D0039). In PowerShell:
#
#     irm https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.ps1 | iex
#
# Run it again, or `dovetail update`, to update. Remove it with:
#
#     $env:DOVETAIL_UNINSTALL = 1; irm https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.ps1 | iex
#
# or, with the script saved, `.\install.ps1 -Uninstall`.
#
# Settings, all optional:
#   DOVETAIL_VERSION          the version to install, such as 0.2.0, instead of the latest
#   DOVETAIL_HOME             where to install, instead of %LOCALAPPDATA%\Programs\Dovetail; the command goes in its bin folder
#   DOVETAIL_ARCHIVE          install from this archive on disk instead of downloading one
#   DOVETAIL_SUMS             a SHA256SUMS file to check DOVETAIL_ARCHIVE against
#   DOVETAIL_NO_MODIFY_PATH   set to 1 to leave the user's PATH alone
#   DOVETAIL_UNINSTALL        set to 1 to remove dovetail instead
#
# It runs through `iex` in the user's own PowerShell, so it never calls
# `exit`, which would close their window: a failure is thrown instead.
# It works in Windows PowerShell 5.1 and PowerShell 7.

$DovetailArgs = $args

# In a block of its own, so nothing is left defined in the user's session.
& {

function Install-Dovetail {
    $ErrorActionPreference = 'Stop'
    # Invoke-WebRequest's progress bar makes downloads much slower in
    # Windows PowerShell 5.1.
    $ProgressPreference = 'SilentlyContinue'
    # Windows PowerShell 5.1 may not offer TLS 1.2 unless asked.
    [Net.ServicePointManager]::SecurityProtocol =
        [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repository = 'https://github.com/obsidianreachltd/dovetail-ui'
    $home_ = if ($env:DOVETAIL_HOME) { $env:DOVETAIL_HOME } else { Join-Path $env:LOCALAPPDATA 'Programs\Dovetail' }
    $bin = Join-Path $home_ 'bin'

    $uninstall = ($DovetailArgs -contains '-Uninstall') -or ($env:DOVETAIL_UNINSTALL -eq '1')
    if ($uninstall) {
        Uninstall-Dovetail $home_ $bin
        return
    }

    $arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    $target = switch ($arch) {
        'AMD64' { 'x86_64-pc-windows-msvc' }
        'ARM64' { 'aarch64-pc-windows-msvc' }
        default { throw "There is no dovetail for Windows on $arch yet." }
    }

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("dovetail-install-" + [Guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        $sums = $null
        if ($env:DOVETAIL_ARCHIVE) {
            $archive = $env:DOVETAIL_ARCHIVE
            $name = Split-Path $archive -Leaf
            if ($env:DOVETAIL_SUMS) { $sums = $env:DOVETAIL_SUMS }
        } else {
            $base = if ($env:DOVETAIL_VERSION) {
                "$repository/releases/download/v$($env:DOVETAIL_VERSION.TrimStart('v'))"
            } else {
                "$repository/releases/latest/download"
            }
            $sums = Join-Path $tmp 'SHA256SUMS'
            Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS" -OutFile $sums
            # The archive's name, with its version, from the list of checksums.
            $pattern = "\s\*?(dovetail-\S+-$target\.zip)$"
            $line = Get-Content $sums | Where-Object { $_ -match $pattern } | Select-Object -First 1
            if (-not ($line -match $pattern)) { throw "The release has no dovetail for $target." }
            $name = $Matches[1]
            $archive = Join-Path $tmp $name
            Write-Host "Downloading $name"
            Invoke-WebRequest -UseBasicParsing -Uri "$base/$name" -OutFile $archive
        }

        if ($sums) {
            $pattern = "^([0-9a-fA-F]{64})\s+\*?$([Regex]::Escape($name))$"
            $entry = Get-Content $sums | Where-Object { $_ -match $pattern } | Select-Object -First 1
            if (-not ($entry -match $pattern)) { throw "SHA256SUMS has no checksum for $name." }
            $want = $Matches[1].ToLowerInvariant()
            $got = (Get-FileHash -Algorithm SHA256 -Path $archive).Hash.ToLowerInvariant()
            if ($want -ne $got) { throw "The checksum of $name does not match. Try again." }
        } else {
            Write-Host "No SHA256SUMS given, so $name is not checked."
        }

        Expand-Archive -Path $archive -DestinationPath $tmp -Force
        $folder = Join-Path $tmp ([IO.Path]::GetFileNameWithoutExtension($name))
        if (-not (Test-Path (Join-Path $folder 'dovetail.exe'))) { throw "$name has no dovetail.exe in it." }

        New-Item -ItemType Directory -Force -Path $bin | Out-Null
        # Copies left aside by an earlier update, once nothing runs them.
        Get-ChildItem -Path $bin -Filter '*.old-*' -ErrorAction SilentlyContinue |
            ForEach-Object { Remove-Item $_.FullName -Force -ErrorAction SilentlyContinue }
        foreach ($program in 'dovetail.exe', 'dovetail-installer.exe') {
            $from = Join-Path $folder $program
            if (-not (Test-Path $from)) { continue }
            $to = Join-Path $bin $program
            if (Test-Path $to) {
                # Windows will not overwrite a program that is running, as
                # dovetail.exe is under `dovetail update`, but it can be
                # renamed aside.
                # It is removed now if nothing runs it, or next time.
                $aside = "$to.old-$([Guid]::NewGuid().ToString('N'))"
                Move-Item -Path $to -Destination $aside -Force
                Remove-Item -Path $aside -Force -ErrorAction SilentlyContinue
            }
            Copy-Item -Path $from -Destination $to
        }
        foreach ($file in 'LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE', 'README.txt') {
            $from = Join-Path $folder $file
            if (Test-Path $from) { Copy-Item -Path $from -Destination (Join-Path $home_ $file) -Force }
        }
    } finally {
        Remove-Item -Recurse -Force -Path $tmp -ErrorAction SilentlyContinue
    }

    $version = & (Join-Path $bin 'dovetail.exe') --version
    Write-Host "Installed $version in $bin."
    Add-DovetailToPath $bin

    if (-not (Get-Command cargo -ErrorAction SilentlyContinue) -and
        -not (Test-Path (Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'))) {
        Write-Host ''
        Write-Host 'Dovetail needs Rust to build applications. Install it from https://rustup.rs.'
    }
    Write-Host ''
    Write-Host 'Make an application and run it:'
    Write-Host ''
    Write-Host '    dovetail new my-app'
    Write-Host '    cd my-app'
    Write-Host '    dovetail dev'
}

# The user's PATH from the registry, unexpanded, so entries such as
# %USERPROFILE%\bin stay as they are.
function Get-UserPath {
    $key = Get-Item -Path 'HKCU:\Environment'
    $key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
}

function Set-UserPath($value) {
    Set-ItemProperty -Path 'HKCU:\Environment' -Name 'Path' -Value $value -Type ExpandString
    # Tells running programs, such as Explorer, that the environment
    # changed, so new terminals see the new PATH.
    [Environment]::SetEnvironmentVariable('DOVETAIL_PATH_CHANGED', '1', 'User')
    [Environment]::SetEnvironmentVariable('DOVETAIL_PATH_CHANGED', $null, 'User')
}

function Test-InPath($path, $bin) {
    $path -split ';' | Where-Object { $_.TrimEnd('\') -ieq $bin.TrimEnd('\') }
}

function Add-DovetailToPath($bin) {
    if (-not (Test-InPath $env:Path $bin)) { $env:Path = "$bin;$env:Path" }
    if ($env:DOVETAIL_NO_MODIFY_PATH -eq '1') { return }
    $path = Get-UserPath
    if (Test-InPath $path $bin) { return }
    if ($path) { $path = "$bin;$path" } else { $path = $bin }
    Set-UserPath $path
    Write-Host "Added $bin to your PATH. New terminals will find dovetail."
}

function Uninstall-Dovetail($home_, $bin) {
    if (Test-Path (Join-Path $bin 'dovetail.exe')) {
        Remove-Item -Recurse -Force -Path $home_
        Write-Host "Removed $home_."
    } else {
        Write-Host "dovetail is not installed in $home_."
    }
    $path = Get-UserPath
    if (Test-InPath $path $bin) {
        $kept = ($path -split ';' | Where-Object { $_ -and $_.TrimEnd('\') -ine $bin.TrimEnd('\') }) -join ';'
        Set-UserPath $kept
        Write-Host 'Removed dovetail from your PATH.'
    }
}

Install-Dovetail
}
