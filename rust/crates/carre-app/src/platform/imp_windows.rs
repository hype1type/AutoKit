use std::path::Path;
use std::sync::{Mutex, OnceLock};

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{GlobalFree, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, EnumWindows, GetClientRect, GetCursorPos, GetWindowLongPtrW,
    GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, LoadCursorW, LoadImageW, MessageBoxW, PostMessageW, SendMessageW,
    SetCursor, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_WNDPROC, HTBOTTOM, HTBOTTOMLEFT,
    HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
    HWND_NOTOPMOST, HWND_TOPMOST, ICON_BIG, ICON_SMALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE,
    IDC_SIZEWE, IMAGE_ICON, LR_DEFAULTSIZE, LR_LOADFROMFILE, MB_ICONERROR, MB_OK, SC_MAXIMIZE,
    SC_MINIMIZE, SC_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_RESTORE,
    WM_CLOSE, WM_SETICON, WM_SYSCOMMAND, WNDPROC,
};

/// 窗口最小尺寸（逻辑像素）：拖动时按 DPI 换成物理像素再夹。
use carre_core::constants::WINDOW_MIN_SIZE as MIN_SIZE;

/// 自绘标题栏高度（逻辑像素）：标题栏拖动区的命中范围按它算。
use crate::state::TITLE_BAR_H;

struct Finder {
    pid: u32,
    found: HWND,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let finder = &mut *(lparam as *mut Finder);
    let mut owner: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut owner);
    if owner == finder.pid
        && IsWindowVisible(hwnd) != 0
        && GetWindowTextLengthW(hwnd) > 0
        && finder.found.is_null()
    {
        finder.found = hwnd;
        return 0; // 找到就停
    }
    1
}

/// 记住的窗口句柄（`install_frame_hook` / 首次枚举时写入）。
///
/// 为什么缓存：`EnumWindows` 是**跨线程**的重活，而且在 gpui 的
/// 输入回调里同步调用它容易撞上框架内部借用的状态；拿到一次就够了。
static MAIN_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// 本进程的主窗口句柄（拿不到时返回空指针）。
fn main_window() -> HWND {
    use std::sync::atomic::Ordering;
    let cached = MAIN_HWND.load(Ordering::Relaxed);
    if cached != 0 && unsafe { IsWindow(cached as HWND) } != 0 {
        return cached as HWND;
    }
    let mut finder = Finder {
        pid: std::process::id(),
        found: std::ptr::null_mut(),
    };
    unsafe {
        EnumWindows(Some(enum_proc), &mut finder as *mut Finder as LPARAM);
    }
    if !finder.found.is_null() {
        MAIN_HWND.store(finder.found as isize, Ordering::Relaxed);
    }
    finder.found
}

/// 置顶 / 取消置顶；返回是否真的改到了窗口。
pub fn set_topmost(on: bool) -> bool {
    let hwnd = main_window();
    if hwnd.is_null() {
        return false;
    }
    let insert_after = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
    let ok = unsafe {
        SetWindowPos(
            hwnd,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
    ok != 0
}

/// 把 .ico 设成窗口图标（任务栏 + 标题栏）。
pub fn apply_icon(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let hwnd = main_window();
    if hwnd.is_null() {
        return false;
    }
    let wide: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        for (which, size) in [(ICON_BIG, 0), (ICON_SMALL, 0)] {
            let icon = LoadImageW(
                std::ptr::null_mut(),
                wide.as_ptr(),
                IMAGE_ICON,
                size,
                size,
                LR_LOADFROMFILE | LR_DEFAULTSIZE,
            );
            if !icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, which as usize, icon as isize);
            }
        }
    }
    true
}

/// 把剪贴板里的位图存成 PNG；剪贴板没有图时返回 false。
///
/// Windows 的 `CF_DIB` 是**裸 DIB**（没有 14 字节的 `BITMAPFILEHEADER`），
/// 所以这里先补头再交给 `image` 解码 —— 这样位深、调色板、行序（高度为负
/// 表示自顶向下）都由解码器处理，不用自己算扫描行。
pub fn clipboard_image_to_png(out: &Path) -> bool {
    const CF_DIB: u32 = 8;
    unsafe {
        if IsClipboardFormatAvailable(CF_DIB) == 0 {
            return false;
        }
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        let result = read_dib_png(out);
        CloseClipboard();
        result
    }
}

