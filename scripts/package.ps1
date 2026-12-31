param(
    [switch] $Offline
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
Push-Location $root
try {
    $cargoArguments = @('build', '--release', '--locked')
    if ($Offline) { $cargoArguments += '--offline' }
    & cargo @cargoArguments
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
    $version = (& cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
    $platform = (& rustc -vV | Where-Object { $_ -like 'host: *' }).Substring(6)
    if ($platform -notlike '*windows*') { throw 'Use package.sh for Unix' }
    $output = Join-Path $root "target/dist/git-unformat-$version-$platform"
    New-Item -ItemType Directory -Force -Path $output | Out-Null
    Copy-Item -LiteralPath (Join-Path $root 'target/release/git-unformat.exe') -Destination $output
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination $output
    Copy-Item -LiteralPath (Join-Path $root 'README.md') -Destination $output
    $zip = "$output.zip"
    Compress-Archive -LiteralPath $output -DestinationPath $zip -Force
    $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $(Split-Path -Leaf $zip)" | Set-Content -LiteralPath "$zip.sha256" -Encoding ascii
    $smoke = Join-Path ([IO.Path]::GetTempPath()) ("git-unformat-package-" + [Guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $smoke | Out-Null
    try {
        Expand-Archive -LiteralPath $zip -DestinationPath $smoke
        $binary = Get-ChildItem -LiteralPath $smoke -Recurse -File -Filter git-unformat.exe
        if (@($binary).Count -ne 1) { throw 'Expected exactly one binary in package' }
        $savedPath = $env:PATH
        try {
            $env:PATH = "$($binary.DirectoryName);$savedPath"
            $actual = & git unformat --version
            if ($LASTEXITCODE -ne 0 -or $actual -ne "git-unformat $version") { throw "Git dispatch failed: $actual" }
            Write-Output "Smoke: $actual"
        } finally { $env:PATH = $savedPath }
    } finally {
        $resolved=(Resolve-Path -LiteralPath $smoke).Path
        if ([IO.Path]::GetDirectoryName($resolved) -eq [IO.Path]::GetTempPath().TrimEnd('\') -and [IO.Path]::GetFileName($resolved).StartsWith('git-unformat-package-')) {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
    Write-Output "$hash  $zip"
} finally { Pop-Location }
