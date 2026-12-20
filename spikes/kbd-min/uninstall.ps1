# 実機検証（spike）S1: install.ps1 の前の状態に戻す。管理者権限の PowerShell で実行する。
#
# out\registry-backup.json に保存した値（LayerDriver JPN と OverrideKeyboard*）を書き戻す。
# 保存値がない項目（もともとなかった値）は削除する。再起動すると元のレイアウトに戻る。
# System32\kbdkspk.dll は使用中で消せないことがあるので、再起動後に手で削除する。
$ErrorActionPreference = 'Stop'
$principal = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw '管理者権限の PowerShell で実行してください。'
}
$key = 'HKLM:\SYSTEM\CurrentControlSet\Services\i8042prt\Parameters'
$backup = Join-Path $PSScriptRoot 'out\registry-backup.json'
if (-not (Test-Path $backup)) { throw "保存値がありません: $backup" }
$saved = Get-Content -Raw -Encoding utf8 $backup | ConvertFrom-Json
foreach ($p in $saved.PSObject.Properties) {
    if ($null -eq $p.Value) {
        Remove-ItemProperty -Path $key -Name $p.Name -ErrorAction SilentlyContinue
        Write-Host ("  {0} を削除しました" -f $p.Name)
    } else {
        $type = if ($p.Value -is [string]) { 'String' } else { 'DWord' }
        Set-ItemProperty -Path $key -Name $p.Name -Value $p.Value -Type $type
        Write-Host ("  {0} = {1}" -f $p.Name, $p.Value)
    }
}
Write-Host '元の値に戻しました。Windows を再起動すると元のレイアウトに戻ります。'
Write-Host ('再起動後、不要なら {0} を削除してください。' -f (Join-Path $env:SystemRoot 'System32\kbdkspk.dll'))