unsafe fn read_dib_png(out: &Path) -> bool {
    const CF_DIB: u32 = 8;
    let handle = GetClipboardData(CF_DIB);
    if handle.is_null() {
        return false;
    }
    let ptr = GlobalLock(handle);
    if ptr.is_null() {
        return false;
    }
    let len = GlobalSize(handle);
    let bytes = if len >= 40 {
        std::slice::from_raw_parts(ptr as *const u8, len).to_vec()
    } else {
        Vec::new()
    };
    GlobalUnlock(handle);
    let Some(bmp) = dib_to_bmp(&bytes) else {
        return false;
    };
    match image::load_from_memory_with_format(&bmp, image::ImageFormat::Bmp) {
        Ok(img) => img.save_with_format(out, image::ImageFormat::Png).is_ok(),
        Err(_) => false,
    }
}

/// 给裸 DIB 补上 `BITMAPFILEHEADER`，得到可解码的 .bmp 字节流。
fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let u16_at = |o: usize| u16::from_le_bytes([dib[o], dib[o + 1]]) as usize;
    let u32_at =
        |o: usize| u32::from_le_bytes([dib[o], dib[o + 1], dib[o + 2], dib[o + 3]]) as usize;
    let header_size = u32_at(0);
    let bit_count = u16_at(14);
    let clr_used = u32_at(32);
    // 调色板：显式指定优先，否则 8 位及以下按位深推算，其余无调色板。
    let colors = if clr_used > 0 {
        clr_used
    } else if bit_count <= 8 {
        1usize << bit_count
    } else {
        0
    };
    let offset = 14 + header_size + colors * 4;
    let file_size = 14 + dib.len();
    if offset > file_size {
        return None;
    }
    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]); // bfReserved1/2
    out.extend_from_slice(&(offset as u32).to_le_bytes());
    out.extend_from_slice(dib);
    Some(out)
}

/// 把一张图片文件写进系统剪贴板（CF_DIB），供粘贴到微信 / Word 等。
///
/// 剪贴板要的是**裸 DIB**（`BITMAPINFOHEADER` + 像素，没有 14 字节的
/// `BITMAPFILEHEADER`）。这里把图解成 32 位、自底向上的行序，正好是
/// Windows 最常见的 CF_DIB 形态；`SetClipboardData` 之后内存归系统管，
/// 不能再 `GlobalFree`。
pub fn clipboard_write_image(path: &Path) -> bool {
    const CF_DIB: u32 = 8;
    let Ok(img) = image::open(path) else {
        return false;
    };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return false;
    }
    let dib = rgba_to_dib(&rgba, w, h);
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        let result = {
            let handle = GlobalAlloc(windows_sys::Win32::System::Memory::GMEM_MOVEABLE, dib.len());
            if handle.is_null() {
                false
            } else {
                let ptr = GlobalLock(handle);
                if ptr.is_null() {
                    GlobalFree(handle);
                    false
                } else {
                    std::ptr::copy_nonoverlapping(dib.as_ptr(), ptr as *mut u8, dib.len());
                    GlobalUnlock(handle);
                    EmptyClipboard();
                    // 系统接管这块内存：成功后不能 GlobalFree；失败才自己清
                    let ok = SetClipboardData(CF_DIB, handle);
                    if ok.is_null() {
                        GlobalFree(handle);
                    }
                    !ok.is_null()
                }
            }
        };
        CloseClipboard();
        result
    }
}

