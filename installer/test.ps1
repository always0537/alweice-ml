# Tests the installers in target/installer by running them. The workflow
# .github/workflows/installer.yml builds everything this script needs.
param(
    [Parameter(Mandatory)] [string] $AppVersion
)

# This script deletes installed programs and user data, so it must never do
# anything on a computer that somebody uses.
if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'This script changes the computer. It only runs on a GitHub runner.'
}

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$target = Join-Path (Split-Path $PSScriptRoot) 'target'
$logs = Join-Path $target 'installer-logs'
$setup1 = "$target\installer\alweice-ml-0.0.1-setup.exe"
$setup2 = "$target\installer\alweice-ml-0.0.2-setup.exe"
$setupFailHash = "$target\installer\alweice-ml-0.0.2-fail-hash.exe"
$setupFailLate = "$target\installer\alweice-ml-0.0.2-fail-late.exe"
$setupApp = "$target\installer\alweice-ml-$AppVersion-setup.exe"

$updateServer = "$target\test-app-1\debug\update-server.exe"

$appFolder = "$env:LOCALAPPDATA\Programs\Alweice-ML"
$exe = "$appFolder\alweice-ml.exe"
$oldExe = "$exe.old"
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Alweice-ML.lnk'
$uninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{4678854F-1DB4-4755-B252-AF0E112D1421}_is1'
$localData = "$env:LOCALAPPDATA\Alweice-ML"
$appMutex = 'Local\Alweice-ML'
$setupMutex = 'Local\Alweice-ML-Setup'

$hash1 = (Get-FileHash "$target\test-app-1\debug\installer-test-app.exe").Hash
$hash2 = (Get-FileHash "$target\test-app-2\debug\installer-test-app.exe").Hash

# --- Helpers ---

function Assert([bool] $condition, [string] $message) {
    if (-not $condition) { throw $message }
}

function Assert-Equal($found, $expected, [string] $what) {
    Assert ($found -eq $expected) "${what}: expected '$expected', found '$found'"
}

# The limit only keeps a broken test from waiting forever.
function Wait-Until([string] $what, [scriptblock] $condition) {
    $deadline = (Get-Date).AddSeconds(60)
    while (-not (& $condition)) {
        if ((Get-Date) -gt $deadline) { throw "gave up waiting until $what" }
        Start-Sleep -Milliseconds 100
    }
}

function Start-Quiet([string] $program, [string[]] $options) {
    $script:logNumber++
    $test = $script:testName -replace '[^\w]+', '-'
    $log = Join-Path $logs ('{0:d2}-{1}.log' -f $script:logNumber, $test)
    $all = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/SP-', '/NORESTART', "/LOG=`"$log`"") + $options
    $process = Start-Process $program -ArgumentList $all -PassThru
    # Without reading the handle now, ExitCode can be empty later.
    $null = $process.Handle
    [pscustomobject]@{ Process = $process; Log = $log }
}

function Wait-Quiet($started) {
    if (-not $started.Process.WaitForExit(180000)) {
        $started.Process.Kill($true)
        throw "did not end, see $($started.Log)"
    }
    $started.Process.ExitCode
}

function Install([string] $setup, [string[]] $options = @()) {
    Wait-Quiet (Start-Quiet $setup $options)
}

function Uninstall {
    Wait-Quiet (Start-Quiet "$appFolder\unins000.exe" @())
}

function Get-InstalledProcess {
    Get-Process | Where-Object { $_.Path -eq $exe }
}

function Stop-Installed {
    foreach ($process in @(Get-InstalledProcess)) {
        $process.Kill()
        $process.WaitForExit()
    }
}

function Test-AppMutex {
    $mutex = $null
    $found = [Threading.Mutex]::TryOpenExisting($appMutex, [ref] $mutex)
    # An open handle would keep the mutex alive.
    if ($found) { $mutex.Dispose() }
    $found
}

function Start-Installed {
    $process = Start-Process $exe -PassThru
    Wait-Until 'the app holds its mutex' { Test-AppMutex }
    $process
}

