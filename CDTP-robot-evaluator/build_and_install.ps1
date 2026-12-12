<#
.SYNOPSIS
    YTU CDTP Grup 27 - Kalici Android APK Derleyici ve Telefona Kurulum Araci.

.DESCRIPTION
    Proje yolundaki Turkce karakter ('c') ve bosluk sorununu gecici bir ASCII
    subst surucusu (orn. P:) ile asar; kotlin.incremental=false ve
    FLUTTER_WINDOWS=false ile hem Dart AOT (gen_snapshot) hem Gradle/Kotlin
    derlemelerini sorunsuz tamamlar, ardindan ADB ile telefona kurup baslatir.

.EXAMPLE
    .\build_and_install.ps1
    .\build_and_install.ps1 -Clean
    .\build_and_install.ps1 -DebugBuild
    .\build_and_install.ps1 -RebuildRust
    .\build_and_install.ps1 -NoInstall
#>
param(
    [switch]$DebugBuild,
    [switch]$RebuildRust,
    [switch]$Clean,
    [switch]$NoInstall,
    [switch]$NoLaunch,
    [string]$Device = ""
)

$ErrorActionPreference = 'Stop'

function Read-LocalProperties {
    param([string]$Path)
    $props = @{}
    if (-not (Test-Path $Path)) { return $props }
    foreach ($line in Get-Content -Path $Path -Encoding UTF8) {
        $trimmed = $line.Trim()
        if ([string]::IsNullOrWhiteSpace($trimmed) -or $trimmed.StartsWith('#')) { continue }
        $idx = $trimmed.IndexOf('=')
        if ($idx -le 0) { continue }
        $key = $trimmed.Substring(0, $idx).Trim()
        $val = $trimmed.Substring($idx + 1).Trim()
        $val = $val -replace '\\\\', '\'
        $val = $val -replace '\\:', ':'
        $props[$key] = $val
    }
    return $props
}

