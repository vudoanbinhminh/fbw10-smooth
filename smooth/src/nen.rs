//! Lớp nền nhỏ để Smooth chạy được một mình. Quy ước (thư mục cài đặt, tên cửa sổ, chuỗi lệnh, tham số)
//! khớp với nền chung của bộ Monika Rust, nên đặt vào bộ là nói chuyện được ngay.
use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const ID: &str = "smooth";
const DAU: usize = 0x4D4F_4E4B; // "MONK", dấu chung của cả bộ

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn hinst() -> HINSTANCE {
    unsafe { GetModuleHandleW(None).map(|h| HINSTANCE(h.0)).unwrap_or_default() }
}
pub fn gio() -> u64 {
    unsafe { GetTickCount64() }
}
pub fn thu_muc() -> PathBuf {
    if let Some(d) = std::env::var_os("MONIKA_DIR") {
        return d.into();
    }
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("MonikaRust")
}
/// Ghi kiểu "đủ hoặc không": ghi tệp tạm rồi đổi tên đè lên.
pub fn ghi_chac(p: &Path, d: &[u8]) -> bool {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tam = p.with_extension(format!("tam{}", std::process::id()));
    if std::fs::write(&tam, d).is_err() {
        return false;
    }
    let (a, b) = (wide(&tam.to_string_lossy()), wide(&p.to_string_lossy()));
    let ok = unsafe { MoveFileExW(PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr()), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) }.is_ok();
    if !ok {
        let _ = std::fs::remove_file(&tam);
    }
    ok
}

/// Tệp `khoá=giá trị`. Dòng lạ được giữ nguyên.
#[derive(Clone, Default)]
pub struct Ini(Vec<(String, String)>);
impl Ini {
    pub fn doc(ten: &str) -> Ini {
        let s = std::fs::read(thu_muc().join(format!("{ten}.ini"))).unwrap_or_default();
        let s = String::from_utf8_lossy(&s).into_owned();
        Ini(s.trim_start_matches('\u{feff}')
            .lines()
            .map(|l| match l.split_once('=') {
                Some((k, v)) if !l.trim_start().starts_with('#') => (k.trim().into(), v.trim().into()),
                _ => (String::new(), l.into()),
            })
            .collect())
    }
    pub fn lay(&self, k: &str) -> Option<&str> {
        self.0.iter().find(|(a, _)| a == k).map(|x| x.1.as_str())
    }
    pub fn bat(&self, k: &str, mac_dinh: bool) -> bool {
        match self.lay(k) {
            Some("1") => true,
            Some("0") => false,
            _ => mac_dinh,
        }
    }
    pub fn dat(&mut self, k: &str, v: &str) {
        match self.0.iter_mut().find(|(a, _)| a == k) {
            Some(e) => e.1 = v.into(),
            None => self.0.push((k.into(), v.into())),
        }
    }
    pub fn luu(&self, ten: &str) -> bool {
        let s: String = self.0.iter().map(|(k, v)| if k.is_empty() { format!("{v}\r\n") } else { format!("{k}={v}\r\n") }).collect();
        ghi_chac(&thu_muc().join(format!("{ten}.ini")), s.as_bytes())
    }
}

