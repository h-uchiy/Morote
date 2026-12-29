<#
  インストーラ（MSI）の結合テスト（specs/005-installer/research.md R-10、tasks.md T017）。
  使い捨ての GitHub Actions の Windows のランナー（管理者）で動かす。レジストリとタスク スケジューラを書き換えるので、ふだんの PC では動かさない。

  1. 画面なしで導入 → 3010、ファイル・レジストリ・タスク
  2. 同じ MSI をもう一度 → 0（何も変えない）
  3. 画面なしで削除 → 3010、レジストリが導入前と同じ、タスクとフォルダがない
  4. 導入の最後で失敗させる（MOROTE_TEST_FAIL=1）→ 1603、導入前と同じ（SC-005）
  5. AUTOSTART=0 で導入 → タスクがない → 削除
  6. 画面あり（/qr）で導入・削除 → 0（再起動を求めない）
#>
param(
    [Parameter(Mandatory)] [string] $Msi,
    [string] $LogDir = "msi-logs"
)
$ErrorActionPreference = 'Stop'
$Msi = (Resolve-Path $Msi).Path
New-Item -ItemType Directory -Force $LogDir | Out-Null

$layoutKey = 'HKLM:\SYSTEM\CurrentControlSet\Services\i8042prt\Parameters'
$saveKey = 'HKLM:\SOFTWARE\Morote'
$folder = Join-Path $env:ProgramFiles 'Morote'
$sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$task = "\Morote\Morote-$sid"
$failures = 0