/// RGBA 图 → 32 位自底向上的 DIB 字节（`BITMAPINFOHEADER` + 像素）。
///
/// 扫描行按 4 字节对齐；`biHeight` 为正表示自底向上（跟 BMP 一致），
/// `biSizeImage` 写 0 让系统自己算也行，这里显式给出更稳。
fn rgba_to_dib(rgba: &image::RgbaImage, w: u32, h: u32) -> Vec<u8> {
    let row_bytes = w as usize * 4;
    let stride = (row_bytes + 3) & !3; // 4 字节对齐
    let header_size = 40usize;
    let mut out = Vec::with_capacity(header_size + stride * h as usize);

    // BITMAPINFOHEADER
    out.extend_from_slice(&(header_size as u32).to_le_bytes()); // biSize
    out.extend_from_slice(&(w as i32).to_le_bytes()); // biWidth
    out.extend_from_slice(&(h as i32).to_le_bytes()); // biHeight（正 = 自底向上）
    out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    out.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    out.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
    out.extend_from_slice(&(stride * h as usize).to_le_bytes()[..4]); // biSizeImage（占位，下面覆盖）
    out.extend_from_slice(&[0u8; 16]); // 分辨率 + 调色板，BI_RGB 下全 0

    // 覆盖 biSizeImage（正确的 4 字节）
    let image_size = (stride * h as usize) as u32;
    let start = 20;
    out[start..start + 4].copy_from_slice(&image_size.to_le_bytes());

    // 像素：自底向上（BMP 的行序是最后一行在前），每行 BGRA
    for y in (0..h).rev() {
        let mut row = Vec::with_capacity(stride);
        for x in 0..w {
            let p = rgba.get_pixel(x, y);
            row.push(p[2]); // B
            row.push(p[1]); // G
            row.push(p[0]); // R
            row.push(p[3]); // A
        }
        while row.len() < stride {
            row.push(0);
        }
        out.extend_from_slice(&row);
    }
    out
}
/// 鼠标左键此刻是不是真的按着。
///
/// 给「看图 / 图面拖动」兜底：gpui 的 `MouseMoveEvent` 不带按键状态，
/// 而「松手」事件有可能收不到（松在窗口外、或者被 `.occlude()` 的弹层
/// 挡掉了监听器），拖动状态就会一直留着 —— 表现成「点一下之后图跟着鼠标走」。
/// 每次移动前问一句物理状态，假的拖动就再也演不下去。
pub fn left_button_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    // 最高位 = 当前是否按下（最低位是「上次调用后按过」的粘滞标记，忽略）
    unsafe { (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0 }
}

/// 右键此刻是不是按着（PDF 窗口用右键拖动画布）。
pub fn right_button_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_RBUTTON};
    unsafe { (GetAsyncKeyState(VK_RBUTTON as i32) as u16 & 0x8000) != 0 }
}

/// 用系统默认程序打开一个链接 / 文件（`ShellExecuteW "open"`）。
///
/// 为什么不用 `Command::new("cmd").arg("/C").arg("start")`：那条路要经过
/// cmd 的解析，URL 里带 `&` `^` 就会被吃掉半截；`ShellExecuteW` 是直接
/// 交给 shell 的，跟资源管理器里双击一个效果。
pub fn open_url(target: &str) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let target = target.trim();
    if target.is_empty() {
        return false;
    }
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain(std::iter::once(0)).collect() };
    let operation = wide("open");
    let file = wide(target);
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // 返回值 > 32 才算成功（32 以下都是错误码，见 ShellExecute 文档）
    result as isize > 32
}

/// 在资源管理器里打开一个目录（不存在就先建出来）。
pub fn open_dir(dir: &std::path::Path) -> bool {
    let _ = std::fs::create_dir_all(dir);
    open_url(&dir.to_string_lossy())
}

/// 系统当前是不是「深色」（Windows「个性化 → 颜色」里的应用模式）。
///
/// 读 `HKCU\...\Themes\Personalize\AppsUseLightTheme`：0 = 深色，1 = 浅色。
/// 拿不到（键不存在、权限不够）就返回 `None`，调用方保持现有主题即可。
pub fn system_prefers_dark() -> Option<bool> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    };

    let sub: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let value: Vec<u16> = "AppsUseLightTheme"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut key = std::ptr::null_mut();
    let opened = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ, &mut key) };
    if opened != 0 {
        return None;
    }

    let mut kind: u32 = 0;
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let queried = unsafe {
        RegQueryValueExW(
            key,
            value.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            &mut data as *mut u32 as *mut u8,
            &mut size,
        )
    };
    unsafe { RegCloseKey(key) };

    if queried != 0 || kind != REG_DWORD {
        return None;
    }
    Some(data == 0)
}

// ------------------------------------------------------------------
// 单实例
//
// 两个进程同时开着会一起写 config.json / specs / history.json，
// 后写的直接把先写的盖掉，而且不会报错 —— 挂的图、打的标记说没就没。
// 用一个命名互斥量拦在入口最省事：第二个实例发现锁已存在，
// 把已经开着的那个窗口叫到前面来，自己退出。
// ------------------------------------------------------------------

/// 抢单实例锁。返回 `true` 表示「我是第一个」，可以继续启动。
pub fn claim_single_instance() -> bool {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Threading::CreateMutexW;

    // 句柄要活到进程结束：故意不 CloseHandle，交给系统回收。
    static MUTEX: OnceLock<isize> = OnceLock::new();

    let name: Vec<u16> = "Local\\CarRe.App.SingleInstance"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 1, name.as_ptr()) };
    if handle.is_null() {
        // 连锁都创建不出来（极端情况），别把用户挡在门外
        return true;
    }
    // 这条必须紧跟着 CreateMutexW：GetLastError 会被别的调用清掉
    let already = unsafe { GetLastError() } == 183; // ERROR_ALREADY_EXISTS
    let _ = MUTEX.set(handle as isize);
    !already
}

