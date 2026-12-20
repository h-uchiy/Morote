# 実機検証（spike）: PowerShell の英数入力で「@」が入る原因を調べる（research.md の S2・S4 の結果、T010）。
#
# コンソールから届くキーイベントを 2 通りの方法で表示する。表示するのは、この検証で打つキー（A）と仮想修飾キーのイベントだけ。
#   1. ReadConsoleInput: コンソールが渡す生のキーイベント（VK、スキャンコード、文字、修飾キーの状態）
#   2. [Console]::ReadKey: .NET が返すもの（PSReadLine はこれでキーを読む）
# 使い方: 別のウィンドウで `inject filter` を動かしておき、このスクリプトを実行して、指示どおりに A を打つ。
param([int]$Count = 3)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class KasaneConsole {
    [StructLayout(LayoutKind.Explicit, CharSet = CharSet.Unicode)]
    public struct INPUT_RECORD {
        [FieldOffset(0)] public ushort EventType;
        [FieldOffset(4)] public int bKeyDown;
        [FieldOffset(8)] public ushort wRepeatCount;
        [FieldOffset(10)] public ushort wVirtualKeyCode;
        [FieldOffset(12)] public ushort wVirtualScanCode;
        [FieldOffset(14)] public char UnicodeChar;
        [FieldOffset(16)] public uint dwControlKeyState;
    }
    [DllImport("kernel32.dll", SetLastError = true)] public static extern IntPtr GetStdHandle(int n);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool ReadConsoleInputW(IntPtr h, [Out] INPUT_RECORD[] buffer, uint length, out uint read);
    [DllImport("kernel32.dll", SetLastError = true)] public static extern bool FlushConsoleInputBuffer(IntPtr h);
}
"@

# 表示するのは A（VK 0x41、スキャンコード 0x1E）と、仮想修飾キー（VK 0x98・0x83・0xC1、スキャンコード 0x6A〜0x6C。前の版の 0x99・0x9B も）だけ
function Test-Target([int]$vk, [int]$scan) {
    return ($vk -eq 0x41) -or ($vk -in 0x98, 0x83, 0xC1, 0x99, 0x9B) -or ($scan -in 0x1E, 0x6A, 0x6B, 0x6C)
}
function Format-Char([int]$code) {
    if ($code -eq 0) { return 'なし(0)' }
    if ($code -lt 0x20) { return ('制御文字(0x{0:x2})' -f $code) }
    return ("'{0}'(0x{1:x4})" -f [char]$code, $code)
}

$h = [KasaneConsole]::GetStdHandle(-10)   # STD_INPUT_HANDLE
Write-Host "1. ReadConsoleInput: 英数入力で A を $Count 回打ってください（Enter は不要）。"
[void][KasaneConsole]::FlushConsoleInputBuffer($h)
$buffer = New-Object KasaneConsole+INPUT_RECORD[] 1
$aDowns = 0
while ($aDowns -lt $Count) {
    $read = 0
    [void][KasaneConsole]::ReadConsoleInputW($h, $buffer, 1, [ref]$read)
    $r = $buffer[0]
    if ($r.EventType -ne 1) { continue }   # KEY_EVENT 以外は見ない
    if (-not (Test-Target $r.wVirtualKeyCode $r.wVirtualScanCode)) { continue }
    $action = if ($r.bKeyDown -ne 0) { '押下' } else { '解放' }
    Write-Host ('   {0}  VK 0x{1:x2}  スキャンコード 0x{2:x2}  文字 {3}  修飾キーの状態 0x{4:x4}' -f `
        $action, $r.wVirtualKeyCode, $r.wVirtualScanCode, (Format-Char ([int]$r.UnicodeChar)), $r.dwControlKeyState)
    if ($r.bKeyDown -ne 0 -and $r.wVirtualKeyCode -eq 0x41) { $aDowns++ }
}
Start-Sleep -Milliseconds 300
[void][KasaneConsole]::FlushConsoleInputBuffer($h)

Write-Host ""
Write-Host "2. [Console]::ReadKey: 英数入力で、もう一度 A を $Count 回打ってください。"
$aKeys = 0
while ($aKeys -lt $Count) {
    $k = [Console]::ReadKey($true)
    $vk = [int]$k.Key
    if (-not (Test-Target $vk 0)) { continue }
    Write-Host ('   Key {0} (0x{1:x2})  KeyChar {2}  Modifiers {3}' -f $k.Key, $vk, (Format-Char ([int]$k.KeyChar)), $k.Modifiers)
    if ($vk -eq 0x41) { $aKeys++ }
}
Write-Host ""
Write-Host "終わりました。表示を貼り付けてください。"
