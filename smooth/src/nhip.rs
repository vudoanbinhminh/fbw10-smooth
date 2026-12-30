//! Luồng nhịp: theo dõi đổi cửa sổ, và chạy mọi hoạt ảnh theo nhịp ghép hình của Windows.
//! Không có gì động thì luồng ngủ hẳn, không đồng hồ, không vòng lặp hỏi.
use crate::cuon::{self, co_phim_bo_tro, DAU_MINH};
use crate::loi::*;
use crate::nen::{gio, hinst, lop, pid, wide};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering::*};
use std::sync::Mutex;
use std::time::Instant;
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Trạng thái do luồng chính quyết: có được chạy không, từng phần, mức gốc.
#[derive(Clone, Copy)]
pub struct Lenh {
    pub chay: bool,
    pub cuon: bool,
    pub cua_so: bool,
    pub muc: Muc,
}
static LENH: Mutex<Lenh> = Mutex::new(Lenh { chay: false, cuon: false, cua_so: false, muc: Muc::DayDu });
static LUONG: AtomicU32 = AtomicU32::new(0);
static CHO: Mutex<(i32, CachCuon, i32, i32)> = Mutex::new((0, CachCuon::Nho, 0, 0)); // (lượng lăn, cách, x, y)
static SK: AtomicIsize = AtomicIsize::new(0);
static NHAN_CUON: AtomicBool = AtomicBool::new(false);
/// Người dùng vừa bấm chuột: đang trượt thì dừng ngay, như chạm tay vào màn hình điện thoại.
static NGAT: AtomicBool = AtomicBool::new(false);
static DANG_CUON: AtomicBool = AtomicBool::new(false);
pub fn bam_chuot() {
    if DANG_CUON.load(Acquire) {
        NGAT.store(true, Release);
    }
}
/// App vừa ở phía trước (không tính Smooth), để cửa sổ cài đặt gọi tên.
pub static APP_CUOI: AtomicU32 = AtomicU32::new(0);
// số liệu cho bộ đo: khung đã vẽ, khung trễ, lượt mờ cửa sổ, lượt cuộn
pub static SO: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

const TIN_LENH: u32 = WM_APP + 1;

pub fn dat(l: Lenh) {
    if let Ok(mut x) = LENH.lock() {
        *x = l;
    }
    let t = LUONG.load(Acquire);
    if t != 0 {
        unsafe { let _ = PostThreadMessageW(t, TIN_LENH, WPARAM(0), LPARAM(0)); }
    }
}
/// Gọi từ móc chuột. Trả về false thì nấc lăn đi thẳng như thường.
pub fn them_cuon(d: i32, cach: CachCuon, p: POINT) -> bool {
    // ô không có thanh cuộn thì nấc lăn vốn được chuyển cho ô cha: để Windows làm việc đó
    if cach == CachCuon::Dong && (dong_moi_nac() == 0 || unsafe { GetWindowLongW(WindowFromPoint(p), GWL_STYLE) } as u32 & WS_VSCROLL.0 == 0) {
        return false;
    }
    let sk = SK.load(Acquire);
    if !NHAN_CUON.load(Acquire) || sk == 0 {
        return false;
    }
    let Ok(mut c) = CHO.try_lock() else { return false };
    if c.0.signum() * d.signum() < 0 {
        c.0 = 0;
    }
    *c = (c.0 + d, cach, p.x, p.y);
    drop(c);
    unsafe { SetEvent(HANDLE(sk as *mut _)) }.is_ok()
}

