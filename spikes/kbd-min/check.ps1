# 実機検証（spike）S1・S9: 検証用レイアウトが有効かを確かめ、SendInput で面の文字を試す。管理者権限は要らない。
#
# 1. 今のレジストリの値と、実際に読み込まれているレイアウトが検証用のものか（スキャンコード 0x6C が VK 0xC1 になるか）を表示する。
# 2. -Send を付けると、5 秒後に、前面のウィンドウへ「仮想修飾キー押下 → A の位置のキー押下 → 仮想修飾キー解放 → A の解放」を
#    N・L・R の面の順に SendInput（スキャンコード指定）で送る。
#    かな入力なら「ちをん」（N = JIS かなの「ち」、L = 「を」、R = 「ん」）、英数入力なら「aaa」になれば合格。
param([switch]$Send)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class KasaneSpike {
    [StructLayout(LayoutKind.Sequential)] public struct KEYBDINPUT { public ushort wVk; public ushort wScan; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Explicit, Size = 40)] public struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KEYBDINPUT ki; }
    [DllImport("user32.dll", SetLastError = true)] public static extern uint SendInput(uint n, INPUT[] inputs, int size);
    [DllImport("user32.dll")] public static extern uint MapVirtualKeyExW(uint code, uint mapType, IntPtr hkl);
    [DllImport("user32.dll")] public static extern IntPtr GetKeyboardLayout(uint thread);
    public static INPUT Key(ushort scan, bool up) {
        var i = new INPUT(); i.type = 1; i.ki.wScan = scan; i.ki.dwFlags = 0x0008u | (up ? 0x0002u : 0u); return i;
    }
    public static uint Send(ushort[] scans, bool[] ups) {
        var inputs = new INPUT[scans.Length];
        for (int k = 0; k < scans.Length; k++) inputs[k] = Key(scans[k], ups[k]);
        return SendInput((uint)inputs.Length, inputs, Marshal.SizeOf(typeof(INPUT)));
    }
}
"@

$key = 'HKLM:\SYSTEM\CurrentControlSet\Services\i8042prt\Parameters'
$p = Get-ItemProperty -Path $key
Write-Host ("LayerDriver JPN = {0}, OverrideKeyboardIdentifier = {1}, Type = {2}, Subtype = {3:x}" -f $p.'LayerDriver JPN', $p.OverrideKeyboardIdentifier, $p.OverrideKeyboardType, $p.OverrideKeyboardSubtype)
$hkl = [KasaneSpike]::GetKeyboardLayout(0)
$vk = [KasaneSpike]::MapVirtualKeyExW(0x6C, 1, $hkl)   # MAPVK_VSC_TO_VK
Write-Host ("HKL = 0x{0:x}, スキャンコード 0x6C → VK 0x{1:x}" -f $hkl.ToInt64(), $vk)
if ($vk -eq 0xC1) { Write-Host '検証用レイアウトが読み込まれています。' } else { Write-Host '検証用レイアウトは読み込まれていません（kbd106.dll なら VK 0x84 = F21。0x99 なら前の版の検証用レイアウト）。' }

if ($Send) {
    Write-Host '5 秒以内に、メモ帳などの入力欄を前面にしてください……'
    Start-Sleep -Seconds 5
    foreach ($face in 0x6A, 0x6B, 0x6C) {
        $n = [KasaneSpike]::Send([uint16[]]@($face, 0x1E, $face, 0x1E), [bool[]]@($false, $false, $true, $true))
        if ($n -ne 4) { Write-Host "SendInput が $n 件しか送れませんでした" }
        Start-Sleep -Milliseconds 100
    }
    Write-Host '送りました。かな入力なら「ちをん」、英数入力なら「aaa」になっていれば合格です。'
}