/// 把已经在跑的那个窗口叫到前面（标题以 `APP_TITLE` 开头）。
pub fn focus_existing_window() -> bool {
    struct Finder {
        found: HWND,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
        let finder = &mut *(lparam as *mut Finder);
        let len = unsafe { GetWindowTextLengthW(hwnd) };
        if len <= 0 {
            return 1;
        }
        let mut buf: Vec<u16> = vec![0; len as usize + 1];
        let read = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if read <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&buf[..read as usize]);
        if title.starts_with(carre_core::constants::APP_TITLE) {
            finder.found = hwnd;
            return 0;
        }
        1
    }

    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowTextW, SetForegroundWindow};

    let mut finder = Finder {
        found: std::ptr::null_mut(),
    };
    unsafe { EnumWindows(Some(enum_proc), &mut finder as *mut Finder as LPARAM) };
    if finder.found.is_null() {
        return false;
    }
    unsafe {
        ShowWindow(finder.found, SW_RESTORE);
        SetForegroundWindow(finder.found);
    }
    true
}

/// 让窗口进入系统自带的「移动」循环。
///
/// **现在没有调用方**：`WM_NCLBUTTONDOWN / HTCAPTION` 会被 gpui 当成普通
/// 鼠标按下派发掉，`DefWindowProc` 收不到，系统的移动循环根本起不来
/// （挪一格窗口都不动，实测）。标题栏拖动改由 [`start_move`] 自己算。
/// 留在这里是给以后排查留个对照，别在 UI 里再调它。
#[allow(dead_code)]
pub fn start_window_drag() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, HTCAPTION, WM_NCLBUTTONDOWN};
    let hwnd = main_window();
    if hwnd.is_null() {
        return;
    }
    unsafe {
        ReleaseCapture();
        SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
    }
}

/// 最小化窗口（自绘标题栏的「–」）。
///
/// 走 `PostMessage(WM_SYSCOMMAND)` 而不是同步 `ShowWindow`：这两个函数是
/// 在 gpui 的**输入回调栈里**被调用的，同步改窗口状态会立刻把 `WM_SIZE`
/// 打进 gpui 的窗口过程，而此刻框架正借着内部的 `App` / `Window` ——
/// 轻则 resize 回调被丢掉（布局停在旧尺寸，按钮命中位置全错，表现为
/// 「最大化后再点没反应」），重则 `RefCell already borrowed` 直接闪退。
/// 投递到消息队列就等这一拍回调走完再处理，跟人工点系统按钮完全同路。
pub fn minimize_window() {
    let hwnd = main_window();
    if !hwnd.is_null() {
        unsafe {
            PostMessageW(hwnd, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0);
        }
    }
}

/// 最大化 / 还原（自绘标题栏的「□」，再点一下回原尺寸）。
///
/// 同 [`minimize_window`]：必须是投递，不能同步 `ShowWindow`。
pub fn toggle_maximize() {
    let hwnd = main_window();
    if hwnd.is_null() {
        return;
    }
    let command = if unsafe { IsZoomed(hwnd) } != 0 {
        SC_RESTORE
    } else {
        SC_MAXIMIZE
    };
    unsafe {
        PostMessageW(hwnd, WM_SYSCOMMAND, command as usize, 0);
    }
}