/// Số dòng mỗi nấc theo cài đặt chuột của người dùng. 0: đang đặt cuộn cả trang, không chia ra được.
fn dong_moi_nac() -> i32 {
    let mut n = 3u32;
    unsafe { let _ = SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, Some(&mut n as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
    if (1..=30).contains(&n) { n as i32 } else { 0 }
}

struct Phu {
    mo: Mo,
    h_cu: HWND,
    h_moi: HWND,
    khung_moi: RECT,
    /// cỡ tấm phủ
    co: (i32, i32),
    thumb: isize,
    khung: u32,
    lo: u32,
}
struct May {
    lenh: Lenh,
    dt: DieuTiet,
    lop_phu: HWND,
    truoc: HWND,
    /// cửa sổ đã từng ở phía trước, và có đang bị thu nhỏ không
    quen: Vec<(isize, bool)>,
    toan_man: bool,
    tu_muot: bool,
    xem_lai: usize,
    mo: Option<Phu>,
    cuon: Cuon,
    cach: CachCuon,
    /// quãng đường và số dòng đã đi trong lượt cuộn này, cho cách đi theo dòng
    tong: i32,
    dong: i32,
    moi_nac: i32,
    cho_cuon: HWND,
    cuon_khung: (u32, u32),
    truoc_khung: Option<Instant>,
    chu_ky: f32,
}
thread_local!(static MAY: RefCell<Option<May>> = const { RefCell::new(None) });

pub fn chay() {
    unsafe {
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        let Ok(sk) = CreateEventW(None, false, false, None) else { return };
        MAY.with(|x| {
            *x.borrow_mut() = Some(May {
                lenh: Lenh { chay: false, cuon: false, cua_so: false, muc: Muc::DayDu },
                dt: DieuTiet::default(),
                lop_phu: tao_lop_phu(),
                truoc: HWND::default(),
                quen: vec![],
                toan_man: false,
                tu_muot: false,
                xem_lai: 0,
                mo: None,
                cuon: Cuon::default(),
                cach: CachCuon::Nho,
                tong: 0,
                dong: 0,
                moi_nac: 3,
                cho_cuon: HWND::default(),
                cuon_khung: (0, 0),
                truoc_khung: None,
                chu_ky: chu_ky(),
            })
        });
        // sự kiện do Windows gửi sang (ngoài tiến trình), không chèn mã vào app nào
        let co = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let k1 = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(su_kien), 0, 0, co);
        let k2 = SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, None, Some(su_kien), 0, 0, co);
        SK.store(sk.0 as isize, Release);
        LUONG.store(GetCurrentThreadId(), Release);
        let _ = PostThreadMessageW(GetCurrentThreadId(), TIN_LENH, WPARAM(0), LPARAM(0));
        'ngoai: loop {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    break 'ngoai;
                }
                if m.hwnd.is_invalid() && m.message == TIN_LENH {
                    voi(|x| x.nhan_lenh());
                } else if m.message == WM_TIMER {
                    voi(|x| x.het_hen(m.wParam.0));
                } else {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            if voi(|x| x.mot_khung()) {
                continue;
            }
            MsgWaitForMultipleObjectsEx(Some(&[sk]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
        voi(|x| x.dung_mo());
        for k in [k1, k2] {
            let _ = UnhookWinEvent(k);
        }
    }
}
pub fn dung() {
    let t = LUONG.load(Acquire);
    if t != 0 {
        unsafe { let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0)); }
    }
}
fn voi<R: Default>(f: impl FnOnce(&mut May) -> R) -> R {
    MAY.with(|m| m.try_borrow_mut().ok().and_then(|mut m| m.as_mut().map(f)).unwrap_or_default())
}
unsafe extern "system" fn su_kien(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, _: i32, _: u32, _: u32) {
    if obj != OBJID_WINDOW.0 || h.is_invalid() {
        return;
    }
    voi(|x| match ev {
        EVENT_SYSTEM_FOREGROUND => x.doi_cua_so(h),
        EVENT_SYSTEM_MINIMIZESTART => x.nho_thu_nho(h),
        _ => {}
    });
}