# Starts an update while the app is open, and closes the app only when the
# installer is waiting for that.
function Install-WhileClosing([string] $setup) {
    $app = Start-Installed
    $started = Start-Quiet $setup @('/NOCANCEL', '/RELAUNCH=1')
    Wait-Until 'the installer waits for the app' {
        (Test-Path $started.Log) -and
        (Select-String -Path $started.Log -SimpleMatch 'Waiting for Alweice-ML to close.' -Quiet)
    }
    Assert (-not $started.Process.HasExited) 'the installer did not wait for the app'
    Assert (-not $app.HasExited) 'the installer closed the app'
    Stop-Installed
    Wait-Quiet $started
}

function Get-DisplayVersion {
    (Get-ItemProperty "HKCU:\$uninstallKey").DisplayVersion
}

# PowerShell does not wait for a program without a console, so `& $exe` would
# miss both its output and its exit code.
function Get-ProgramOutput {
    $info = [Diagnostics.ProcessStartInfo]::new($exe, '--version')
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $process = [Diagnostics.Process]::Start($info)
    $output = $process.StandardOutput.ReadToEnd()
    $process.WaitForExit()
    Assert-Equal $process.ExitCode 0 'exit code of --version'
    $output
}

function Assert-Installed([string] $version, [string] $hash) {
    Assert-Equal (Get-FileHash $exe).Hash $hash "hash of the program, which should be $version"
    Assert-Equal (Get-ProgramOutput) "alweice-ml $version`n" '--version'
    Assert-Equal (Get-DisplayVersion) $version 'DisplayVersion'
    Assert (-not (Test-Path $oldExe)) 'alweice-ml.exe.old is still there'
    foreach ($file in 'LICENSE.txt', 'THIRD-PARTY-LICENSES.txt', 'RUST-LICENSES.html') {
        Assert (Test-Path "$appFolder\$file") "$file is missing"
    }
    Assert-Shortcut
}

function Assert-Shortcut {
    Assert (Test-Path $shortcut) 'there is no shortcut'
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
    Assert-Equal $link.TargetPath $exe 'target of the shortcut'
}

function Assert-Failed([int] $code) {
    Assert ($code -ne 0) 'the exit code is 0'
}

function Assert-Reopened {
    Wait-Until 'the installed app is open' { Get-InstalledProcess }
    Stop-Installed
}

# The app starts this one, so the test does not have its process.
function Get-UpdateInstaller {
    Get-Process -Name 'alweice-ml-0.0.2-setup*'
}

function Assert-Removed {
    # The uninstaller returns before its copy in the temporary folder is done.
    foreach ($path in $exe, $appFolder, $shortcut, "$localData\update", "HKCU:\$uninstallKey") {
        Wait-Until "$path is gone" { -not (Test-Path -LiteralPath $path) }
    }
}

# --- Files that no installer may touch ---

$images = Join-Path $env:RUNNER_TEMP 'images'
$userFolders = "$env:APPDATA\Alweice-ML", $images

function Get-UserFiles {
    $files = Get-ChildItem $userFolders -Recurse -File -Force | Sort-Object FullName
    ($files | ForEach-Object { "$($_.FullName) $((Get-FileHash -LiteralPath $_.FullName).Hash)" }) -join "`n"
}

function Assert-UserFiles {
    Assert-Equal (Get-UserFiles) $userFiles 'files of the user'
}

# --- Running the tests ---

function Reset-Computer {
    Stop-Installed
    foreach ($path in $appFolder, $shortcut, $localData, "HKCU:\$uninstallKey") {
        if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Recurse -Force }
    }
}

$results = [Collections.Generic.List[string]]::new()
$failures = 0
$logNumber = 0
$testName = ''

# Each test starts without the app, or with version 0.0.1.
function Test([string] $name, [scriptblock] $body, [switch] $Installed) {
    $script:testName = $name
    try {
        Reset-Computer
        if ($Installed) {
            Assert-Equal (Install $setup1) 0 'exit code of the first installation'
            Assert-Installed '0.0.1' $hash1
        }
        & $body
        $result = "PASS  $name"
    } catch {
        $script:failures++
        $result = "FAIL  $name`n      $_ (line $($_.InvocationInfo.ScriptLineNumber))"
    }
    Write-Host $result
    $results.Add($result)
}

New-Item -ItemType Directory -Force $logs, $userFolders[0], $images | Out-Null
Set-Content "$($userFolders[0])\settings.json" '{ "test": "settings" }'
Set-Content "$($userFolders[0])\state.json" '{ "test": "state" }'
[IO.File]::WriteAllBytes("$images\one.png", [byte[]] (1..200))
Set-Content "$images\one.txt" '0 0.5 0.5 0.1 0.1'
Set-Content "$images\.labeler.conf" 'test'
$userFiles = Get-UserFiles

