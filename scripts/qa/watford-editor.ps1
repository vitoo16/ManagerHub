# Windows QA companion only. The ordinary installed Editor never uses this file.
[CmdletBinding()]
param([switch]$CheckOnly, [switch]$InspectPassing)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$caption = 'ManagerHub QA · FM2013'
$editor = Join-Path $PSScriptRoot 'managerhub-desktop-native.exe'
$reader = Join-Path $PSScriptRoot 'watford-check.exe'
$games = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Sports Interactive\Football Manager 2013\games'
$fixture = Join-Path $games 'MH195-QA-B.fm'
$enrollment = 'platform::watford_qa::watford_enroll'
$operation = if ($InspectPassing) { 'MH195-QA-B/66/14-inspect15-14' } else { 'MH195-QA-B/66/single-rating-restore' }
$mutex = [Threading.Mutex]::new($false, 'Local\ManagerHubWatfordEditor')
$owned = $false
if (-not $CheckOnly) { Add-Type -AssemblyName System.Windows.Forms }
try {
    try { $owned = $mutex.WaitOne(0) } catch [Threading.AbandonedMutexException] { $owned = $true }
    if (-not $owned) { throw 'ManagerHub QA đang mở. Hãy dùng cửa sổ hiện tại.' }
    $manifest = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'qa-files.json') -Raw | ConvertFrom-Json
    if ((Get-FileHash -LiteralPath $editor).Hash -ne $manifest.editor -or
        (Get-FileHash -LiteralPath $reader).Hash -ne $manifest.reader) {
        throw 'Tệp QA đã thay đổi. Không thể mở phiên.'
    }
    $list = & $reader --list --exact $enrollment
    if ($LASTEXITCODE -ne 0 -or $list -notcontains ("${enrollment}: test")) {
        throw 'Không tìm thấy thao tác kiểm tra Watford.'
    }
    $knownCopy = (Test-Path -LiteralPath $fixture -PathType Leaf) -and
        (Get-FileHash -LiteralPath $fixture).Hash -eq '679dcfbfd848ad65a7a29043dfb77adf3f2276b002aaef47e46585245bc3d5ab'
    if ($CheckOnly) {
        if (-not $knownCopy) { throw 'QA fixture mismatch.' }
        Write-Output 'Editor, QA reader, exact enrollment and Watford fixture verified. No game access.'
        return
    }

    # Do not inherit an earlier challenge or leave one in the user's profile.
    foreach ($key in 'EDITOR_SESSION','SESSION','LIFECYCLE','GAMES','OPERATION') {
        [Environment]::SetEnvironmentVariable("MANAGERHUB_QA_$key", $null, 'Process')
    }
    $scope = if ($InspectPassing) {
        'Chỉ thử Chuyền bóng 14 → 15 → 14 của UID 66. Sau khi xem hồ sơ, trở về trang chủ ngay.'
    } else {
        'Chỉ thử một chỉ số hoặc vị trí của UID 66. Xác nhận trong Editor, chuyển về trang chủ FM trong 12 giây và giữ yên để tự hoàn tác. Không ghi CA/PA.'
    }
    $choice = [Windows.Forms.MessageBox]::Show(@"
Chọn Yes nếu bạn đã nạp đúng MH195-QA-B và đang ở trang chủ Watford, 17/07/2012. Chuyển về FM, bấm vào vùng trống của trang chủ trong 8 giây rồi giữ yên tới khi Editor mở.

$scope Không lưu hoặc bấm Continue.

Chọn No để dùng Auto Match CA ước tính trong bản nháp mà không mở quyền ghi. Cancel để thoát.
"@, $caption, 'YesNoCancel', 'Information', 'Button2')
    if ($choice -eq 'Cancel') { return }
    if ($choice -eq 'Yes') {
        if (-not $knownCopy) { throw 'Không xác minh được bản sao MH195-QA-B.fm.' }
        if (@(Get-Process -Name fm -ErrorAction SilentlyContinue).Count -ne 1) {
            throw 'Cần mở đúng một FM2013 và nạp MH195-QA-B trước.'
        }
        $env:MANAGERHUB_QA_LIFECYCLE = '1'
        $env:MANAGERHUB_QA_OPERATION = $operation
        Start-Sleep -Seconds 8
        $result = & $reader --ignored --exact $enrollment --nocapture 2>&1
        $exitCode = $LASTEXITCODE
        $keys = @($result | Where-Object { $_ -cmatch '^watford-editor-session=[a-f0-9]{64}$' })
        if ($exitCode -ne 0 -or $keys.Count -ne 1) {
            throw 'Không nhận diện được phiên Watford. Kiểm tra màn hình chính 1920 × 1009, đóng hộp thoại và giữ FM ở phía trước. Chưa ghi gì.'
        }
        $env:MANAGERHUB_QA_GAMES = $games
        $env:MANAGERHUB_QA_EDITOR_SESSION = $keys[0].Split('=')[1]
        $env:MANAGERHUB_QA_LIFECYCLE = $null
    }
    $app = Start-Process -FilePath $editor -WorkingDirectory $PSScriptRoot -PassThru
    $env:MANAGERHUB_QA_EDITOR_SESSION = $null
    $app.WaitForExit()
} catch {
    if ($CheckOnly) { throw }
    [void][Windows.Forms.MessageBox]::Show($_.Exception.Message, $caption, 'OK', 'Warning')
    exit 1
} finally {
    if ($owned) { $mutex.ReleaseMutex() }
    $mutex.Dispose()
}
