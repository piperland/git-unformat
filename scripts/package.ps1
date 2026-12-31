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
            $fixture = Join-Path $smoke 'fixture'
            New-Item -ItemType Directory -Path $fixture | Out-Null
            function Invoke-FixtureGit {
                & git -c core.fsmonitor=false -C $fixture @args
                if ($LASTEXITCODE -ne 0) { throw "Git fixture failed: $args" }
            }
            Invoke-FixtureGit init -q -b main
            Invoke-FixtureGit config user.name Fixture
            Invoke-FixtureGit config user.email fixture@example.invalid
            Invoke-FixtureGit config commit.gpgsign false
            Invoke-FixtureGit config core.autocrlf false
            Invoke-FixtureGit config core.fsmonitor false
            Invoke-FixtureGit config core.hooksPath .git/hooks
            $file = Join-Path $fixture 'source.js'
            $encoding = [Text.UTF8Encoding]::new($false)
            $base = "function f(x) {`n  return x < 3;`n}`n"
            $mixed = "function f( x ) {`n    return x <= 3`n}`n`n"
            $expected = "function f(x) {`n  return x <= 3;`n}`n"
            [IO.File]::WriteAllText($file, $base, $encoding)
            Invoke-FixtureGit add source.js
            Invoke-FixtureGit commit -qm fixture
            [IO.File]::WriteAllText($file, $mixed, $encoding)
            Invoke-FixtureGit unformat --diff | Out-Null
            if ([IO.File]::ReadAllText($file) -cne $mixed) { throw 'Preview mutated the worktree' }
            Invoke-FixtureGit unformat --apply | Out-Null
            if ([IO.File]::ReadAllText($file) -cne $expected) { throw 'Packaged cleanup mismatch' }
            Invoke-FixtureGit unformat --undo | Out-Null
            if ([IO.File]::ReadAllText($file) -cne $mixed) { throw 'Packaged undo mismatch' }
            Write-Output 'Packaged preview, apply and undo passed.'
        } finally { $env:PATH = $savedPath }
    } finally {
        $resolved=(Resolve-Path -LiteralPath $smoke).Path
        if ([IO.Path]::GetDirectoryName($resolved) -eq [IO.Path]::GetTempPath().TrimEnd('\') -and [IO.Path]::GetFileName($resolved).StartsWith('git-unformat-package-')) {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
    Write-Output "$hash  $zip"
} finally { Pop-Location }
