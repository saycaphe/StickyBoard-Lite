$ErrorActionPreference = "Stop"

$sdk = "C:\Android\Sdk"
$bt = Join-Path $sdk "build-tools\35.0.0"
$androidJar = Join-Path $sdk "platforms\android-34\android.jar"

$proj = "C:\Dev\StickyBoard-Lite\android"
$out = Join-Path $proj "build"
$gen = Join-Path $out "gen"
$cls = Join-Path $out "classes"
$dex = Join-Path $out "dex"
$resZip = Join-Path $out "res.zip"
$unaligned = Join-Path $out "app-unaligned.apk"
$aligned = Join-Path $out "app-aligned.apk"
$signed = Join-Path $proj "StickyBoard-Lite.apk"

if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Force -Path $gen, $cls, $dex | Out-Null

# 1. Compile resources with aapt2
& (Join-Path $bt "aapt2.exe") compile --dir (Join-Path $proj "res") -o $resZip
if ($LASTEXITCODE -ne 0) { throw "aapt2 compile failed" }

# 2. Link resources & generate R.java + base APK
& (Join-Path $bt "aapt2.exe") link -o $unaligned `
    -I $androidJar `
    --manifest (Join-Path $proj "AndroidManifest.xml") `
    --java $gen `
    --min-sdk-version 26 `
    --target-sdk-version 34 `
    $resZip
if ($LASTEXITCODE -ne 0) { throw "aapt2 link failed" }

# 3. Compile Java sources (Java 8 bytecode for universal Android compatibility)
$javaFiles = Get-ChildItem -Path (Join-Path $proj "src"), $gen -Recurse -Filter "*.java" | Select-Object -ExpandProperty FullName
& javac -encoding UTF-8 -source 8 -target 8 -classpath $androidJar -d $cls $javaFiles
if ($LASTEXITCODE -ne 0) { throw "javac failed" }

# 4. Convert .class to classes.dex using d8
$classFiles = Get-ChildItem -Path $cls -Recurse -Filter "*.class" | Select-Object -ExpandProperty FullName
& (Join-Path $bt "d8.bat") --min-api 26 --lib $androidJar --output $dex $classFiles
if ($LASTEXITCODE -ne 0) { throw "d8 failed" }

# 5. Add classes.dex into APK zip cleanly via ZipFile
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::Open($unaligned, [System.IO.Compression.ZipArchiveMode]::Update)
try {
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, (Join-Path $dex "classes.dex"), "classes.dex", [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
} finally {
    $zip.Dispose()
}

# 6. zipalign
& (Join-Path $bt "zipalign.exe") -f -p 4 $unaligned $aligned
if ($LASTEXITCODE -ne 0) { throw "zipalign failed" }

# 7. Sign with local debug keystore (create if missing)
$keystore = Join-Path $env:USERPROFILE ".android\debug.keystore"
if (-not (Test-Path $keystore)) {
    New-Item -ItemType Directory -Force -Path (Split-Path $keystore) | Out-Null
    & keytool -genkeypair -v -keystore $keystore -storepass android -alias androiddebugkey -keypass android -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=StickyBoard,O=Android,C=VN"
}
& (Join-Path $bt "apksigner.bat") sign --ks $keystore --ks-pass pass:android --key-pass pass:android --ks-key-alias androiddebugkey --out $signed $aligned
if ($LASTEXITCODE -ne 0) { throw "apksigner failed" }

& (Join-Path $bt "apksigner.bat") verify --print-certs $signed | Select-Object -First 4
$info = Get-Item $signed
Write-Host ("APK_BUILT_OK=" + $info.FullName + " SIZE=" + $info.Length + " bytes")
