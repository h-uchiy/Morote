//! 実機検証（spike）S2・S4（tasks.md T008）: Interception で「仮想修飾キー押下 → 文字キー押下 → 仮想修飾キー解放」を送る。
//!
//! 製品のコードには流用しない。spikes/kbd-min/ の検証用レイアウト（kbdkspk.dll）を導入した状態で使う。
//! 検証用レイアウトでは、A の位置のキー（C01）が かな入力で N 面 =「ち」、L 面 =「ｦ」、R 面 =「ﾝ」になる。英数入力では面によらず「a」。
//!
//! 使い方:
//!   inject list                       キーボードの一覧（Interception のデバイス番号とハードウェア ID）
//!   inject send [--device N]          5 秒後に、N 番のキーボードから A の位置のキーを N・L・R の面で送る（既定: 最初のキーボード）
//!   inject filter [--to same|other] [--seconds S]
//!                                     S 秒の間（既定 60）、A の位置のキーの押下を N → L → R の順の面に変えて送る。
//!                                     --to other なら、押したキーボードとは別のキーボードから送る（S2 のキーボード 2 台の確認）。
//!                                     ほかのキーはそのまま通す。F12 で終わる（F12 は届けない）。
//!   inject probe [--device N]         5 秒後に、送り方を変えて（まとめて送る・1 つずつ送る・A の解放まで 4 つまとめる・仮想修飾キーだけ）
//!                                     N・L・R の面で送り、Windows が受け取った押下・解放（低レベルのキーボードフック）と、
//!                                     押されたまま残ったキーを表示する。記録するのは、送ったテスト用のキー（0x6A〜0x6C と A）だけ。
//!   filter の --to には、送り先のデバイス番号も書ける（例: --to 3）。
//!   filter に --release-own を付けると、押下とリピートは --to の送り先から、解放は実際に離したキーボードから送る
//!   （押下と解放を別々のデバイスから送っても、押されたまま残らないかを確かめる）。
//!   共通: --dll <path>                interception.dll の場所（既定: この exe と同じフォルダ、なければ Downloads\Interception\library\x64）
//!
//! 打鍵の内容は表示しない（FR-026 と同じ方針）。表示するのは件数と、終了時に押されたまま残ったキーがあるかだけである。

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, KBDLLHOOKSTRUCT, MSG, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WM_QUIT,
};

/// 検証用レイアウトの仮想修飾キー: (スキャンコード, VK)。VK は spikes/kbd-min/gen_tables.py と同じ値にする
/// （PowerShell の「@」を比べるため、面ごとに違う種類の VK にしている。T010）。
const FACES: [(u16, i32); 3] = [(0x6A, 0x98), (0x6B, 0x83), (0x6C, 0xC1)];
const FACE_NAMES: [&str; 3] = ["N", "L", "R"];
/// A の位置のキー（C01）
const KEY_A: u16 = 0x1E;
const VK_A: i32 = 0x41;
/// F12（filter の終了）
const KEY_F12: u16 = 0x58;

const KEY_DOWN: u16 = 0x00;
const KEY_UP: u16 = 0x01;
const FILTER_KEY_ALL: u16 = 0xFFFF;
const MAX_KEYBOARD: i32 = 10;

/// `InterceptionKeyStroke`
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct KeyStroke {
    code: u16,
    state: u16,
    information: u32,
}

/// `InterceptionStroke`（`InterceptionMouseStroke` と同じ 20 バイト）。キーボードでは先頭の `KeyStroke` だけを使う。
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Stroke {
    key: KeyStroke,
    _rest: [u32; 3],
}

type Context = *mut c_void;
type Predicate = unsafe extern "C" fn(i32) -> i32;

/// `interception.dll` の関数（必要なものだけ）。
struct Interception {
    create_context: unsafe extern "C" fn() -> Context,
    destroy_context: unsafe extern "C" fn(Context),
    set_filter: unsafe extern "C" fn(Context, Predicate, u16),
    wait_with_timeout: unsafe extern "C" fn(Context, u32) -> i32,
    send: unsafe extern "C" fn(Context, i32, *const Stroke, u32) -> i32,
    receive: unsafe extern "C" fn(Context, i32, *mut Stroke, u32) -> i32,
    get_hardware_id: unsafe extern "C" fn(Context, i32, *mut c_void, u32) -> u32,
    is_keyboard: Predicate,
}