Test 'V11 a new installation' {
    Assert-Equal (Install $setup1) 0 'exit code'
    Assert-Installed '0.0.1' $hash1
    foreach ($view in 'Registry64', 'Registry32') {
        $machine = [Microsoft.Win32.RegistryKey]::OpenBaseKey('LocalMachine', $view)
        $key = $machine.OpenSubKey($uninstallKey)
        $machine.Dispose()
        Assert ($null -eq $key) "the installer wrote to HKLM ($view)"
    }
}

Test -Installed 'V12 the same version again' {
    Assert-Equal (Install $setup1) 0 'exit code'
    Assert-Installed '0.0.1' $hash1
    Assert-UserFiles
}

Test -Installed 'V12 a newer version' {
    Assert-Equal (Install $setup2) 0 'exit code'
    Assert-Installed '0.0.2' $hash2
    Assert-UserFiles
}

Test 'V13 an older version' {
    Assert-Equal (Install $setup2) 0 'exit code of 0.0.2'
    Assert-Failed (Install $setup1)
    Assert-Installed '0.0.2' $hash2
    Assert (-not (Get-InstalledProcess)) 'the app was opened'
}

Test 'V13 an older version, as an update' {
    Assert-Equal (Install $setup2) 0 'exit code of 0.0.2'
    Assert-Failed (Install $setup1 '/RELAUNCH=1')
    Assert-Reopened
    Assert-Installed '0.0.2' $hash2
}

Test 'V13 an older version, as an update while the app closes' {
    Assert-Equal (Install $setup2) 0 'exit code of 0.0.2'
    Assert-Failed (Install-WhileClosing $setup1)
    Assert-Reopened
    Assert-Installed '0.0.2' $hash2
}

Test -Installed 'V14 installing while the app is open' {
    $app = Start-Installed
    $started = Start-Quiet $setup2 @()
    Assert-Failed (Wait-Quiet $started)
    # The locked program file would also stop it, but only after other files
    # were replaced.
    $begun = Select-String -Path $started.Log -SimpleMatch 'Starting the installation process.' -Quiet
    Assert (-not $begun) 'the installer did not check for the app first'
    Assert (-not $app.HasExited) 'the installer closed the app'
    Assert-Installed '0.0.1' $hash1
}

Test -Installed 'V15 uninstalling while the app is open' {
    $before = (Get-ChildItem $appFolder).Name -join ' '
    $app = Start-Installed
    Assert-Failed (Uninstall)
    # A removal that started anyway would go on in the background.
    Start-Sleep -Seconds 3
    Assert (-not $app.HasExited) 'the uninstaller closed the app'
    Assert-Equal ((Get-ChildItem $appFolder).Name -join ' ') $before 'installed files'
    Assert-Installed '0.0.1' $hash1
}

Test -Installed 'V16 an update while the app closes' {
    Assert-Equal (Install-WhileClosing $setup2) 0 'exit code'
    Assert-Reopened
    Assert-Installed '0.0.2' $hash2
}

Test -Installed 'S5-V17 the app updates itself' {
    $urlFile = Join-Path $target 'update-server.txt'
    if (Test-Path $urlFile) { Remove-Item $urlFile }
    $server = Start-Process $updateServer -ArgumentList '0.0.2', "`"$setup2`"", "`"$urlFile`"" -PassThru
    try {
        Wait-Until 'the update server is ready' { Test-Path $urlFile }
        $env:ALWEICE_ML_UPDATE_URL = Get-Content $urlFile -Raw
        $app = Start-Process $exe -ArgumentList '--update' -PassThru
        # Without reading the handle now, ExitCode can be empty later.
        $null = $app.Handle
        # The app goes on for a moment after it started the installer. An installer that
        # does not wait would find it open and fail.
        Wait-Until 'the app has ended' { $app.HasExited }
        Assert-Equal $app.ExitCode 0 'exit code of the app'
        Wait-Until 'the program is replaced' {
            # The file can be missing or in use for a moment.
            try { (Get-FileHash $exe).Hash -eq $hash2 } catch { $false }
        }
        Assert-Reopened
        Wait-Until 'the installer has ended' { -not (Get-UpdateInstaller) }
        Assert-Installed '0.0.2' $hash2
        Assert-UserFiles
    } finally {
        $server.Kill()
        $env:ALWEICE_ML_UPDATE_URL = $null
        # It is not a silent one, so it can still show an error and wait.
        foreach ($process in @(Get-UpdateInstaller)) { $process.Kill() }
    }
}