$projectRoot = (Resolve-Path $PSScriptRoot).Path.TrimEnd('\')
$localProps = Read-LocalProperties -Path (Join-Path $projectRoot 'android\local.properties')

# Flutter yolu
$flutterCmd = $null
if ($localProps.ContainsKey('flutter.sdk')) {
    $candidate = Join-Path $localProps['flutter.sdk'] 'bin\flutter.bat'
    if (Test-Path $candidate) { $flutterCmd = $candidate }
}
if (-not $flutterCmd) {
    $cmd = Get-Command flutter.bat -ErrorAction SilentlyContinue
    if (-not $cmd) { $cmd = Get-Command flutter -ErrorAction SilentlyContinue }
    if ($cmd) { $flutterCmd = $cmd.Source }
}
if (-not $flutterCmd -or -not (Test-Path $flutterCmd)) {
    Write-Error "Flutter SDK bulunamadi. android\local.properties icindeki flutter.sdk ayarini kontrol edin."
    exit 1
}

# Android SDK & ADB yolu
$sdkDir = $null
if ($localProps.ContainsKey('sdk.dir') -and (Test-Path $localProps['sdk.dir'])) {
    $sdkDir = $localProps['sdk.dir']
} elseif ($env:ANDROID_HOME -and (Test-Path $env:ANDROID_HOME)) {
    $sdkDir = $env:ANDROID_HOME
} elseif ($env:LOCALAPPDATA -and (Test-Path (Join-Path $env:LOCALAPPDATA 'Android\Sdk'))) {
    $sdkDir = Join-Path $env:LOCALAPPDATA 'Android\Sdk'
}

$adbCmd = $null
if ($sdkDir) {
    $candidateAdb = Join-Path $sdkDir 'platform-tools\adb.exe'
    if (Test-Path $candidateAdb) { $adbCmd = $candidateAdb }
}
if (-not $adbCmd) {
    $cmdAdb = Get-Command adb.exe -ErrorAction SilentlyContinue
    if (-not $cmdAdb) { $cmdAdb = Get-Command adb -ErrorAction SilentlyContinue }
    if ($cmdAdb) { $adbCmd = $cmdAdb.Source }
}
if (-not $NoInstall -and (-not $adbCmd -or -not (Test-Path $adbCmd))) {
    Write-Error "adb.exe bulunamadi. Android SDK platform-tools kurulu oldugundan emin olun."
    exit 1
}

# Gradle Unix domain socket gecici dizinini ASCII yola yonlendir
$udsTmp = Join-Path $env:USERPROFILE '.gradle\udstmp'
if (-not (Test-Path $udsTmp)) {
    New-Item -ItemType Directory -Force -Path $udsTmp | Out-Null
}
if ([string]::IsNullOrWhiteSpace($env:JAVA_TOOL_OPTIONS)) {
    $env:JAVA_TOOL_OPTIONS = "-Djdk.net.unixdomain.tmpdir=$udsTmp"
} elseif ($env:JAVA_TOOL_OPTIONS -notmatch 'jdk\.net\.unixdomain\.tmpdir') {
    $env:JAVA_TOOL_OPTIONS = "$($env:JAVA_TOOL_OPTIONS) -Djdk.net.unixdomain.tmpdir=$udsTmp"
}

# Android APK derlemesinde Windows Gelistirici Modu (symlink) gereksinimini devre disi birak
$env:FLUTTER_WINDOWS = 'false'

# Bos ASCII surucu harfi bul (gen_snapshot ve Flutter araclari Turkce karakterli yolda cokmesin)
$usedDrives = (Get-PSDrive -PSProvider FileSystem).Name
$letter = @('P','X','Y','Z','Q','R','S','T','U','V','W') | Where-Object { $usedDrives -notcontains $_ } | Select-Object -First 1
if (-not $letter) {
    Write-Error "Gecici subst eslemesi icin bos surucu harfi bulunamadi."
    exit 1
}
$drv = "${letter}:"

Write-Host "=== Proje Eslemesi: $drv -> $projectRoot ===" -ForegroundColor Cyan
& subst $drv "$projectRoot"
if ($LASTEXITCODE -ne 0) {
    Write-Error "subst komutu basarisiz oldu ($drv)."
    exit 1
}

$pushed = $false
try {
    # Opsiyonel Rust cekirdek derlemesi
    if ($RebuildRust) {
        Write-Host "=== Rust cekirdek (arm64-v8a) yeniden derleniyor ===" -ForegroundColor Cyan
        $cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
        if (Test-Path $cargoBin) {
            $env:PATH = "$cargoBin;$env:PATH"
        }
        if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
            Write-Error "cargo bulunamadi ($cargoBin)."
            exit 1
        }
        $ndkRoot = if ($sdkDir) { Join-Path $sdkDir 'ndk' } else { $null }
        if ($ndkRoot -and (Test-Path $ndkRoot)) {
            $latestNdk = Get-ChildItem -Path $ndkRoot -Directory | Sort-Object Name -Descending | Select-Object -First 1
            if ($latestNdk) {
                $env:ANDROID_NDK_HOME = $latestNdk.FullName
                Write-Host "Kullanilan NDK: $($env:ANDROID_NDK_HOME)" -ForegroundColor DarkGray
            }
        }
        Push-Location "$drv\rust_core"
        $pushed = $true
        & cargo ndk -t arm64-v8a -o ..\android\app\src\main\jniLibs build --release
        if ($LASTEXITCODE -ne 0) {
            Write-Error "cargo ndk derlemesi basarisiz oldu."
            exit 1
        }
        Pop-Location
        $pushed = $false
    }

    $rustLib = "$drv\android\app\src\main\jniLibs\arm64-v8a\librobot_core.so"
    if (-not (Test-Path $rustLib)) {
        Write-Error "Rust kutuphanesi bulunamadi: $rustLib. Ilk kurulumda -RebuildRust parametresi ile calistirin."
        exit 1
    }

    Push-Location "$drv\"
    $pushed = $true

    if ($Clean) {
        Write-Host "=== Derleme onbellegi temizleniyor (flutter clean) ===" -ForegroundColor Cyan
        & $flutterCmd clean
        if ($LASTEXITCODE -ne 0) {
            Write-Error "flutter clean basarisiz oldu (exit code: $LASTEXITCODE)."
            exit $LASTEXITCODE
        }
    }

    if ($DebugBuild) {
        Write-Host "=== Debug APK derleniyor (arm64-v8a) ===" -ForegroundColor Cyan
        & $flutterCmd build apk --debug --target-platform android-arm64
        $apkRel = 'build\app\outputs\flutter-apk\app-debug.apk'
    } else {
        Write-Host "=== Release APK derleniyor (arm64-v8a) ===" -ForegroundColor Cyan
        & $flutterCmd build apk --release --target-platform android-arm64
        $apkRel = 'build\app\outputs\flutter-apk\app-release.apk'
    }

    if ($LASTEXITCODE -ne 0) {
        Write-Error "Flutter APK derlemesi basarisiz oldu (exit code: $LASTEXITCODE)."
        exit $LASTEXITCODE
    }

    $apkDrivePath = Join-Path "$drv\" $apkRel
    $apkHostPath = Join-Path $projectRoot $apkRel
    if (-not (Test-Path $apkDrivePath)) {
        Write-Error "APK dosyasi olusmadi: $apkHostPath"
        exit 1
    }

    $apkSizeMb = [math]::Round((Get-Item $apkDrivePath).Length / 1MB, 2)
    Write-Host "APK hazir ($apkSizeMb MB): $apkHostPath" -ForegroundColor Green

    if (-not $NoInstall) {
        Write-Host "=== Bagli Android cihaz araniyor ===" -ForegroundColor Cyan
        $rawDevices = & $adbCmd devices
        if ($LASTEXITCODE -ne 0) {
            Write-Error "adb devices calistirilamadi."
            exit 1
        }

        $connected = @()
        $unauthorized = @()
        foreach ($dLine in $rawDevices) {
            if ($dLine -match '^(\S+)\s+device\b') {
                $connected += $Matches[1]
            } elseif ($dLine -match '^(\S+)\s+unauthorized\b') {
                $unauthorized += $Matches[1]
            }
        }

        if ($connected.Count -eq 0) {
            if ($unauthorized.Count -gt 0) {
                Write-Error "Cihaz yetkisiz (unauthorized: $($unauthorized -join ', ')). Telefon ekranindan USB hata ayiklama iznini onaylayin."
            } else {
                Write-Error "Bagli Android cihaz bulunamadi. USB kablosunu ve USB hata ayiklama ayarini kontrol edin."
            }
            exit 1
        }

        $targetSerial = if ([string]::IsNullOrWhiteSpace($Device)) {
            $connected[0]
        } elseif ($connected -contains $Device) {
            $Device
        } else {
            Write-Error "Belirtilen cihaz bagli degil: $Device (Bagli cihazlar: $($connected -join ', '))"
            exit 1
        }

        Write-Host "=== APK telefona kuruluyor ($targetSerial) ===" -ForegroundColor Cyan
        & $adbCmd -s $targetSerial install -r -d "$apkDrivePath"
        if ($LASTEXITCODE -ne 0) {
            Write-Error "adb install basarisiz oldu (exit code: $LASTEXITCODE). Xiaomi/HyperOS cihazlarda 'USB uzerinden yukle' iznini acin."
            exit $LASTEXITCODE
        }

        if (-not $NoLaunch) {
            Write-Host "=== Uygulama baslatiliyor ===" -ForegroundColor Cyan
            & $adbCmd -s $targetSerial shell am start -n tr.edu.yildiz.eef.robot_evaluator/.MainActivity
            if ($LASTEXITCODE -ne 0) {
                Write-Warning "Uygulama kuruldu ancak otomatik baslatilamadi."
            }
        }

        Write-Host "BASARILI: Uygulama $targetSerial cihazina kuruldu." -ForegroundColor Green
    } else {
        Write-Host "BASARILI: Yalnizca APK derlendi (-NoInstall)." -ForegroundColor Green
    }
} finally {
    if ($pushed) {
        Pop-Location
    }
    & subst $drv /D | Out-Null
}