impl Interception {
    fn load(path: &Path) -> Result<Self, String> {
        let wide: Vec<u16> = path.as_os_str().encode_wide_nul();
        // SAFETY: wide は NUL で終わる UTF-16 の文字列。
        let module = unsafe { LoadLibraryW(wide.as_ptr()) };
        if module.is_null() {
            return Err(format!("{} を読み込めません", path.display()));
        }
        // SAFETY: 各関数の型は interception.h の宣言に合わせている。
        unsafe {
            Ok(Self {
                create_context: std::mem::transmute(proc(module, c"interception_create_context")?),
                destroy_context: std::mem::transmute(proc(module, c"interception_destroy_context")?),
                set_filter: std::mem::transmute(proc(module, c"interception_set_filter")?),
                wait_with_timeout: std::mem::transmute(proc(module, c"interception_wait_with_timeout")?),
                send: std::mem::transmute(proc(module, c"interception_send")?),
                receive: std::mem::transmute(proc(module, c"interception_receive")?),
                get_hardware_id: std::mem::transmute(proc(module, c"interception_get_hardware_id")?),
                is_keyboard: std::mem::transmute(proc(module, c"interception_is_keyboard")?),
            })
        }
    }
}

fn proc(module: HMODULE, name: &std::ffi::CStr) -> Result<unsafe extern "system" fn() -> isize, String> {
    // SAFETY: module は LoadLibraryW が返した有効なハンドル、name は NUL で終わる。
    unsafe { GetProcAddress(module, name.as_ptr().cast()) }.ok_or_else(|| format!("{name:?} がありません"))
}

trait EncodeWideNul {
    fn encode_wide_nul(&self) -> Vec<u16>;
}

impl EncodeWideNul for std::ffi::OsStr {
    fn encode_wide_nul(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain(Some(0)).collect()
    }
}

/// コンテキスト。終了時に必ず破棄する（破棄するとフィルタが外れ、キー入力は通常どおり届く）。
struct Session<'a> {
    api: &'a Interception,
    context: Context,
}

impl<'a> Session<'a> {
    fn open(api: &'a Interception) -> Result<Self, String> {
        // SAFETY: 引数のない関数。
        let context = unsafe { (api.create_context)() };
        if context.is_null() {
            return Err("Interception のコンテキストを作れません（ドライバが導入されていない、または読み込まれていない）".into());
        }
        Ok(Self { api, context })
    }

    /// 存在するキーボードのデバイス番号と、ハードウェア ID。
    fn keyboards(&self) -> Vec<(i32, String)> {
        let mut list = Vec::new();
        for device in 1..=MAX_KEYBOARD {
            let mut buffer = [0u16; 512];
            // SAFETY: buffer は size バイトの書き込み可能な領域。
            let size = unsafe {
                (self.api.get_hardware_id)(self.context, device, buffer.as_mut_ptr().cast(), (buffer.len() * 2) as u32)
            };
            if size > 0 {
                let chars = (size as usize / 2).min(buffer.len());
                let ids: Vec<String> = String::from_utf16_lossy(&buffer[..chars])
                    .split('\0')
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                list.push((device, ids.join(" | ")));
            }
        }
        list
    }

    /// 1 ストロークずつ送る。複数のストロークを 1 回の interception_send で送ると、
    /// Windows に届くのは最初の 1 つだけだった（2026-12-20、probe で確認）。
    fn send(&self, device: i32, strokes: &[KeyStroke]) {
        for stroke in strokes {
            self.send_batch(device, std::slice::from_ref(stroke));
        }
    }

    /// 複数のストロークを 1 回の interception_send で送る（probe の比較用）。
    fn send_batch(&self, device: i32, strokes: &[KeyStroke]) {
        let strokes: Vec<Stroke> = strokes
            .iter()
            .map(|key| Stroke {
                key: *key,
                ..Stroke::default()
            })
            .collect();
        // SAFETY: strokes は strokes.len() 個の Stroke。
        let sent = unsafe { (self.api.send)(self.context, device, strokes.as_ptr(), strokes.len() as u32) };
        if sent as usize != strokes.len() {
            eprintln!("interception_send が {sent} 件しか送れませんでした（{} 件のうち）", strokes.len());
        }
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        // SAFETY: context は create_context が返したもので、ここで一度だけ破棄する。
        unsafe { (self.api.destroy_context)(self.context) };
    }
}

fn key(code: u16, state: u16) -> KeyStroke {
    KeyStroke {
        code,
        state,
        information: 0,
    }
}

/// 面 `face` で A の位置のキーを押す: 仮想修飾キー押下 → A 押下 → 仮想修飾キー解放（contracts/kbd-encoding.md）。
fn press_with_face(face: usize) -> [KeyStroke; 3] {
    let (scan, _) = FACES[face];
    [key(scan, KEY_DOWN), key(KEY_A, KEY_DOWN), key(scan, KEY_UP)]
}

