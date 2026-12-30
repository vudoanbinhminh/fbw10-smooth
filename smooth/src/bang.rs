//! Cửa sổ nhỏ để bật tắt. Dùng ô điều khiển có sẵn của Windows cho nhẹ và đọc được bằng trình đọc màn hình.
use crate::hieu_ung;
use crate::loi::co_trong;
use crate::may::{thoat, voi};
use crate::nen::{hinst, ten_exe, wide};
use crate::nhip::APP_CUOI;
use std::cell::{Cell, RefCell};
use std::sync::atomic::Ordering::*;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const BAT: usize = 10;
const CUON: usize = 11;
const CUA_SO: usize = 12;
const HIEU_UNG: usize = 13;
const APP: usize = 14;
const DO: usize = 15;
const TAT: usize = 16;
const CHU_TINH: usize = 20;
const CHU_CUOI: usize = 21;
const RONG: i32 = 440;
const CAO: i32 = 356;

thread_local! {
    static CS: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static FONT: RefCell<Vec<HFONT>> = const { RefCell::new(Vec::new()) };
}
/// (mã, chữ, x, y, rộng, cao, kiểu)
type O = (usize, &'static str, i32, i32, i32, i32, char);
const DS: &[O] = &[
    (BAT, "&Bật Smooth", 20, 16, 400, 26, 'v'),
    (CUON, "&Cuộn chuột mượt", 44, 48, 376, 24, 'c'),
    (CUA_SO, "Chuyển &êm khi đổi cửa sổ", 44, 76, 376, 24, 'c'),
    (HIEU_UNG, "Bật lại &hiệu ứng Windows đang bị tắt (chỉ trong phiên này)", 44, 104, 376, 24, 'c'),
    (CHU_TINH, "", 20, 140, 400, 40, 's'),
    (APP, "", 20, 186, 400, 32, 'b'),
    (DO, "Đ&o trên máy này (khoảng 1 phút)", 20, 228, 232, 32, 'b'),
    (TAT, "&Tắt, trả lại như cũ", 260, 228, 160, 32, 'b'),
    (CHU_CUOI, "Đóng cửa sổ này thì Smooth vẫn chạy ngầm. Mở lại file MonikaSmooth.exe để đổi hoặc tắt.", 20, 272, 400, 40, 's'),
];

fn px(v: i32, dpi: u32) -> i32 {
    (v * dpi as i32 + 48) / 96
}
fn o(id: usize) -> HWND {
    unsafe { GetDlgItem(Some(CS.get()), id as i32) }.unwrap_or_default()
}
fn chu(id: usize, s: &str) {
    let s = wide(s);
    unsafe { let _ = SetWindowTextW(o(id), PCWSTR(s.as_ptr())); }
}

pub fn mo() {
    unsafe {
        if !CS.get().is_invalid() {
            let _ = ShowWindow(CS.get(), SW_SHOWNORMAL);
            let _ = SetForegroundWindow(CS.get());
            lam_moi();
            return;
        }
        let c = w!("MonikaRust.Smooth.Bang");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: hinst(),
            lpszClassName: c,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let kieu = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let Ok(h) = CreateWindowExW(WS_EX_CONTROLPARENT, c, w!("Smooth - Monika Rust"), kieu, CW_USEDEFAULT, CW_USEDEFAULT, 100, 100, None, None, Some(hinst()), None) else { return };
        CS.set(h);
        for &(id, s, _, _, _, _, k) in DS {
            let s = wide(s);
            let (lop, st) = match k {
                's' => (w!("STATIC"), WINDOW_STYLE(0)),
                'b' => (w!("BUTTON"), WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32)),
                _ => (w!("BUTTON"), WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32)),
            };
            let _ = CreateWindowExW(WINDOW_EX_STYLE(0), lop, PCWSTR(s.as_ptr()), WS_CHILD | WS_VISIBLE | st, 0, 0, 0, 0, Some(h), Some(HMENU(id as *mut _)), Some(hinst()), None);
        }
        xep(h, GetDpiForWindow(h).max(96), None);
        lam_moi();
        let _ = ShowWindow(h, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(h);
    }
}
fn xep(h: HWND, dpi: u32, cho: Option<RECT>) {
    unsafe {
        let f = |nang: i32, co: i32| CreateFontW(-px(co, dpi), 0, 0, 0, nang, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let (thuong, dam) = (f(400, 13), f(600, 15));
        for &(id, _, x, y, w, c, k) in DS {
            let e = o(id);
            let _ = SetWindowPos(e, None, px(x, dpi), px(y, dpi), px(w, dpi), px(c, dpi), SWP_NOZORDER | SWP_NOACTIVATE);
            SendMessageW(e, WM_SETFONT, Some(WPARAM(if k == 'v' { dam.0 } else { thuong.0 } as usize)), Some(LPARAM(1)));
        }
        FONT.with(|v| {
            for x in v.replace(vec![thuong, dam]) {
                let _ = DeleteObject(x.into());
            }
        });
        let mut r = RECT { left: 0, top: 0, right: px(RONG, dpi), bottom: px(CAO - 36, dpi) };
        let _ = AdjustWindowRectExForDpi(&mut r, WINDOW_STYLE(GetWindowLongW(h, GWL_STYLE) as u32), false, WS_EX_CONTROLPARENT, dpi);
        let (x, y, co) = cho.map_or((0, 0, SWP_NOMOVE), |c| (c.left, c.top, SET_WINDOW_POS_FLAGS(0)));
        let _ = SetWindowPos(h, None, x, y, r.right - r.left, r.bottom - r.top, co | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}
/// Tên app vừa dùng và cách cuộn đang áp cho nó: 0 theo mặc định, 1 luôn mượt, 2 để như cũ.
fn app_vua_dung() -> Option<(String, u8)> {
    let p = APP_CUOI.load(Acquire);
    let e = if p == 0 { String::new() } else { ten_exe(p) };
    if e.is_empty() {
        return None;
    }
    let k = voi(|c| {
        if co_trong(c.ini.lay("cuon-tru").unwrap_or(""), &e) {
            2
        } else if co_trong(c.ini.lay("cuon-them").unwrap_or(""), &e) {
            1
        } else {
            0
        }
    });
    Some((e, k))
}
pub fn lam_moi() {
    if CS.get().is_invalid() {
        return;
    }
    let (bat, a, b, d, ly_do, so) = voi(|c| (c.bat(), c.ini.bat("cuon", true), c.ini.bat("chuyen-cua-so", true), c.ini.bat("hieu-ung-windows", true), c.ly_do(), c.so_hieu_ung));
    unsafe {
        for (id, v) in [(BAT, bat), (CUON, a), (CUA_SO, b), (HIEU_UNG, d)] {
            SendMessageW(o(id), BM_SETCHECK, Some(WPARAM(v as usize)), Some(LPARAM(0)));
            if id != BAT {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(o(id), bat);
            }
        }
        let tat = hieu_ung::DS.iter().filter(|x| hieu_ung::doc(x) == Some(false)).count();
        let s = match ly_do {
            Some(s) if !bat && tat > 0 => format!("{s}\nWindows đang tắt sẵn {tat} hiệu ứng chuyển động."),
            Some(s) => s.to_string(),
            None if so > 0 => format!("Đang chạy. Đã bật tạm {so} hiệu ứng Windows vốn đang tắt."),
            None => "Đang chạy.".into(),
        };
        chu(CHU_TINH, &s);
        chu(CHU_CUOI, if bat {
            "Đóng cửa sổ này thì Smooth vẫn chạy ngầm. Mở lại file MonikaSmooth.exe để đổi hoặc tắt."
        } else {
            "Đánh dấu ô trên cùng để bật. Khi chưa bật, đóng cửa sổ này là Smooth thoát hẳn."
        });
        let ap = app_vua_dung();
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(o(APP), bat && a && ap.is_some());
        chu(APP, &match ap {
            None => "Chỉnh riêng cho app vừa dùng: chưa có app nào".into(),
            Some((e, k)) => format!("Cuộn trong {e}: {}", ["theo mặc định", "luôn mượt", "để như cũ"][k as usize]),
        });
    }
}
fn doi_app() {
    let Some((e, k)) = app_vua_dung() else { return };
    let bo = |s: Option<&str>| s.unwrap_or("").split(';').map(str::trim).filter(|x| !x.is_empty() && !x.eq_ignore_ascii_case(&e)).collect::<Vec<_>>().join(";");
    let them = |s: String| if s.is_empty() { e.clone() } else { format!("{s};{e}") };
    voi(|c| {
        let (mut t, mut r) = (bo(c.ini.lay("cuon-them")), bo(c.ini.lay("cuon-tru")));
        match k {
            0 => t = them(t),
            1 => r = them(r),
            _ => {}
        }
        c.ini.dat("cuon-them", &t);
        c.dat("cuon-tru", &r);
    });
}
pub fn phim(m: &MSG) -> bool {
    let h = CS.get();
    !h.is_invalid() && unsafe { IsDialogMessageW(h, m) }.as_bool()
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_COMMAND => {
            let id = w.0 & 0xffff;
            let v = if SendMessageW(o(id), BM_GETCHECK, None, None).0 == 1 { "1" } else { "0" };
            match id {
                BAT => voi(|c| c.dat("bat", v)),
                CUON => voi(|c| c.dat("cuon", v)),
                CUA_SO => voi(|c| c.dat("chuyen-cua-so", v)),
                HIEU_UNG => voi(|c| c.dat("hieu-ung-windows", v)),
                APP => doi_app(),
                DO => {
                    if let Ok(e) = std::env::current_exe() {
                        let _ = std::process::Command::new(e).arg("--do").spawn();
                    }
                }
                TAT => {
                    voi(|c| c.dat("bat", "0"));
                    thoat();
                }
                2 => { let _ = DestroyWindow(h); }
                _ => {}
            }
            lam_moi();
            LRESULT(0)
        }
        WM_ACTIVATE => {
            lam_moi();
            DefWindowProcW(h, m, w, l)
        }
        WM_CTLCOLORSTATIC => LRESULT(GetSysColorBrush(COLOR_WINDOW).0 as isize),
        WM_DPICHANGED => {
            xep(h, (w.0 & 0xffff) as u32, Some(*(l.0 as *const RECT)));
            LRESULT(0)
        }
        WM_DESTROY => {
            CS.set(HWND::default());
            // không bật gì thì không có lý do nằm lại trong máy
            if !voi(|c| c.bat()) {
                thoat();
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