function Invoke-Msi([string] $name, [string[]] $arguments) {
    $log = Join-Path $LogDir "$name.log"
    $p = Start-Process msiexec.exe -ArgumentList ($arguments + @('/qn', '/norestart', '/l*v', "`"$log`"")) -Wait -PassThru
    Write-Host "$name の終了コード: $($p.ExitCode)"
    return $p.ExitCode
}

function Check([string] $what, [bool] $ok) {
    if ($ok) {
        Write-Host "OK: $what"
    } else {
        Write-Host "::error::失敗: $what"
        $script:failures++
    }
}

# レイアウトの値と、保存した元の値（導入前と比べる）
function Get-LayoutState {
    $names = 'LayerDriver JPN', 'OverrideKeyboardIdentifier', 'OverrideKeyboardType', 'OverrideKeyboardSubtype'
    $props = Get-ItemProperty $layoutKey -ErrorAction SilentlyContinue
    $values = foreach ($n in $names) { "$n=$($props.$n)" }
    $saved = Get-ItemProperty $saveKey -ErrorAction SilentlyContinue
    $savedNames = if ($saved) { $saved.PSObject.Properties.Name | Where-Object { $_ -notlike 'PS*' } } else { @() }
    ($values + ($savedNames | ForEach-Object { "saved:$_" })) -join '; '
}

function Test-Task { schtasks.exe /Query /TN $task *> $null; return $LASTEXITCODE -eq 0 }

$before = Get-LayoutState
Write-Host "導入前: $before"

# 1. 導入
$code = Invoke-Msi 'install' @('/i', "`"$Msi`"")
Check '導入の終了コードが 3010（サインアウトが要る）' ($code -eq 3010)
foreach ($f in 'morotew.exe', 'kbdmorote.dll', 'README.md', 'LICENSE', 'THIRD-PARTY-NOTICES.md', '導入手順.md') {
    Check "$f がある" (Test-Path (Join-Path $folder $f))
}
Check 'コンソール版（morote.exe）は入らない' (-not (Test-Path (Join-Path $folder 'morote.exe')))
Check 'System32 にレイアウト DLL がある' (Test-Path (Join-Path $env:SystemRoot 'System32\kbdmorote.dll'))
Check 'LayerDriver JPN が kbdmorote.dll' ((Get-ItemProperty $layoutKey).'LayerDriver JPN' -eq 'kbdmorote.dll')
Check "自動起動のタスク $task がある" (Test-Task)
Check 'スタートメニューの項目がある' (Test-Path (Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs\Morote.lnk'))

# 2. 同じ MSI をもう一度
$code = Invoke-Msi 'install-again' @('/i', "`"$Msi`"")
Check '2 回目の導入の終了コードが 0（何も変えない）' ($code -eq 0)

# 3. 削除
$code = Invoke-Msi 'uninstall' @('/x', "`"$Msi`"")
Check '削除の終了コードが 3010' ($code -eq 3010)
$after = Get-LayoutState
Write-Host "削除後: $after"
Check 'レイアウトのレジストリが導入前と同じ' ($after -eq $before)
Check 'タスクがない' (-not (Test-Task))
Check '導入先のフォルダがない' (-not (Test-Path $folder))

# 4. 失敗させた導入は巻き戻る
$code = Invoke-Msi 'install-fail' @('/i', "`"$Msi`"", 'MOROTE_TEST_FAIL=1')
Check '失敗させた導入の終了コードが 1603' ($code -eq 1603)
Check '巻き戻しの後、レイアウトのレジストリが導入前と同じ' ((Get-LayoutState) -eq $before)
Check '巻き戻しの後、タスクがない' (-not (Test-Task))
Check '巻き戻しの後、導入先のフォルダがない' (-not (Test-Path $folder))

# 5. 自動起動なし
$code = Invoke-Msi 'install-noautostart' @('/i', "`"$Msi`"", 'AUTOSTART=0')
Check 'AUTOSTART=0 の導入の終了コードが 3010' ($code -eq 3010)
Check 'AUTOSTART=0 ではタスクがない' (-not (Test-Task))
$code = Invoke-Msi 'uninstall-noautostart' @('/x', "`"$Msi`"")
Check 'AUTOSTART=0 の削除の終了コードが 3010' ($code -eq 3010)
Check '最後に、レイアウトのレジストリが導入前と同じ' ((Get-LayoutState) -eq $before)

# 6. 画面あり（/qr: 縮小の画面。UILevel 4）では、サインアウトを画面で案内し、再起動は求めない（終了コード 0。research.md R-07）
function Invoke-MsiUi([string] $name, [string[]] $arguments) {
    $log = Join-Path $LogDir "$name.log"
    $p = Start-Process msiexec.exe -ArgumentList ($arguments + @('/qr', '/norestart', '/l*v', "`"$log`"")) -Wait -PassThru
    Write-Host "$name の終了コード: $($p.ExitCode)"
    return $p.ExitCode
}
$code = Invoke-MsiUi 'install-ui' @('/i', "`"$Msi`"")
Check '画面ありの導入の終了コードが 0（再起動を求めない）' ($code -eq 0)
$code = Invoke-MsiUi 'uninstall-ui' @('/x', "`"$Msi`"")
Check '画面ありの削除の終了コードが 0（再起動を求めない）' ($code -eq 0)
Check '画面ありの削除の後、レイアウトのレジストリが導入前と同じ' ((Get-LayoutState) -eq $before)
foreach ($name in 'install-ui', 'uninstall-ui') {
    # 再起動を求めた理由（ログの「reboot」「PendingFileRenameOperations」「ReplacedInUseFiles」）
    Select-String -Path (Join-Path $LogDir "$name.log") -Pattern 'reboot|PendingFileRename|ReplacedInUseFiles|再起動' -Encoding Unicode |
        Select-Object -First 15 | ForEach-Object { Write-Host "  ${name}: $($_.Line.Trim())" }
}

if ($failures -gt 0) {
    throw "MSI の結合テストで $failures 件失敗しました（ログは $LogDir）"
}
Write-Host 'MSI の結合テストはすべて通りました'
# 最後に動かした schtasks の終了コード（タスクがない = 1）を、ワークフローの結果にしない
exit 0