pub fn ghi_nhat_ky(s: &str) {
    let d = thu_muc().join("nhat-ky");
    let _ = std::fs::create_dir_all(&d);
    let p = d.join("smooth.log");
    if std::fs::metadata(&p).map(|m| m.len() > 256 * 1024).unwrap_or(false) {
        let _ = std::fs::rename(&p, d.join("smooth.cu.log"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let t = unsafe { GetLocalTime() };
        let _ = writeln!(f, "{:04}-{:02}-{:02} {:02}:{:02}:{:02} [{}] {s}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, std::process::id());
    }
}
#[macro_export]
macro_rules! nk { ($($a:tt)*) => { $crate::nen::ghi_nhat_ky(&format!($($a)*)) }; }

pub fn lop(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
pub fn pid(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
pub fn ten_exe(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return String::new();
        }
        String::from_utf16_lossy(&b[..n as usize]).rsplit('\\').next().unwrap_or("").to_string()
    }
}

/// Khoá "chỉ chạy một bản". Giữ suốt đời tiến trình.
pub fn mot_ban() -> Option<HANDLE> {
    unsafe {
        let n = wide(&format!("Local\\MonikaRust.{ID}"));
        let h = CreateMutexW(None, true, PCWSTR(n.as_ptr())).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(h);
            return None;
        }
        Some(h)
    }
}

// ---- liên lạc: cửa sổ ẩn lớp MonikaRust.<id>, chuỗi "lệnh|tham số" qua WM_COPYDATA ----
type Nghe = Box<dyn FnMut(&str, &str) -> isize>;
thread_local!(static NGHE: RefCell<Option<Nghe>> = const { RefCell::new(None) });

fn lop_ipc() -> Vec<u16> {
    wide(&format!("MonikaRust.{ID}"))
}
pub fn tim_ban_dang_chay() -> Option<HWND> {
    let c = lop_ipc();
    unsafe { FindWindowExW(Some(HWND_MESSAGE), None, PCWSTR(c.as_ptr()), None) }.ok().filter(|h| !h.is_invalid())
}
pub fn gui(lenh: &str, tham_so: &str) -> Option<isize> {
    let h = tim_ban_dang_chay()?;
    let s = format!("{lenh}|{tham_so}");
    let d = COPYDATASTRUCT { dwData: DAU, cbData: s.len() as u32, lpData: s.as_ptr() as *mut _ };
    let mut r = 0usize;
    unsafe {
        let _ = AllowSetForegroundWindow(pid(h));
        let ok = SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as isize), SMTO_ABORTIFHUNG, 3000, Some(&mut r));
        (ok.0 != 0).then_some(r as isize)
    }
}
pub fn lang_nghe(f: impl FnMut(&str, &str) -> isize + 'static) -> Option<HWND> {
    NGHE.with(|h| *h.borrow_mut() = Some(Box::new(f)));
    let c = lop_ipc();
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(proc_ipc), hInstance: hinst(), lpszClassName: PCWSTR(c.as_ptr()), ..Default::default() };
        RegisterClassW(&wc);
        CreateWindowExW(WINDOW_EX_STYLE(0), PCWSTR(c.as_ptr()), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hinst()), None).ok()
    }
}
unsafe extern "system" fn proc_ipc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m != WM_COPYDATA {
        return DefWindowProcW(h, m, w, l);
    }
    let d = &*(l.0 as *const COPYDATASTRUCT);
    if d.dwData != DAU || d.lpData.is_null() || d.cbData > 65536 {
        return LRESULT(0);
    }
    let s = String::from_utf8_lossy(std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize)).into_owned();
    let (c, a) = s.split_once('|').unwrap_or((&s, ""));
    let Some(mut f) = NGHE.with(|x| x.borrow_mut().take()) else { return LRESULT(0) };
    let r = f(c, a);
    NGHE.with(|x| {
        x.borrow_mut().get_or_insert(f);
    });
    LRESULT(r)
}

// ---- tiến trình canh ----
/// Cùng exe chạy với `--canh <pid>`, ngủ hẳn cho tới khi tiến trình chính tắt.
pub fn bat_canh() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    std::process::Command::new(exe).args(["--canh", &std::process::id().to_string()]).spawn().is_ok()
}
/// Chờ `pid` tắt. Cứ 10 giây ngó một lần xem nó có treo không: treo 3 lần liền thì tắt hẳn.
pub fn canh(pid: u32) {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) else { return };
        let mut lo = 0;
        while WaitForSingleObject(h, 10_000) == WAIT_TIMEOUT {
            let song = match tim_ban_dang_chay() {
                None => true,
                Some(w) => SendMessageTimeoutW(w, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 2500, None).0 != 0,
            };
            lo = if song { 0 } else { lo + 1 };
            if lo >= 3 {
                nk!("tiến trình chính treo, tắt để trả lại Windows");
                let _ = TerminateProcess(h, 3);
                WaitForSingleObject(h, 3000);
                break;
            }
        }
        let _ = CloseHandle(h);
    }
}
