# 実機検証（spike）S1: 検証用レイアウト DLL を導入する。管理者権限の PowerShell で実行する。
#
# 1. 今のレジストリの値（LayerDriver JPN と OverrideKeyboard*）を out\registry-backup.json に保存する（すでにあれば上書きしない）。
# 2. out\kbdkspk.dll を %SystemRoot%\System32 にコピーする。
# 3. LayerDriver JPN = kbdkspk.dll、OverrideKeyboardIdentifier = PCAT_106KEY、Type = 7、Subtype = 2 にする。
# 再起動すると有効になる。元に戻すには uninstall.ps1 を実行して再起動する。
$ErrorActionPreference = 'Stop'
$principal = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw '管理者権限の PowerShell で実行してください。'
}
$key = 'HKLM:\SYSTEM\CurrentControlSet\Services\i8042prt\Parameters'
$names = 'LayerDriver JPN', 'OverrideKeyboardIdentifier', 'OverrideKeyboardType', 'OverrideKeyboardSubtype'
$backup = Join-Path $PSScriptRoot 'out\registry-backup.json'
$dll = Join-Path $PSScriptRoot 'out\kbdkspk.dll'
if (-not (Test-Path $dll)) { throw "先に build.cmd でビルドしてください: $dll" }

if (Test-Path $backup) {
    Write-Host "保存済みの値をそのまま使います（上書きしません）: $backup"
} else {
    $props = Get-ItemProperty -Path $key
    $saved = [ordered]@{}
    foreach ($n in $names) {
        $v = $props.$n
        $saved[$n] = if ($null -eq $v) { $null } else { $v }
    }
    $saved | ConvertTo-Json | Out-File -Encoding utf8 $backup
    Write-Host "今の値を保存しました: $backup"
    $saved.GetEnumerator() | ForEach-Object { Write-Host ("  {0} = {1}" -f $_.Key, $_.Value) }
}

$target = Join-Path $env:SystemRoot 'System32\kbdkspk.dll'
try {
    Copy-Item -Force $dll $target
} catch {
    # 読み込まれている DLL は上書きできないが、名前は変えられる。古いものは再起動の後に消してよい
    $old = "$target.old-$(Get-Date -Format yyyyMMddHHmmss)"
    Rename-Item -Path $target -NewName (Split-Path $old -Leaf)
    Write-Host "使用中の DLL の名前を変えました（再起動の後に消してかまいません）: $old"
    Copy-Item -Force $dll $target
}
Set-ItemProperty -Path $key -Name 'LayerDriver JPN' -Value 'kbdkspk.dll' -Type String
Set-ItemProperty -Path $key -Name 'OverrideKeyboardIdentifier' -Value 'PCAT_106KEY' -Type String
Set-ItemProperty -Path $key -Name 'OverrideKeyboardType' -Value 7 -Type DWord
Set-ItemProperty -Path $key -Name 'OverrideKeyboardSubtype' -Value 2 -Type DWord
Write-Host '導入しました。Windows を再起動すると有効になります。'