/// A と仮想修飾キーのうち、押されている（と Windows が判断している）もの。
fn stuck_keys() -> Vec<&'static str> {
    let mut stuck = Vec::new();
    for (vk, name) in [(VK_A, "A"), (FACES[0].1, "N"), (FACES[1].1, "L"), (FACES[2].1, "R")] {
        // SAFETY: 引数は仮想キーコード。
        let state = unsafe { GetAsyncKeyState(vk) };
        if state as u16 & 0x8000 != 0 {
            stuck.push(name);
        }
    }
    stuck
}

/// 終了時に、A と仮想修飾キーが押されたまま残っていないかを表示する。
fn report_stuck_keys() {
    let stuck = stuck_keys();
    if stuck.is_empty() {
        println!("押されたまま残ったキー: なし（A・N・L・R の仮想修飾キー）");
    } else {
        println!("押されたまま残ったキー: {}（不合格）", stuck.join(", "));
    }
}

fn cmd_list(session: &Session) {
    let keyboards = session.keyboards();
    if keyboards.is_empty() {
        println!("キーボードが見つかりません");
    }
    for (device, id) in keyboards {
        println!("デバイス {device}: {id}");
    }
}

fn cmd_send(session: &Session, device: Option<i32>) -> Result<(), String> {
    let keyboards = session.keyboards();
    let device = match device {
        Some(d) if keyboards.iter().any(|(k, _)| *k == d) => d,
        Some(d) => return Err(format!("デバイス {d} はキーボードではないか、見つかりません")),
        None => keyboards.first().map(|(d, _)| *d).ok_or("キーボードが見つかりません")?,
    };
    println!("5 秒以内に、確かめるアプリの入力欄を前面にしてください……");
    std::thread::sleep(Duration::from_secs(5));
    for face in 0..FACES.len() {
        session.send(device, &press_with_face(face));
        session.send(device, &[key(KEY_A, KEY_UP)]);
        std::thread::sleep(Duration::from_millis(100));
    }
    println!("デバイス {device} から送りました。かな入力なら「ちをん」、英数入力なら「aaa」になっていれば合格です。");
    std::thread::sleep(Duration::from_millis(200));
    report_stuck_keys();
    Ok(())
}

/// filter の送り先。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    /// 押したキーボード
    Same,
    /// 押したのとは別のキーボード（番号の小さいもの）
    Other,
    /// 指定したデバイス番号
    Device(i32),
}

fn cmd_filter(session: &Session, to: Target, release_own: bool, seconds: u64) -> Result<(), String> {
    let keyboards: Vec<i32> = session.keyboards().into_iter().map(|(d, _)| d).collect();
    if to == Target::Other && keyboards.len() < 2 {
        return Err("--to other にはキーボードが 2 台要ります（inject list で確かめてください）".into());
    }
    if let Target::Device(d) = to
        && !keyboards.contains(&d)
    {
        return Err(format!("デバイス {d} はキーボードではないか、見つかりません"));
    }
    // SAFETY: is_keyboard は interception.dll の関数で、述語として渡せる。
    unsafe { (session.api.set_filter)(session.context, session.api.is_keyboard, FILTER_KEY_ALL) };
    println!(
        "{seconds} 秒の間、A の位置のキーを N → L → R の面で{}送ります。F12 で終わります。",
        match to {
            Target::Same => String::new(),
            Target::Other => "、押したのとは別のキーボードから".to_string(),
            Target::Device(d) => format!("、デバイス {d} から"),
        } + if release_own { "（解放は離したキーボードから）" } else { "" }
    );

    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut next_face = 0usize;
    // A を押している間の (送り先, 面)。リピートは同じ面で繰り返し、解放は押下を送ったキーボードから送る。
    let mut a_down: Option<(i32, usize)> = None;
    let (mut translated, mut passed) = (0u32, 0u32);
    while Instant::now() < deadline {
        // SAFETY: context は有効。
        let device = unsafe { (session.api.wait_with_timeout)(session.context, 100) };
        if device <= 0 {
            continue;
        }
        let mut stroke = Stroke::default();
        // SAFETY: stroke は 1 個分の Stroke。
        if unsafe { (session.api.receive)(session.context, device, &mut stroke, 1) } <= 0 {
            continue;
        }
        let k = stroke.key;
        let is_up = k.state & KEY_UP != 0;
        if k.code == KEY_F12 && k.state & !KEY_UP == 0 {
            if is_up {
                break;
            }
            continue;
        }
        if k.code == KEY_A && k.state & !KEY_UP == 0 {
            translated += 1;
            let target = match to {
                Target::Same => device,
                Target::Other => *keyboards.iter().find(|d| **d != device).expect("2 台ある"),
                Target::Device(d) => d,
            };
            match (is_up, a_down) {
                (false, Some((t, face))) => session.send(t, &press_with_face(face)),
                (false, None) => {
                    let face = next_face;
                    next_face = (next_face + 1) % FACES.len();
                    session.send(target, &press_with_face(face));
                    a_down = Some((target, face));
                }
                (true, Some((t, _))) => {
                    session.send(if release_own { device } else { t }, &[key(KEY_A, KEY_UP)]);
                    a_down = None;
                }
                (true, None) => session.send(device, &[k]),
            }
            continue;
        }
        passed += 1;
        session.send(device, &[k]);
    }
    if let Some((t, _)) = a_down {
        session.send(t, &[key(KEY_A, KEY_UP)]);
    }
    println!(
        "終わりました。A を変換した回数: {translated}（押下・リピート・解放）、そのまま通したキーイベント: {passed}。次に使う面: {}",
        FACE_NAMES[next_face]
    );
    std::thread::sleep(Duration::from_millis(200));
    report_stuck_keys();
    Ok(())
}

