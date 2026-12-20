"""実機検証（spike）: kbd106.dll の表の書き出し（../results/kbd106.txt）から、検証用レイアウト DLL のデータ表を生成する。

製品のコードには流用しない（製品では cargo xtask gen-kbd が配列表から生成する）。

検証用の配列:
- 本ソフトの仮想修飾キー（スキャンコード 0x6A / 0x6B / 0x6C → VK 0x98 / 0x83 / 0xC1）を修飾ビット 0x10 / 0x20 / 0x40 に割り当てる。
  VK は、PowerShell（PSReadLine）が仮想修飾キーの押下を「@」として入力するかを比べるため、面ごとに違う種類にしている（T010）:
  0x98 = 未割り当て（「@」が出る対照）、0x83 = F20（PSReadLine が名前で知っているキー）、0xC1 = OEM の範囲の未使用の VK。
- かなロック + N の面: JIS かな（修飾なしと同じ）。かなロック + L の面: すべての文字キーで「ｦ」。かなロック + R の面: すべての文字キーで「ﾝ」。
- 英数（かなロックなし）では、N / L / R の有無によらず JIS の英字（修飾なしと同じ）。
- それ以外の表（スキャンコード → VK、NLS など）は kbd106.dll と同じ。

使い方: python gen_tables.py ../results/kbd106.txt > kbdkspk_tables.h
"""
import re
import sys

FACE_SCANCODES = {0x6A: 0x98, 0x6B: 0x83, 0x6C: 0xC1}   # 仮想修飾キー: スキャンコード → VK
FACE_BITS = {0x98: 0x10, 0x83: 0x20, 0xC1: 0x40}         # VK → 修飾ビット
L_CHAR, R_CHAR = 0xFF66, 0xFF9D                           # ｦ, ﾝ
# kbd106 の列番号 → 新しい列番号（新しい列 4/5/6 = かな + N/L/R）
COL_MAP = {0: 0, 1: 1, 2: 2, 3: 3, 4: 7, 5: 8, 6: 9, 7: 10}
CHAR_SCANCODES = [0x02,0x03,0x04,0x05,0x06,0x07,0x08,0x09,0x0A,0x0B,0x0C,0x0D,0x7D,
                  0x10,0x11,0x12,0x13,0x14,0x15,0x16,0x17,0x18,0x19,0x1A,0x1B,
                  0x1E,0x1F,0x20,0x21,0x22,0x23,0x24,0x25,0x26,0x27,0x28,0x2B,
                  0x2C,0x2D,0x2E,0x2F,0x30,0x31,0x32,0x33,0x34,0x35,0x73]
NONE = 0xF000

text = open(sys.argv[1], encoding="utf-8").read()
section = lambda title: text.split("## " + title, 1)[1].split("\n## ", 1)[0]

ausvk = {}
for m in re.finditer(r"^0x([0-9a-f]+) -> 0x([0-9a-f]+)$", section("スキャンコード → VK"), re.M):
    ausvk[int(m[1], 16)] = int(m[2], 16)
e0 = [(int(a, 16), int(b, 16)) for a, b in re.findall(r"^E0 0x([0-9a-f]+) -> 0x([0-9a-f]+)$", text, re.M)]
e1 = [(int(a, 16), int(b, 16)) for a, b in re.findall(r"^E1 0x([0-9a-f]+) -> 0x([0-9a-f]+)$", text, re.M)]
vktobits = [(int(a, 16), int(b, 16)) for a, b in re.findall(r"^vk 0x([0-9a-f]+) -> bits 0x([0-9a-f]+)$", text, re.M)]

# VK → 文字の表（kbd106 の表の順を保つ）
tables = []
for block in section("VK → 文字").split("### ")[1:]:
    rows = []
    for m in re.finditer(r"^vk 0x([0-9a-f]+) attr 0x([0-9a-f]+): (.*)$", block, re.M):
        cells = []
        for c in m[3].split(" | "):
            c = c.strip()
            cells.append(NONE if c == "NONE" else 0xF001 if c == "DEAD" else 0xF002 if c == "LGTR" else int(c[:6], 16))
        rows.append((int(m[1], 16), int(m[2], 16), cells))
    tables.append(rows)

names = [(int(a, 16), b) for a, b in re.findall(r"^0x([0-9a-f]+) (.+)$", section("キー名"), re.M)]
names_ext = [(int(a, 16), b) for a, b in re.findall(r"^0x([0-9a-f]+) (.+)$", section("キー名（E0）"), re.M)]
nls = re.findall(r"^vk 0x([0-9a-f]+) type (\d+) current (\d+) switch 0x([0-9a-f]+)\n  normal \[(.*)\]\n  alt    \[(.*)\]", text, re.M)

char_vks = {ausvk[sc] & 0xFF for sc in CHAR_SCANCODES}

# 新しい行を作る
def remap(vk, attr, cells):
    width = 11 if len(cells) > 4 else (7 if vk in char_vks else len(cells))
    out = [NONE] * width
    for i, w in enumerate(cells):
        out[COL_MAP[i]] = w
    if vk in char_vks:
        out[4] = cells[2]   # かな + N = JIS かな
        out[5] = L_CHAR     # かな + L
        out[6] = R_CHAR     # かな + R
    return width, (vk, attr, out)

groups = {}   # 幅 → 行（kbd106 の順）。テンキーの数字の表は最後に置く
numpad = []
for ti, rows in enumerate(tables):
    for vk, attr, cells in rows:
        width, row = remap(vk, attr, cells)
        if 0x60 <= vk <= 0x69:
            numpad.append(row)
        else:
            groups.setdefault(width, []).append(row)

