/*
 * Morote のキーボードレイアウト DLL（kbdmorote.dll）。
 *
 * データ表（generated/kbd_tables.h）は cargo xtask gen-kbd が配列表から生成する。
 * このファイルは、表を OS に渡す骨格だけを持つ（research.md R-04、contracts/kbd-encoding.md）。
 * 構造は Windows SDK の kbd.h に従う。親指の友 Mk-2 のソースは使っていない。
 */
#define KBD_TYPE 7
#include <windows.h>
#include <kbd.h>

/* 表はすべて .data に置く（レイアウト DLL はデータだけの DLL として読み込まれる） */
#pragma data_seg(".data")
#define ALLOC_SECTION_LDATA

#include "generated/kbd_tables.h"

static ALLOC_SECTION_LDATA KBDTABLES KbdTables = {
    &CharModifiers,
    aVkToWcharTable,
    NULL,                 /* デッドキーなし */
    aKeyNames,
    aKeyNamesExt,
    NULL,                 /* デッドキーの名前なし */
    ausVK,
    sizeof(ausVK) / sizeof(ausVK[0]),
    aE0VscToVk,
    aE1VscToVk,
    0,                    /* fLocaleFlags（日本語 106/109 キーボードと同じ） */
    0, 0, NULL,           /* リガチャなし */
    7,                    /* キーボードの種類: 日本語 */
    2                     /* サブタイプ: 106/109 キーボード */
};

static ALLOC_SECTION_LDATA KBDNLSTABLES KbdNlsTables = {
    0,                    /* OEMIdentifier: Microsoft */
    0,                    /* LayoutInformation */
    NUM_VK_TO_F,
    aVkToF,
    0,                    /* マウスのキーなし */
    NULL
};

PKBDTABLES KbdLayerDescriptor(VOID)
{
    return &KbdTables;
}

PKBDNLSTABLES KbdNlsLayerDescriptor(VOID)
{
    return &KbdNlsTables;
}
