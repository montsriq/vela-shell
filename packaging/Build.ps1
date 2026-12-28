#requires -Version 7.2
[CmdletBinding()]
param([string]$ISCC='ISCC.exe',[switch]$Sign)
$ErrorActionPreference='Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$env:CARGO_ENCODED_RUSTFLAGS=(@('-C','target-feature=+crt-static',"--remap-path-prefix=$env:USERPROFILE=/build","--remap-path-prefix=$($env:USERPROFILE.Replace('\','/'))=/build") -join [char]31)
$env:CARGO_PROFILE_FAST_STRIP='true'
$env:CARGO_PROFILE_FAST_INCREMENTAL='false'
$shell='vendor/smooth/Cargo.toml'
$build='vendor/smooth/target/fast/VelaShell.exe'
$tools='rust-explorer','rtaskmgr-win32','rs-du','rust-settings','photoview','wintools','vela-cinema'
$packages=foreach($tool in $tools){'-p';$tool}
cargo build --locked --release --target-dir target @packages -p winrust-sign --features rtaskmgr-win32/standalone
if($LASTEXITCODE){throw 'Tools build failed'}
cargo build --locked --manifest-path $shell --profile fast --target-dir vendor/smooth/target -p smooth-shell
if($LASTEXITCODE){throw 'Shell build failed'}
$version=(Get-Item $build).VersionInfo.FileVersion
if($version -notmatch '^\d+\.\d+\.\d+$'){throw 'Missing file version'}
foreach($p in @($build)+@($tools | ForEach-Object {"target/release/$_.exe"})){
    $bytes=[IO.File]::ReadAllBytes((Resolve-Path $p))
    foreach($encoding in [Text.Encoding]::ASCII,[Text.Encoding]::Unicode){
        if($encoding.GetString($bytes).Contains($env:USERPROFILE,[StringComparison]::OrdinalIgnoreCase)){throw "Local path in $p"}
    }
}
$all=foreach($m in 'Cargo.toml',$shell){
    $json=cargo metadata --manifest-path $m --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc
    if($LASTEXITCODE){throw 'Missing Cargo metadata'}
    ($json | ConvertFrom-Json).packages
}
$licenses=foreach($pkg in $all | Sort-Object id -Unique){
    if(!$pkg.source -and $pkg.name -notin 'smooth-compose','smooth-motion','smooth-shapes'){continue}
    "===== $($pkg.name) $($pkg.version) | $($pkg.license) | $($pkg.repository) ====="
    $files=@(Get-ChildItem -LiteralPath (Split-Path $pkg.manifest_path) -File | Where-Object Name -Match '^(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT|UNLICENSE)')
    if(!$files -and $pkg.name -in 'fxhash','mac','match_token' -and $pkg.license -match 'Apache-2\.0'){
        if($pkg.name -eq 'fxhash'){'Copyright 2015 The Rust Project Developers.'}
        $files=Get-Item 'LICENSE-APACHE'
    }elseif(!$files -and $pkg.name -eq 'selectors' -and $pkg.license -eq 'MPL-2.0'){
        "Source: https://crates.io/crates/selectors/$($pkg.version)"
        $files=Get-Item 'packaging/selectors-LICENSE-MPL-2.0'
    }elseif(!$files){
        $name=if($pkg.name -in 'webview2-com-sys','webview2-com-macros'){'webview2-com'}else{$pkg.name}
        $files=Get-Item "packaging/$name-LICENSE-MIT"
    }
    foreach($f in $files){$f.Name;Get-Content -LiteralPath $f.FullName -Raw}
}
Set-Content -Path target/ThirdParty.txt -Value $licenses -Encoding utf8
& $ISCC /Qp "/DVersion=$version" packaging/VelaShell.iss
if($LASTEXITCODE){throw 'Installer build failed'}
$exe='target/dist/VelaShell-Setup.exe'
$hash=(Get-FileHash $exe).Hash.ToLowerInvariant()
$manifest='target/dist/manifest.txt'
[IO.File]::WriteAllLines((Join-Path $PWD $manifest),@('winrust-manifest 1',"version v$version","$hash VelaShell-Setup.exe"))
if($Sign){
    if(!$env:WINRUST_SIGNING_KEY){throw 'Set WINRUST_SIGNING_KEY to the private key path'}
    & target/release/winrust-sign.exe sign $manifest target/dist/manifest.sig
    if($LASTEXITCODE){throw 'Signing failed'}
}
"Vela Shell $version SHA256 $hash"