missing = char_vks - {r[0] for g in groups.values() for r in g}
assert not missing, f"文字キーの行がない: {missing}"

# 修飾ビット → 列番号
def mod_number(m):
    shift, ctrl, alt, kana = m & 1, m & 2, m & 4, m & 8
    faces = [b for b in (0x10, 0x20, 0x40) if m & b]
    if alt or len(faces) > 1:
        return 0x0F
    if faces:
        if shift or ctrl:
            return 0x0F
        if not kana:
            return 0                       # 英数では面によらず修飾なしの英字
        return {0x10: 4, 0x20: 5, 0x40: 6}[faces[0]]
    return {(0, 0, 0): 0, (1, 0, 0): 1, (0, 0, 1): 2, (1, 0, 1): 3,
            (0, 1, 0): 7, (0, 1, 1): 8, (1, 1, 0): 9, (1, 1, 1): 10}[(bool(shift), bool(ctrl), bool(kana))]

out = []
w = out.append
w("/* 生成物（spikes/kbd-min/gen_tables.py）。手で編集しない。 */")
w("/* kbd106.dll の表を元に、検証用の仮想修飾キーと面の列を足したもの。 */\n")
w("TYPEDEF_VK_TO_WCHARS(11)\n")
vsc = []
for i in range(0x80):
    v = FACE_SCANCODES.get(i, ausvk.get(i, 0xFF))
    vsc.append(f"0x{v:04x}")
w("static ALLOC_SECTION_LDATA USHORT ausVK[] = {")
for i in range(0, 0x80, 8):
    w("    " + ", ".join(vsc[i:i+8]) + ",")
w("};\n")
for name, items in (("aE0VscToVk", e0), ("aE1VscToVk", e1)):
    w(f"static ALLOC_SECTION_LDATA VSC_VK {name}[] = {{")
    for a, b in items:
        w(f"    {{ 0x{a:02x}, 0x{b:04x} }},")
    w("    { 0, 0 }\n};\n")
w("static ALLOC_SECTION_LDATA VK_TO_BIT aVkToBits[] = {")
for vk, bits in vktobits + sorted(FACE_BITS.items()):
    w(f"    {{ 0x{vk:02x}, 0x{bits:02x} }},")
w("    { 0, 0 }\n};\n")
w("static ALLOC_SECTION_LDATA MODIFIERS CharModifiers = {")
w("    &aVkToBits[0],")
w("    0x7F,")
mods = [f"0x{mod_number(m):02x}" for m in range(0x80)]
w("    {")
for i in range(0, 0x80, 16):
    w("        " + ", ".join(mods[i:i+16]) + ",")
w("    }\n};\n")
def wch(v):
    return "WCH_NONE" if v == NONE else f"0x{v:04x}"
order = sorted(groups)  # 4, 7, 11 …
for width in order:
    w(f"static ALLOC_SECTION_LDATA VK_TO_WCHARS{width} aVkToWch{width}[] = {{")
    for vk, attr, cells in groups[width]:
        w(f"    {{ 0x{vk:02x}, 0x{attr:02x}, {{ " + ", ".join(wch(c) for c in cells) + " } },")
    w("    { 0, 0, { " + ", ".join(["0"] * width) + " } }\n};\n")
w("static ALLOC_SECTION_LDATA VK_TO_WCHARS4 aVkToWchNumpad[] = {")
for vk, attr, cells in numpad:
    w(f"    {{ 0x{vk:02x}, 0x{attr:02x}, {{ " + ", ".join(wch(c) for c in cells) + " } },")
w("    { 0, 0, { 0, 0, 0, 0 } }\n};\n")
w("static ALLOC_SECTION_LDATA VK_TO_WCHAR_TABLE aVkToWcharTable[] = {")
for width in sorted(order, reverse=True):
    w(f"    {{ (PVK_TO_WCHARS1)aVkToWch{width}, {width}, sizeof(aVkToWch{width}[0]) }},")
w("    { (PVK_TO_WCHARS1)aVkToWchNumpad, 4, sizeof(aVkToWchNumpad[0]) },")
w("    { NULL, 0, 0 }\n};\n")
def wstr(s):
    return 'L"' + "".join(c if ord(c) < 0x80 else f"\\x{ord(c):04x}" for c in s) + '"'
for name, items in (("aKeyNames", names), ("aKeyNamesExt", names_ext)):
    w(f"static ALLOC_SECTION_LDATA VSC_LPWSTR {name}[] = {{")
    for a, b in items:
        w(f"    {{ 0x{a:02x}, {wstr(b)} }},")
    w("    { 0, NULL }\n};\n")
w("static ALLOC_SECTION_LDATA VK_F aVkToF[] = {")
for vk, typ, cur, sw, normal, alt in nls:
    def params(s):
        return ", ".join("{ %s, 0x%s }" % tuple(p.split(":0x")) for p in s.split())
    w(f"    {{ 0x{vk}, {typ}, {cur}, 0x{sw},")
    w(f"      {{ {params(normal)} }},")
    w(f"      {{ {params(alt)} }} }},")
w("};\n")
w(f"#define NUM_VK_TO_F {len(nls)}")
# Windows でも UTF-8・LF で書く（cl は /utf-8 で読む。改行は .gitattributes で LF に決めている）
sys.stdout.reconfigure(encoding="utf-8", newline="\n")
print("\n".join(out))