/// フックが記録した、テスト用のキーのイベント: (スキャンコード, VK, フラグ)
static EVENTS: Mutex<Vec<(u32, u32, u32)>> = Mutex::new(Vec::new());

/// 低レベルのキーボードフック。テスト用のキー（0x6A〜0x6C と A）だけを記録し、すべてそのまま次に渡す。
unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: WH_KEYBOARD_LL の lparam は KBDLLHOOKSTRUCT を指す。
        let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let scan = info.scanCode;
        if scan == u32::from(KEY_A) || FACES.iter().any(|(s, _)| u32::from(*s) == scan) {
            EVENTS.lock().unwrap().push((scan, info.vkCode, info.flags));
        }
    }
    // SAFETY: 受け取った引数をそのまま渡す。
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

/// フックを別のスレッドで動かす（低レベルのフックにはメッセージループが要る）。戻り値はスレッド ID と、終了を待つハンドル。
fn start_hook() -> (u32, std::thread::JoinHandle<()>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        // SAFETY: 自分のモジュールに置いた関数をフックにする。メッセージループを回し、終わったら外す。
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let hhook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), module, 0);
            tx.send(GetCurrentThreadId()).unwrap();
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
            if !hhook.is_null() {
                UnhookWindowsHookEx(hhook);
            }
        }
    });
    (rx.recv().unwrap(), handle)
}

fn describe(scan: u32, vk: u32, flags: u32) -> String {
    let name = if scan == u32::from(KEY_A) {
        "A".to_string()
    } else {
        let i = FACES.iter().position(|(s, _)| u32::from(*s) == scan).unwrap();
        FACE_NAMES[i].to_string()
    };
    let action = if flags & 0x80 != 0 { "解放" } else { "押下" };
    let injected = if flags & 0x10 != 0 { "、送られた印あり" } else { "" };
    format!("{name}{action}(vk {vk:#04x}{injected})")
}