/// 关闭窗口（自绘标题栏的「×」）。走 `WM_CLOSE`，gpui 会正常走关闭流程
/// （配置保存、子窗口清理都还在），不要用 `DestroyWindow` 硬拆。
pub fn close_window() {
    let hwnd = main_window();
    if !hwnd.is_null() {
        unsafe {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
    }
}

// ------------------------------------------------------------------
// 自绘窗口边框：边缘拖动改变窗口大小、标题栏拖动移动窗口
//
// 为什么要挂钩窗口过程：系统标题栏关掉之后，`WM_NCHITTEST` 其实还能正确
// 报出 `HTLEFT / HTTOPLEFT …`（实测过），但 `WM_NCLBUTTONDOWN` 到了 gpui
// 那里会被它的消息循环吃掉（gpui 先把这次按下当成一次普通鼠标事件派发，
// 然后直接返回，不再交给 `DefWindowProc`），系统的 sizing / moving 循环
// 根本没起来 —— 表现就是「鼠标在边缘变成双向箭头，却怎么拖都不动」。
//
// 所以这里自己接管：
// 1. `WM_NCHITTEST`：把客户区最外圈几像素也算成边框，标题栏空白段报
//    `HTCAPTION`（抓握手感跟有边框时一致）；
// 2. `WM_NCLBUTTONDOWN` 落在边框上：记住起始矩形和方向，自己 `SetWindowPos`；
//    落在标题栏上：记住起点，按光标位移移动窗口；
// 3. 拖动过程中按方向换光标，让用户看得出哪里能抓。
// ------------------------------------------------------------------

/// 一次边框拖动的现场。
#[derive(Clone, Copy)]
struct Resize {
    /// `WM_NCHITTEST` 的命中值（HTLEFT … HTBOTTOMRIGHT）
    edge: u32,
    rect: RECT,
    start_x: i32,
    start_y: i32,
}

static PREV_PROC: OnceLock<isize> = OnceLock::new();
static RESIZING: Mutex<Option<Resize>> = Mutex::new(None);

/// 一次标题栏拖动的现场（`WM_NCLBUTTONDOWN / HTCAPTION`）。
///
/// 系统的移动循环指望不上：`WM_NCLBUTTONDOWN / HTCAPTION` 走 `DefWindowProc`
/// 才会进循环，而这条消息在 gpui 那一层就被当成普通鼠标按下派发掉了
/// （实测 `PostMessage` 一条一模一样的消息也拖不动），所以跟改大小一样自己算。
#[derive(Clone, Copy)]
struct Moving {
    rect: RECT,
    start_x: i32,
    start_y: i32,
    /// 按下时窗口是不是最大化：最大化状态下**不能**立刻还原，
    /// 否则「双击标题栏」的第一下就把窗口还原、第二下又最大化，
    /// 净效果等于没反应。等鼠标真的移开几像素再还原。
    zoomed: bool,
}

static MOVING: Mutex<Option<Moving>> = Mutex::new(None);

// 这两把锁都在窗口过程里拿。一旦某次 panic 让锁「中毒」，`unwrap()`
// 就会让**之后每一条窗口消息**都跟着 panic —— 表现是点一下窗口就没了。
// 里面存的只是一次拖拽的现场，没有必须回滚的状态，中毒了接着用即可。
fn lock_resize() -> std::sync::MutexGuard<'static, Option<Resize>> {
    RESIZING.lock().unwrap_or_else(|err| err.into_inner())
}

fn lock_move() -> std::sync::MutexGuard<'static, Option<Moving>> {
    MOVING.lock().unwrap_or_else(|err| err.into_inner())
}

const WM_NCHITTEST: u32 = 0x0084;
const WM_NCLBUTTONDOWN: u32 = 0x00a1;
const WM_NCLBUTTONDBLCLK: u32 = 0x00a3;
const WM_NCMOUSEMOVE: u32 = 0x00a0;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_SETCURSOR: u32 = 0x0020;

/// 边框命中值里哪些是「改大小」（`HTLEFT` 到 `HTBOTTOMRIGHT`）。
fn is_resize_hit(hit: u32) -> bool {
    (HTLEFT..=HTBOTTOMRIGHT).contains(&hit)
}

/// 把 `LPARAM` 里的两个 16 位有符号坐标拆出来（`WM_NCHITTEST` /
/// `WM_NCLBUTTONDOWN` 带的都是**屏幕坐标**）。
fn lparam_xy(lparam: LPARAM) -> (i32, i32) {
    let v = lparam as usize;
    let x = (v & 0xffff) as u16 as i16 as i32;
    let y = ((v >> 16) & 0xffff) as u16 as i16 as i32;
    (x, y)
}

/// 窗口当前 DPI 相对 96 的倍率（最小尺寸、抓取厚度都按它换算）。
fn dpi_scale(hwnd: HWND) -> f32 {
    (unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0).max(0.5)
}

/// 从窗口边框往客户区里补多宽也当作「可抓的边」。
///
/// 系统只留了很窄一条非客户区，手抓上去经常偏到客户区里，所以往里补同样
/// 宽的一段（约 5px@96dpi，高 DPI 按比例放大）。
fn grab_thickness(hwnd: HWND) -> i32 {
    ((5.0 * dpi_scale(hwnd)).round() as i32).max(4)
}

/// 窗口最小尺寸（物理像素）—— 拖过头就卡在这里，别让窗口被拖成一条。
fn min_size(hwnd: HWND) -> (i32, i32) {
    let s = dpi_scale(hwnd);
    (
        (MIN_SIZE.0 * s).round() as i32,
        (MIN_SIZE.1 * s).round() as i32,
    )
}

