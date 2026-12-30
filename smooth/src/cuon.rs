//! Móc chuột cho cuộn mượt. Chạy trên luồng riêng, việc trong móc chỉ là xem rồi chuyển đi.
//! Khi không cần (app phía trước tự cuộn mượt, game toàn màn hình, tiết kiệm pin...) thì gỡ hẳn móc,
//! lúc đó Smooth không nằm trên đường đi của chuột nữa.
use crate::loi::{cach_cuon, co_trong, CachCuon, NAC};
use crate::nen::{lop, pid, ten_exe};
use crate::nhip;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::sync::Mutex;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Dấu trên bước cuộn do Smooth gửi, để móc không tự bắt lại.
pub const DAU_MINH: usize = 0x4D53_4D54;
/// Dấu của bộ đo: coi như người dùng lăn thật.
pub const DAU_DO: usize = 0x4D53_4D44;

static LUONG: AtomicU32 = AtomicU32::new(0);
static MUON: AtomicBool = AtomicBool::new(false);
pub static DANG_MOC: AtomicBool = AtomicBool::new(false);
/// (app thêm vào, app bỏ ra)
static DS: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
static DS_DOI: AtomicBool = AtomicBool::new(false);

pub fn dat_ds(them: &str, tru: &str) {
    if let Ok(mut d) = DS.lock() {
        *d = (them.into(), tru.into());
    }
    DS_DOI.store(true, Release);
}
/// Gọi từ luồng nào cũng được. Chỉ gửi tin khi trạng thái thật sự đổi.
pub fn dat(on: bool) {
    if MUON.swap(on, AcqRel) != on {
        let t = LUONG.load(Acquire);
        if t != 0 {
            unsafe { let _ = PostThreadMessageW(t, WM_APP, WPARAM(0), LPARAM(0)); }
        }
    }
}

pub fn chay() {
    unsafe {
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE); // tạo hàng đợi tin nhắn trước khi khoe mã luồng
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        LUONG.store(GetCurrentThreadId(), Release);
        let mut h: Option<HHOOK> = None;
        loop {
            let on = MUON.load(Acquire);
            if on && h.is_none() {
                h = SetWindowsHookExW(WH_MOUSE_LL, Some(moc), Some(crate::nen::hinst()), 0).ok();
                if h.is_none() {
                    crate::nk!("không gắn được móc chuột, cuộn giữ như cũ");
                }
            } else if !on {
                if let Some(x) = h.take() {
                    let _ = UnhookWindowsHookEx(x);
                }
            }
            DANG_MOC.store(h.is_some(), Release);
            if GetMessageW(&mut m, None, 0, 0).0 <= 0 {
                break;
            }
        }
        if let Some(x) = h {
            let _ = UnhookWindowsHookEx(x);
        }
    }
}

unsafe extern "system" fn moc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    // rê chuột đi thẳng, không làm gì thêm
    if code == HC_ACTION as i32 && w.0 as u32 == WM_MOUSEWHEEL {
        let e = &*(l.0 as *const MSLLHOOKSTRUCT);
        let d = (e.mouseData >> 16) as i16 as i32;
        let gia = e.flags & (LLMHF_INJECTED | LLMHF_LOWER_IL_INJECTED) != 0;
        if e.dwExtraInfo != DAU_MINH && (!gia || e.dwExtraInfo == DAU_DO) && nen_muot(d, e.pt) {
            if let Some(c) = nhan(e.pt) {
                if nhip::them_cuon(d, c, e.pt) {
                    return LRESULT(1);
                }
            }
        }
    }
    if matches!(w.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        nhip::bam_chuot();
    }
    CallNextHookEx(None, code, w, l)
}
fn dang_nhan(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0 as i32) < 0 }
}
pub fn co_phim_bo_tro() -> bool {
    [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(dang_nhan)
}
fn nen_muot(d: i32, _: POINT) -> bool {
    // Bàn di chuột và chuột độ phân giải cao đã gửi bước nhỏ sẵn. Ctrl, Shift + lăn là lệnh khác (phóng to...).
    d != 0 && d % NAC == 0 && !co_phim_bo_tro()
}

#[derive(Clone, Copy)]
struct Nho {
    h: isize,
    pid: u32,
    cach: Option<CachCuon>,
}
thread_local!(static NHO: RefCell<Vec<Nho>> = const { RefCell::new(Vec::new()) });

/// Ô dưới con trỏ có nên cuộn mượt không. Kết quả được nhớ lại nên lần sau chỉ là một phép tra.
fn nhan(p: POINT) -> Option<CachCuon> {
    let h = unsafe { WindowFromPoint(p) };
    if h.is_invalid() {
        return None;
    }
    let pd = pid(h);
    NHO.with(|n| {
        let mut n = n.borrow_mut();
        if DS_DOI.swap(false, AcqRel) || n.len() > 64 {
            n.clear();
        }
        if let Some(x) = n.iter().find(|x| x.h == h.0 as isize && x.pid == pd) {
            return x.cach;
        }
        let cach = xet(h, pd);
        n.push(Nho { h: h.0 as isize, pid: pd, cach });
        cach
    })
}
fn xet(h: HWND, pd: u32) -> Option<CachCuon> {
    let exe = ten_exe(pd);
    let (them, tru) = DS.lock().map(|d| d.clone()).unwrap_or_default();
    if co_trong(&tru, &exe) || !gui_duoc_vao(pd) {
        return None;
    }
    let l = lop(h);
    match cach_cuon(&l) {
        // danh sách kiểu biểu tượng không cuộn theo dòng
        CachCuon::Dong if l.contains("SysListView32") && unsafe { GetWindowLongW(h, GWL_STYLE) } & 3 != 1 => None,
        CachCuon::DeYen => co_trong(&them, &exe).then_some(CachCuon::Nho),
        c => Some(c),
    }
}
/// Windows chặn ngầm việc gửi thao tác vào app chạy quyền quản trị, không báo lỗi. Nuốt nấc lăn ở đó là
/// mất luôn cú cuộn, nên phải biết trước để cho đi thẳng. Không hỏi được thì coi như không gửi được.
fn gui_duoc_vao(pd: u32) -> bool {
    fn nang(p: HANDLE) -> Option<bool> {
        unsafe {
            let mut t = HANDLE::default();
            OpenProcessToken(p, TOKEN_QUERY, &mut t).ok()?;
            let mut e = TOKEN_ELEVATION::default();
            let mut n = 0;
            let r = GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as _), 4, &mut n);
            let _ = CloseHandle(t);
            r.ok()?;
            Some(e.TokenIsElevated != 0)
        }
    }
    unsafe {
        if nang(GetCurrentProcess()) == Some(true) {
            return true;
        }
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pd) else { return false };
        let r = nang(h);
        let _ = CloseHandle(h);
        r == Some(false)
    }
}
