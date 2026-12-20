/*
 * 実機検証（spike）: 検証用キーボードレイアウト DLL（kbdkspk.dll）。製品のコードには流用しない。
 *
 * データ表は gen_tables.py が kbd106.dll の表の書き出しから生成する（kbdkspk_tables.h）。
 * 構造は Windows SDK の kbd.h に従う。親指の友 Mk-2 のソースは使っていない。
 */
#define KBD_TYPE 7
#include <windows.h>
#include <kbd.h>

#pragma data_seg(".data")
#define ALLOC_SECTION_LDATA

#include "kbdkspk_tables.h"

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
    0,                    /* fLocaleFlags（kbd106.dll と同じ） */
    0, 0, NULL,           /* リガチャなし */
    7,                    /* 日本語キーボード */
    2                     /* 106/109 キーボード */
};

static ALLOC_SECTION_LDATA KBDNLSTABLES KbdNlsTables = {
    0,                    /* OEMIdentifier: Microsoft */
    0,                    /* LayoutInformation */
    NUM_VK_TO_F,
    aVkToF,
    0,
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