/// 屏幕坐标落在窗口哪条边上（返回 `WM_NCHITTEST` 的命中值）。
fn edge_at(hwnd: HWND, x: i32, y: i32) -> Option<u32> {
    // 最大化 / 最小化时不给改大小，否则拖一下就掉出最大化状态
    if unsafe { IsZoomed(hwnd) } != 0 || unsafe { IsIconic(hwnd) } != 0 {
        return None;
    }
    // 拿**客户区**做基准：系统那几条非客户区已经归它管了，我们只在客户区
    // 最外圈再补一段，凑成一条好抓的边（用窗口矩形当基准的话这段会落在
    // 非客户区里，等于没补）。
    let mut c = RECT::default();
    unsafe { GetClientRect(hwnd, &mut c) };
    let mut p = POINT { x, y };
    unsafe { ScreenToClient(hwnd, &mut p) };
    let g = grab_thickness(hwnd);
    let left = p.x - c.left < g;
    let right = (c.right - 1) - p.x < g;
    let top = p.y - c.top < g;
    let bottom = (c.bottom - 1) - p.y < g;
    match (top, bottom, left, right) {
        (true, _, true, _) => Some(HTTOPLEFT),
        (true, _, _, true) => Some(HTTOPRIGHT),
        (_, true, true, _) => Some(HTBOTTOMLEFT),
        (_, true, _, true) => Some(HTBOTTOMRIGHT),
        (true, _, _, _) => Some(HTTOP),
        (_, true, _, _) => Some(HTBOTTOM),
        (_, _, true, _) => Some(HTLEFT),
        (_, _, _, true) => Some(HTRIGHT),
        _ => None,
    }
}

/// 标题栏「空白拖动区」是否命中（客户区坐标）。
///
/// 这里把命中值直接报成 `HTCAPTION`，把拖动**交给系统**，而不是在 gpui
/// 里模拟。原因：`start_window_drag()` 那条路是 `ReleaseCapture` +
/// `WM_NCLBUTTONDOWN/HTCAPTION`，系统会立刻进入**模态移动循环** ——
/// 鼠标不松手就不返回，双击的第二下永远到不了 gpui，于是「双击标题栏
/// 最大化」形同虚设（而且拖动中的缩放/吸附也得自己补）。申报 HTCAPTION
/// 之后拖动、双击最大化/还原、贴边分屏全是原生行为，一行都不用维护。
///
/// 左右两端留给按钮：左边 ≡ 占 26px，右边三个 38px 的窗口按钮 + 间距。
fn caption_at(hwnd: HWND, p: POINT, client: &RECT) -> bool {
    let s = dpi_scale(hwnd);
    let bar = (TITLE_BAR_H * s).round() as i32;
    let left = (34.0 * s).round() as i32;
    let right = client.right - (130.0 * s).round() as i32;
    p.y >= client.top && p.y < client.top + bar && p.x >= left && p.x < right
}

fn start_resize(hwnd: HWND, edge: u32, lparam: LPARAM) -> bool {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r) };
    let (x, y) = lparam_xy(lparam);
    *lock_resize() = Some(Resize {
        edge,
        rect: r,
        start_x: x,
        start_y: y,
    });
    // 抓住鼠标：拖到窗口外也还能收到移动 / 松手
    unsafe { SetCapture(hwnd) };
    true
}