Test -Installed 'V17 an update while the program file is locked' {
    $file = [IO.File]::Open($exe, 'Open', 'Read', 'Read')
    try {
        Assert-Failed (Install $setup2 '/RELAUNCH=1')
        Assert-Reopened
    } finally {
        $file.Dispose()
    }
    Assert-Installed '0.0.1' $hash1
}

Test -Installed 'V18 the installed program is not the right one' {
    Assert-Failed (Install $setupFailHash '/RELAUNCH=1')
    Assert-Reopened
    Assert-Installed '0.0.1' $hash1
}

Test -Installed 'V18b a failure after the shortcut was made' {
    Assert-Failed (Install $setupFailLate)
    Assert-Installed '0.0.1' $hash1
}

Test -Installed 'V18c only the old program is left' {
    Move-Item $exe $oldExe
    Assert-Equal (Install $setup1) 0 'exit code'
    Assert-Installed '0.0.1' $hash1
}

Test -Installed 'V18c only the old program is left, and the installer fails' {
    Move-Item $exe $oldExe
    Assert-Failed (Install $setupFailHash)
    Assert-Installed '0.0.1' $hash1
}

Test -Installed 'V18d another installer is running' {
    $mutex = [Threading.Mutex]::new($false, $setupMutex)
    try {
        Assert-Failed (Install $setup2)
    } finally {
        $mutex.Dispose()
    }
    Assert-Installed '0.0.1' $hash1
}

foreach ($language in 'en', 'zh') {
    Test "V19 language $language" {
        Assert-Equal (Install $setup1 "/LANG=$language") 0 'exit code'
        Assert-Installed '0.0.1' $hash1
    }
}

Test -Installed 'V20, V21 uninstalling, then installing again' {
    New-Item -ItemType Directory -Force "$localData\update" | Out-Null
    Set-Content "$localData\update\download.exe" 'test'
    Assert-Equal (Uninstall) 0 'exit code of the uninstaller'
    Assert-Removed
    Assert-UserFiles

    Assert-Equal (Install $setup1) 0 'exit code of the installer'
    Assert-Installed '0.0.1' $hash1
    Assert-UserFiles
}

Test 'V5, V22 the real app' {
    Assert-Equal (Install $setupApp) 0 'exit code'
    Assert-Equal (Get-ProgramOutput) "alweice-ml $AppVersion`n" '--version'

    $info = (Get-Item $exe).VersionInfo
    Assert-Equal $info.ProductName 'Alweice-ML' 'ProductName'
    $fileVersion = $info.FileMajorPart, $info.FileMinorPart, $info.FileBuildPart -join '.'
    Assert-Equal $fileVersion $AppVersion 'file version'

    Add-Type -Namespace Native -Name Resources -MemberDefinition @'
[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern IntPtr LoadLibraryExW(string file, IntPtr reserved, uint flags);
[DllImport("kernel32.dll")]
public static extern IntPtr FindResourceW(IntPtr module, IntPtr name, IntPtr type);
[DllImport("kernel32.dll")]
public static extern bool FreeLibrary(IntPtr module);
'@
    $asData = 2
    $iconGroup = 14
    $module = [Native.Resources]::LoadLibraryExW($exe, [IntPtr]::Zero, $asData)
    Assert ($module -ne [IntPtr]::Zero) 'the program cannot be read'
    $icon = [Native.Resources]::FindResourceW($module, [IntPtr] 1, [IntPtr] $iconGroup)
    $null = [Native.Resources]::FreeLibrary($module)
    Assert ($icon -ne [IntPtr]::Zero) 'the program has no icon with the number 1'

    Assert-Equal (Uninstall) 0 'exit code of the uninstaller'
    Assert-Removed
}

Reset-Computer
Write-Host "`nResults:"
$results | ForEach-Object { Write-Host $_ }
if ($failures -gt 0) { throw "$failures tests failed" }