fn cmd_probe(session: &Session, device: Option<i32>) -> Result<(), String> {
    let keyboards = session.keyboards();
    let device = match device {
        Some(d) if keyboards.iter().any(|(k, _)| *k == d) => d,
        Some(d) => return Err(format!("デバイス {d} はキーボードではないか、見つかりません")),
        None => keyboards.first().map(|(d, _)| *d).ok_or("キーボードが見つかりません")?,
    };
    let (thread, handle) = start_hook();
    println!("5 秒以内に、メモ帳の入力欄を前面にしてください。その後は何も打たないでください……");
    std::thread::sleep(Duration::from_secs(5));
    let down = |face: usize| key(FACES[face].0, KEY_DOWN);
    let up = |face: usize| key(FACES[face].0, KEY_UP);
    let variants: [(&str, fn(&Session, i32, KeyStroke, KeyStroke)); 4] = [
        ("1: [面↓ A↓ 面↑] [A↑]（まとめて送る）", |s, d, fd, fu| {
            s.send_batch(d, &[fd, key(KEY_A, KEY_DOWN), fu]);
            s.send_batch(d, &[key(KEY_A, KEY_UP)]);
        }),
        ("2: [面↓] [A↓] [面↑] [A↑]（1 つずつ。filter・send と同じ）", |s, d, fd, fu| {
            s.send(d, &[fd]);
            s.send(d, &[key(KEY_A, KEY_DOWN)]);
            s.send(d, &[fu]);
            s.send(d, &[key(KEY_A, KEY_UP)]);
        }),
        ("3: [面↓ A↓ 面↑ A↑]（4 つまとめる）", |s, d, fd, fu| {
            s.send_batch(d, &[fd, key(KEY_A, KEY_DOWN), fu, key(KEY_A, KEY_UP)]);
        }),
        ("4: [面↓ 面↑]（仮想修飾キーだけ）", |s, d, fd, fu| {
            s.send_batch(d, &[fd, fu]);
        }),
    ];
    for (title, send) in variants {
        EVENTS.lock().unwrap().clear();
        let mut stuck_after = Vec::new();
        for face in 0..FACES.len() {
            send(session, device, down(face), up(face));
            std::thread::sleep(Duration::from_millis(80));
            stuck_after.push(format!("{}の後: {}", FACE_NAMES[face], {
                let s = stuck_keys();
                if s.is_empty() { "なし".to_string() } else { s.join(",") }
            }));
        }
        std::thread::sleep(Duration::from_millis(100));
        let events: Vec<String> = EVENTS.lock().unwrap().iter().map(|(s, v, f)| describe(*s, *v, *f)).collect();
        println!("\n送り方 {title}");
        println!("  Windows が受け取ったもの: {}", if events.is_empty() { "なし".to_string() } else { events.join(" ") });
        println!("  押されたまま残ったキー: {}", stuck_after.join(" / "));
        // 次の送り方に持ち越さないよう、仮想修飾キーと A の解放を 1 つずつ送り直す
        for face in 0..FACES.len() {
            session.send(device, &[up(face)]);
        }
        session.send(device, &[key(KEY_A, KEY_UP)]);
        std::thread::sleep(Duration::from_millis(100));
        let left = stuck_keys();
        if !left.is_empty() {
            println!("  解放を送り直しても残ったキー: {}", left.join(","));
        }
    }
    // SAFETY: フックのスレッドに終了を知らせる。
    unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) };
    handle.join().ok();
    println!("\nメモ帳に入力された文字も教えてください（かな入力なら、送り方 2 で「ちをん」と入るのが期待どおり。まとめて送る 1・3・4 は最初のストロークしか届かないので、何も入らない）。");
    Ok(())
}

fn default_dll() -> PathBuf {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("interception.dll")));
    if let Some(p) = beside.filter(|p| p.exists()) {
        return p;
    }
    let profile = std::env::var_os("USERPROFILE").unwrap_or_default();
    PathBuf::from(profile).join(r"Downloads\Interception\library\x64\interception.dll")
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut command = None;
    let (mut dll, mut device, mut to, mut seconds) = (None, None, Target::Same, 60u64);
    let mut release_own = false;
    let mut i = 0;
    while i < args.len() {
        let value = |i: usize| args.get(i + 1).cloned().ok_or(format!("{} の値がありません", args[i]));
        match args[i].as_str() {
            "--dll" => {
                dll = Some(PathBuf::from(value(i)?));
                i += 1;
            }
            "--device" => {
                device = Some(value(i)?.parse().map_err(|_| "--device は数")?);
                i += 1;
            }
            "--to" => {
                to = match value(i)?.as_str() {
                    "other" => Target::Other,
                    "same" => Target::Same,
                    v => Target::Device(v.parse().map_err(|_| format!("--to は same・other・デバイス番号のどれかです: {v}"))?),
                };
                i += 1;
            }
            "--release-own" => release_own = true,
            "--seconds" => {
                seconds = value(i)?.parse().map_err(|_| "--seconds は数")?;
                i += 1;
            }
            c if command.is_none() => command = Some(c.to_string()),
            other => return Err(format!("知らない引数: {other}")),
        }
        i += 1;
    }
    let dll = dll.unwrap_or_else(default_dll);
    let api = Interception::load(&dll)?;
    let session = Session::open(&api)?;
    match command.as_deref() {
        Some("list") => {
            cmd_list(&session);
            Ok(())
        }
        Some("send") => cmd_send(&session, device),
        Some("filter") => cmd_filter(&session, to, release_own, seconds),
        Some("probe") => cmd_probe(&session, device),
        _ => Err(
            "使い方: inject list | send [--device N] | probe [--device N] | filter [--to same|other|N] [--release-own] [--seconds S]  （共通: --dll <path>）"
                .into(),
        ),
    }
}

fn main() {
    if let Err(message) = run() {
        eprintln!("{message}");
        std::process::exit(1);
    }
}