/// 拖动中：按方向重算窗口矩形。返回 true 表示这条消息已经被吃掉。
fn step_resize(hwnd: HWND) -> bool {
    let Some(state) = *lock_resize() else {
        return false;
    };
    // 同 `step_move`：按键已经松开就收摊，别把后续鼠标消息一直吞着
    if !left_button_down() {
        end_resize();
        return false;
    }
    let mut cur = POINT::default();
    if unsafe { GetCursorPos(&mut cur) } == 0 {
        return true;
    }
    let (dx, dy) = (cur.x - state.start_x, cur.y - state.start_y);
    let (min_w, min_h) = min_size(hwnd);
    let (mut l, mut t, mut r, mut b) = (
        state.rect.left,
        state.rect.top,
        state.rect.right,
        state.rect.bottom,
    );
    match state.edge {
        HTLEFT => l += dx,
        HTRIGHT => r += dx,
        HTTOP => t += dy,
        HTBOTTOM => b += dy,
        HTTOPLEFT => {
            l += dx;
            t += dy;
        }
        HTTOPRIGHT => {
            r += dx;
            t += dy;
        }
        HTBOTTOMLEFT => {
            l += dx;
            b += dy;
        }
        HTBOTTOMRIGHT => {
            r += dx;
            b += dy;
        }
        _ => {}
    }
    // 夹到最小尺寸：哪条边在动就往回顶哪条
    if r - l < min_w {
        if matches!(state.edge, HTLEFT | HTTOPLEFT | HTBOTTOMLEFT) {
            l = r - min_w;
        } else {
            r = l + min_w;
        }
    }
    if b - t < min_h {
        if matches!(state.edge, HTTOP | HTTOPLEFT | HTTOPRIGHT) {
            t = b - min_h;
        } else {
            b = t + min_h;
        }
    }
    unsafe {
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            l,
            t,
            r - l,
            b - t,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
    true
}

fn end_resize() -> bool {
    let mut guard = lock_resize();
    if guard.take().is_some() {
        unsafe { ReleaseCapture() };
        return true;
    }
    false
}

/// 标题栏按下：记下现场，开始跟着光标移动窗口。
fn start_move(hwnd: HWND, lparam: LPARAM) -> bool {
    let (x, y) = lparam_xy(lparam);
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r) };
    *lock_move() = Some(Moving {
        rect: r,
        start_x: x,
        start_y: y,
        zoomed: unsafe { IsZoomed(hwnd) } != 0,
    });
    unsafe { SetCapture(hwnd) };
    true
}

/// 拖动中：按光标相对按下点的位移整块移动窗口。
fn step_move(hwnd: HWND) -> bool {
    // 自愈：鼠标键其实已经松开了（`WM_LBUTTONUP` 丢了，比如拖到一半
    // 切了窗口），就当场收摊并**把消息交回去**。少了这一条，`MOVING`
    // 会一直挂着，之后所有 `WM_MOUSEMOVE` 都被我们吞掉 —— 表现就是
    // 「界面突然整个点不动了」。
    if !left_button_down() {
        end_move();
        return false;
    }
    let mut cur = POINT::default();
    if unsafe { GetCursorPos(&mut cur) } == 0 {
        return lock_move().is_some();
    }
    let mut guard = lock_move();
    let Some(state) = guard.as_mut() else {
        return false;
    };
    let (dx, dy) = (cur.x - state.start_x, cur.y - state.start_y);
    if state.zoomed {
        // 先别动：等鼠标离开按下点一点点，才认为是「拖」而不是「点」
        if dx.abs() < 4 && dy.abs() < 4 {
            return true;
        }
        // 最大化时按标题栏拖动：系统的习惯是先还原、再让窗口跟着走。
        // 还原后宽度会变，按「按下点在窗口宽度里的比例」摆放光标，
        // 手感跟有系统标题栏时一致，不会突然把窗口甩到屏幕角上。
        let ratio = (state.start_x - state.rect.left) as f32
            / (state.rect.right - state.rect.left).max(1) as f32;
        unsafe { ShowWindow(hwnd, SW_RESTORE) };
        let mut restored = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut restored) };
        let w = restored.right - restored.left;
        let h = restored.bottom - restored.top;
        let left = state.start_x - (w as f32 * ratio) as i32;
        let top = state.start_y - (TITLE_BAR_H * dpi_scale(hwnd)).round() as i32 / 2;
        unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                left,
                top,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
        state.rect = RECT {
            left,
            top,
            right: left + w,
            bottom: top + h,
        };
        // 以当前光标为新起点，避免还原瞬间窗口"跳"一下
        state.start_x = cur.x;
        state.start_y = cur.y;
        state.zoomed = false;
        return true;
    }
    unsafe {
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            state.rect.left + dx,
            state.rect.top + dy,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
    true
}

fn end_move() -> bool {
    let mut guard = lock_move();
    if guard.take().is_some() {
        unsafe { ReleaseCapture() };
        return true;
    }
    false
}

/// 按方向换光标（东西 / 南北 / 两条斜的），让用户知道这里能拖。
fn apply_resize_cursor(hit: u32) {
    let name = match hit {
        HTLEFT | HTRIGHT => IDC_SIZEWE,
        HTTOP | HTBOTTOM => IDC_SIZENS,
        HTTOPLEFT | HTBOTTOMRIGHT => IDC_SIZENWSE,
        HTTOPRIGHT | HTBOTTOMLEFT => IDC_SIZENESW,
        _ => return,
    };
    unsafe {
        let cursor = LoadCursorW(std::ptr::null_mut(), name);
        if !cursor.is_null() {
            SetCursor(cursor);
        }
    }
}