fn chu_ky() -> f32 {
    unsafe {
        let d = GetDC(None);
        let hz = GetDeviceCaps(Some(d), VREFRESH);
        ReleaseDC(None, d);
        1000.0 / (if (24..=1000).contains(&hz) { hz } else { 60 }) as f32
    }
}
/// Tấm phủ trong suốt, chuột bấm xuyên qua, không nhận tiêu điểm, không có bề mặt riêng nên không tốn RAM hình.
fn tao_lop_phu() -> HWND {
    unsafe extern "system" fn p(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            _ => DefWindowProcW(h, m, w, l),
        }
    }
    unsafe {
        let c = wide("MonikaRust.Smooth.Phu");
        let wc = WNDCLASSW { lpfnWndProc: Some(p), hInstance: hinst(), lpszClassName: PCWSTR(c.as_ptr()), ..Default::default() };
        RegisterClassW(&wc);
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP;
        let h = CreateWindowExW(ex, PCWSTR(c.as_ptr()), None, WS_POPUP, 0, 0, 1, 1, None, None, Some(hinst()), None).unwrap_or_default();
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        // tấm phủ hiện và ẩn tức thì, không để Windows thêm hoạt ảnh của chính nó
        let khong = 1i32;
        let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &khong as *const _ as _, 4);
        h
    }
}
fn rect(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe { let _ = GetWindowRect(h, &mut r); }
    r
}
fn k(r: RECT) -> Khung {
    Khung { l: r.left, t: r.top, r: r.right, b: r.bottom }
}
/// Khung nhìn thấy được, không tính viền vô hình của Windows 10.
fn khung_thay(h: HWND) -> Khung {
    let mut r = RECT::default();
    if unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, 16) }.is_err() || r.right <= r.left {
        r = rect(h);
    }
    k(r)
}
fn bi_che(h: HWND) -> bool {
    let mut v = 0u32;
    unsafe { let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as _, 4); }
    v != 0
}
/// Cửa sổ app thật: hiện, không thuộc cửa sổ khác, không phải bộ phận của Windows.
fn la_app(h: HWND) -> bool {
    const VO: &[&str] = &[
        "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Progman", "WorkerW", "Windows.UI.Core.CoreWindow", "MultitaskingViewFrame",
        "XamlExplorerHostIslandWindow", "ForegroundStaging", "TaskSwitcherWnd", "NotifyIconOverflowWindow", "#32768", "#32770",
    ];
    unsafe {
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        IsWindowVisible(h).as_bool()
            && !IsIconic(h).as_bool()
            && GetWindow(h, GW_OWNER).unwrap_or_default().is_invalid()
            && ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0
            && !bi_che(h)
            && !VO.contains(&lop(h).as_str())
            && !lop(h).starts_with("MonikaRust.")
    }
}
/// Game, video, trình chiếu đang phủ kín màn hình? (Cửa sổ phóng to thường không tính.)
fn phu_kin(h: HWND) -> bool {
    unsafe {
        if h.is_invalid() || matches!(lop(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return false;
        }
        let mo = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mo, &mut mi).as_bool() {
            return false;
        }
        let vien = GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        k(rect(h)).phu(&k(mi.rcMonitor)) && !(vien && IsZoomed(h).as_bool())
    }
}