/// 自己的窗口过程：只处理边框相关，其余一律转给 gpui 原来的过程。
unsafe extern "system" fn frame_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // 装钩之前 `PREV_PROC` 一定已经写好；拿不到就直接放行，绝不替 gpui 做主
    let Some(prev) = PREV_PROC.get().copied() else {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    };
    let prev: WNDPROC = Some(std::mem::transmute::<isize, WndProcFn>(prev));
    let call_prev = || unsafe { CallWindowProcW(prev, hwnd, msg, wparam, lparam) };
    match msg {
        // 命中测试：客户区里最外圈也算边框（系统只给了很窄一条），
        // 标题栏的空白段算原生标题栏（拖动 / 双击最大化交给系统）
        WM_NCHITTEST => {
            let hit = call_prev();
            if hit == HTCLIENT as isize {
                let (x, y) = lparam_xy(lparam);
                if let Some(edge) = edge_at(hwnd, x, y) {
                    return edge as isize;
                }
                let mut client = RECT::default();
                unsafe { GetClientRect(hwnd, &mut client) };
                let mut p = POINT { x, y };
                unsafe { ScreenToClient(hwnd, &mut p) };
                if caption_at(hwnd, p, &client) {
                    return HTCAPTION as isize;
                }
            }
            hit
        }
        // 按下：标题栏空白段 → 自己搬窗口；边框 → 自己改大小。
        // 交给 gpui 会被它当成普通鼠标事件派发掉，系统的移动 / sizing
        // 循环永远起不来。
        WM_NCLBUTTONDOWN if wparam as u32 == HTCAPTION => {
            if start_move(hwnd, lparam) {
                return 0;
            }
            call_prev()
        }
        WM_NCLBUTTONDOWN if is_resize_hit(wparam as u32) => {
            if start_resize(hwnd, wparam as u32, lparam) {
                return 0;
            }
            call_prev()
        }
        // 双击标题栏：系统标题栏没了这个也没了，补回来
        WM_NCLBUTTONDBLCLK if wparam as u32 == HTCAPTION => {
            // 第一下按下已经进了「搬运」状态（还抓了鼠标），这里要把它收掉，
            // 否则双击完鼠标一动窗口就跟着跑。
            end_move();
            toggle_maximize();
            0
        }
        // 任何一次新的左键按下都意味着上一次拖拽已经结束。有时收不到
        // `WM_LBUTTONUP`（拖到一半切窗口、拖出屏幕），状态就永远留着，
        // 之后 `WM_MOUSEMOVE` 全被吞 → 整个界面点不动。这里兜底清一次。
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN => {
            end_move();
            end_resize();
            call_prev()
        }
        WM_MOUSEMOVE | WM_NCMOUSEMOVE => {
            if step_resize(hwnd) || step_move(hwnd) {
                0
            } else {
                call_prev()
            }
        }
        WM_LBUTTONUP => {
            if end_resize() || end_move() {
                0
            } else {
                call_prev()
            }
        }
        // 光标：停在边框上时换成双向箭头
        WM_SETCURSOR => {
            let hit = (lparam as usize & 0xffff) as u32;
            if is_resize_hit(hit) {
                apply_resize_cursor(hit);
                return 1;
            }
            call_prev()
        }
        _ => call_prev(),
    }
}

type WndProcFn = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

/// 给主窗口装上边框拖动（只装一次；装不上返回 false，调用方可以重试）。
pub fn install_frame_hook() -> bool {
    if PREV_PROC.get().is_some() {
        return true;
    }
    // 排障开关：设了 CARRE_NO_HOOK 就完全不挂钩子，
    // 用来区分「问题出在我们的窗口过程」还是「gpui 自己」。
    if std::env::var_os("CARRE_NO_HOOK").is_some() {
        return false;
    }
    let hwnd = main_window();
    if hwnd.is_null() {
        return false;
    }
    unsafe {
        let prev = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
        if prev == 0 {
            return false;
        }
        let mine = frame_proc as WndProcFn as usize as isize;
        if SetWindowLongPtrW(hwnd, GWLP_WNDPROC, mine) == 0 {
            return false;
        }
        let _ = PREV_PROC.set(prev);
    }
    true
}

/// 弹一个错误框（崩溃时用，正式版没有控制台，否则只能看到「闪退」）。
pub fn error_dialog(title: &str, body: &str) {
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }
    let (title, body) = (wide(title), wide(body));
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}