impl May {
    fn muc(&mut self) -> Muc {
        self.dt.muc(self.lenh.muc, gio())
    }
    fn duoc(&self) -> bool {
        self.lenh.chay && !self.toan_man
    }
    fn nhan_lenh(&mut self) {
        if let Ok(l) = LENH.lock() {
            self.lenh = *l;
        }
        self.chu_ky = chu_ky();
        let h = unsafe { GetForegroundWindow() };
        if !h.is_invalid() {
            if la_app(h) {
                self.truoc = h;
                self.quen_mat(h);
            }
            self.xet_moi_truong(h);
        }
    }
    /// Quyết định có gắn móc chuột không, theo app đang ở phía trước.
    fn xet_moi_truong(&mut self, h: HWND) {
        self.toan_man = phu_kin(h);
        self.tu_muot = tu_muot(&lop(h));
        let cuon_duoc = self.duoc() && self.lenh.cuon && self.lenh.muc != Muc::Tat;
        NHAN_CUON.store(cuon_duoc, Release);
        cuon::dat(cuon_duoc && !self.tu_muot);
        if !self.duoc() {
            self.cuon.huy();
            self.dung_mo();
        }
    }
    /// Game thường lên phía trước trước rồi mới phủ kín màn hình: ngó lại đúng một lần sau đó.
    fn hen_xem_lai(&mut self) {
        unsafe {
            if self.xem_lai != 0 {
                let _ = KillTimer(None, self.xem_lai);
            }
            self.xem_lai = SetTimer(None, 0, 1500, None);
        }
    }
    fn het_hen(&mut self, id: usize) {
        if id == self.xem_lai && id != 0 {
            unsafe { let _ = KillTimer(None, id); }
            self.xem_lai = 0;
            self.xet_moi_truong(unsafe { GetForegroundWindow() });
        }
    }
    fn quen_mat(&mut self, h: HWND) -> Option<bool> {
        let v = h.0 as isize;
        let cu = self.quen.iter().position(|x| x.0 == v).map(|i| self.quen.remove(i).1);
        if self.quen.len() >= 64 {
            self.quen.remove(0);
        }
        self.quen.push((v, false));
        cu
    }
    fn nho_thu_nho(&mut self, h: HWND) {
        let v = h.0 as isize;
        if let Some(x) = self.quen.iter_mut().find(|x| x.0 == v) {
            x.1 = true;
        }
    }
    fn doi_cua_so(&mut self, h: HWND) {
        self.xet_moi_truong(h);
        self.hen_xem_lai();
        if !la_app(h) {
            return;
        }
        APP_CUOI.store(pid(h), Release);
        let cu = std::mem::replace(&mut self.truoc, h);
        let quen = self.quen_mat(h);
        // cửa sổ mới mở hoặc vừa bung từ taskbar: Windows đã có hoạt ảnh riêng, không chồng thêm
        if quen != Some(false) || cu == h || !self.duoc() || !self.lenh.cua_so {
            return;
        }
        let ms = self.muc().ms(MS_MO);
        if ms > 0 && la_app(cu) {
            self.mo_dan(cu, h, ms);
        }
    }
    /// Cửa sổ mới đã ở phía trước và nhận thao tác ngay. Tấm phủ chỉ giữ hình cửa sổ cũ rồi cho mờ đi,
    /// nên mắt thấy một nhịp chuyển êm mà không phải chờ.
    fn mo_dan(&mut self, cu: HWND, moi: HWND, ms: u32) {
        // quay lại đúng cửa sổ đang mờ dở: đi tiếp từ chỗ đang thấy, không bắt đầu lại
        let mo = match &self.mo {
            Some(p) if p.h_cu == moi && p.h_moi == cu => p.mo.quay_lai(ms),
            _ => Mo::moi(ms),
        };
        self.dung_mo();
        let (a, b) = (khung_thay(cu), khung_thay(moi));
        let Some(g) = a.giao(&b) else { return };
        if g.w() < 80 || g.h() < 80 {
            return;
        }
        unsafe {
            let Ok(t) = DwmRegisterThumbnail(self.lop_phu, cu) else { return };
            let Ok(sz) = DwmQueryThumbnailSourceSize(t) else {
                let _ = DwmUnregisterThumbnail(t);
                return;
            };
            // hình nguồn có thể tính cả viền vô hình hoặc không: so kích thước để biết gốc toạ độ
            let r = rect(cu);
            let goc = if (sz.cx - (r.right - r.left)).abs() <= (sz.cx - a.w()).abs() { (r.left, r.top) } else { (a.l, a.t) };
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT { left: 0, top: 0, right: g.w(), bottom: g.h() },
                rcSource: RECT { left: g.l - goc.0, top: g.t - goc.1, right: g.r - goc.0, bottom: g.b - goc.1 },
                opacity: (mo.dam() * 255.0) as u8,
                fVisible: true.into(),
                fSourceClientAreaOnly: false.into(),
            };
            if DwmUpdateThumbnailProperties(t, &p).is_err() {
                let _ = DwmUnregisterThumbnail(t);
                return;
            }
            // đặt ngay trên cửa sổ mới, dưới mọi thứ đang nằm trên nó (taskbar, cửa sổ luôn nổi)
            let tren = GetWindow(moi, GW_HWNDPREV).ok().filter(|x| !x.is_invalid() && *x != self.lop_phu).unwrap_or(HWND_TOP);
            let _ = SetWindowPos(self.lop_phu, Some(tren), g.l, g.t, g.w(), g.h(), SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER);
            self.mo = Some(Phu { mo, h_cu: cu, h_moi: moi, khung_moi: rect(moi), co: (g.w(), g.h()), thumb: t, khung: 0, lo: 0 });
            SO[2].fetch_add(1, Relaxed);
        }
    }
    fn dung_mo(&mut self) {
        if let Some(m) = self.mo.take() {
            unsafe {
                let _ = ShowWindow(self.lop_phu, SW_HIDE);
                let _ = DwmUnregisterThumbnail(m.thumb);
            }
            self.dt.sau(m.khung, m.lo, gio());
        }
    }
    /// Một khung hình. Trả về false khi không còn gì động.
    fn mot_khung(&mut self) -> bool {
        self.nhan_cuon();
        if self.cuon.xong() {
            DANG_CUON.store(false, Release);
        }
        if self.mo.is_none() && self.cuon.xong() {
            self.truoc_khung = None;
            return false;
        }
        let dt = self.truoc_khung.map(|t| t.elapsed().as_secs_f32() * 1000.0);
        self.truoc_khung = Some(Instant::now());
        let tre = dt.is_some_and(|d| d > self.chu_ky * 1.6);
        let nhip = nan_nhip(dt.unwrap_or(self.chu_ky), self.chu_ky);
        SO[0].fetch_add(1, Relaxed);
        SO[1].fetch_add(tre as u64, Relaxed);
        if !self.cuon.xong() {
            self.khung_cuon(nhip, tre);
        }
        if let Some(m) = self.mo.as_mut() {
            m.khung += 1;
            m.lo += tre as u32;
            m.mo.buoc(nhip);
            if m.mo.xong() || rect(m.h_moi) != m.khung_moi {
                self.dung_mo();
            } else {
                // hình cũ lùi nhẹ về giữa: Windows tự thu phóng, mình chỉ đưa khung đích
                let (w, h) = m.co;
                let (x, y) = ((w as f32 * (1.0 - m.mo.co()) / 2.0) as i32, (h as f32 * (1.0 - m.mo.co()) / 2.0) as i32);
                let p = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_OPACITY | DWM_TNP_RECTDESTINATION,
                    opacity: (m.mo.dam() * 255.0) as u8,
                    rcDestination: RECT { left: x, top: y, right: w - x, bottom: h - y },
                    ..Default::default()
                };
                unsafe { let _ = DwmUpdateThumbnailProperties(m.thumb, &p); }
            }
        }
        self.cho_nhip();
        true
    }
    fn nhan_cuon(&mut self) {
        let Ok(mut c) = CHO.lock() else { return };
        if c.0 == 0 {
            return;
        }
        let (d, cach, x, y) = std::mem::replace(&mut *c, (0, CachCuon::Nho, 0, 0));
        drop(c);
        if self.cuon.xong() || self.tong.signum() * d.signum() < 0 {
            self.tong = 0;
            self.dong = 0;
        }
        if self.cuon.xong() {
            self.cuon_khung = (0, 0);
            self.moi_nac = dong_moi_nac();
            self.cho_cuon = unsafe { WindowFromPoint(POINT { x, y }) };
            SO[3].fetch_add(1, Relaxed);
        }
        self.cuon.them(d);
        NGAT.store(false, Release);
        DANG_CUON.store(true, Release);
        self.cach = cach;
    }
    fn khung_cuon(&mut self, dt: f32, tre: bool) {
        // chuột đã sang ô khác hoặc vừa giữ Ctrl: dừng ngay, nếu không sẽ cuộn nhầm chỗ hoặc thành phóng to
        let mut p = POINT::default();
        let khac = unsafe { GetCursorPos(&mut p).is_ok() && WindowFromPoint(p) != self.cho_cuon };
        if khac || co_phim_bo_tro() || NGAT.swap(false, AcqRel) {
            self.cuon.huy();
            return;
        }
        // máy bận thì chia ít bước hơn và dứt sớm, chứ không quay về nhảy cả nấc giữa chừng
        let (tau, hat) = if self.muc() == Muc::DayDu { (TAU_CUON, 8) } else { (TAU_CUON / 2.0, 24) };
        let d = self.cuon.buoc(dt, tau, hat);
        self.tong += d;
        if self.cach == CachCuon::Dong {
            let toi = so_dong(self.tong, self.moi_nac);
            let lenh = if toi < self.dong { SB_LINEDOWN } else { SB_LINEUP };
            for _ in 0..(toi - self.dong).abs() {
                unsafe { let _ = PostMessageW(Some(self.cho_cuon), WM_VSCROLL, WPARAM(lenh.0 as usize), LPARAM(0)); }
            }
            self.dong = toi;
        } else if d != 0 {
            gui_cuon(d, DAU_MINH);
        }
        self.cuon_khung.0 += 1;
        self.cuon_khung.1 += tre as u32;
        if self.cuon.xong() {
            self.dt.sau(self.cuon_khung.0, self.cuon_khung.1, gio());
        }
    }
    /// Ngủ tới nhịp ghép hình kế tiếp. Chỗ nào DwmFlush không thật sự chờ thì ngủ bằng đồng hồ.
    fn cho_nhip(&self) {
        let t = Instant::now();
        let ok = unsafe { DwmFlush() }.is_ok();
        let da = t.elapsed().as_secs_f32() * 1000.0;
        if !ok || da < 0.3 {
            let con = (self.chu_ky - self.truoc_khung.map_or(0.0, |t| t.elapsed().as_secs_f32() * 1000.0)).max(1.0);
            ngu(con);
        }
    }
}
/// Ngủ chính xác bằng đồng hồ độ phân giải cao (Windows 10 1803+), không đụng tới độ phân giải đồng hồ cả máy.
pub fn ngu(ms: f32) {
    thread_local!(static T: Option<HANDLE> = unsafe {
        CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).ok()
    });
    T.with(|t| unsafe {
        let han = -((ms * 10_000.0) as i64);
        match t {
            Some(t) if SetWaitableTimer(*t, &han, 0, None, None, false).is_ok() => {
                WaitForSingleObject(*t, 100);
            }
            _ => std::thread::sleep(std::time::Duration::from_secs_f32(ms / 1000.0)),
        }
    })
}
pub fn gui_cuon(d: i32, dau: usize) {
    let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { mouseData: d as u32, dwFlags: MOUSEEVENTF_WHEEL, dwExtraInfo: dau, ..Default::default() } } };
    unsafe { SendInput(&[i], std::mem::size_of::<INPUT>() as i32) };
}
