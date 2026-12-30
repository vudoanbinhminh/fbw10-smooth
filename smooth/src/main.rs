//! Smooth: chuyển động mượt cho Windows, một phần của Monika Rust - For better Win10 (FBW10).
//! Không chèn mã vào app khác, không sửa registry, không cần quyền quản trị.
#![windows_subsystem = "windows"]
#![allow(clippy::missing_safety_doc)]

#[allow(dead_code)]
mod loi;
#[cfg(windows)]
mod bang;
#[cfg(windows)]
mod cuon;
#[cfg(windows)]
mod do_dac;
#[cfg(windows)]
mod hieu_ung;
#[cfg(windows)]
mod nen;
#[cfg(windows)]
mod nhip;

#[cfg(not(windows))]
fn main() {
    eprintln!("Smooth chỉ chạy trên Windows.");
}

#[cfg(windows)]
fn main() {
    std::process::exit(may::main());
}

#[cfg(windows)]
pub mod may {
    use crate::loi::Muc;
    use crate::nen::{self, Ini, ID};
    use crate::{bang, cuon, do_dac, hieu_ung, nhip, nk};
    use std::cell::RefCell;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Power::*;
    use windows::Win32::System::RemoteDesktop::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// {e00958c0-c213-4ace-ac77-fecced2eeea5}: báo khi chế độ tiết kiệm pin bật, tắt
    const GUID_POWER_SAVING_STATUS: windows::core::GUID = windows::core::GUID::from_u128(0xe00958c0_c213_4ace_ac77_fecced2eeea5);

    pub fn main() -> i32 {
        std::panic::set_hook(Box::new(|i| nk!("HỎNG: {i}")));
        let a: Vec<String> = std::env::args().skip(1).collect();
        match a.first().map(String::as_str) {
            // lúc đăng nhập: người dùng đã tự tắt Smooth thì để yên
            Some("--tu-chay") if !Ini::doc(ID).bat("bat", true) => 0,
            Some("--bat") | Some("--tu-chay") => {
                if nen::gui("bat", "").is_some() {
                    return 0;
                }
                let mut i = Ini::doc(ID);
                i.dat("bat", "1");
                i.luu(ID);
                chay(false)
            }
            Some("--tat") => tat(),
            Some("--trang-thai") => trang_thai(),
            Some("--canh") => {
                if let Some(p) = a.get(1).and_then(|p| p.parse().ok()) {
                    nen::canh(p);
                }
                // chỉ dọn khi không còn bản nào đang chạy (người dùng có thể đã mở lại ngay)
                if nen::tim_ban_dang_chay().is_none() && hieu_ung::dang_giu() {
                    nk!("tiến trình chính mất đột ngột, trả lại hiệu ứng Windows");
                    hieu_ung::tra_lai();
                }
                0
            }
            Some("--do") => do_dac::chay(a.get(1).map(String::as_str)),
            Some("--thu-hong") if a.get(1).map(String::as_str) == Some("treo-va-chet") => {
                // dùng khi kiểm thử: bật hiệu ứng rồi chết ngang, tiến trình canh phải dọn được
                hieu_ung::bat();
                nen::bat_canh();
                unsafe { let _ = TerminateProcess(GetCurrentProcess(), 9); }
                9
            }
            _ => {
                if nen::gui("hien", "").is_some() {
                    return 0;
                }
                chay(true)
            }
        }
    }
    fn trang_thai() -> i32 {
        if nen::gui("ping", "") == Some(1) {
            return nen::gui("dang-bat", "").unwrap_or(2) as i32;
        }
        // đáng ra phải chạy mà không thấy, hoặc còn sót hiệu ứng chưa trả
        if hieu_ung::dang_giu() || Ini::doc(ID).bat("bat", false) { 2 } else { 0 }
    }
    /// Tắt hẳn và trả lại Windows. Chạy được cả khi bản đang chạy bị treo; gọi nhiều lần vẫn an toàn.
    fn tat() -> i32 {
        let mut i = Ini::doc(ID);
        i.dat("bat", "0");
        i.luu(ID);
        if let Some(h) = nen::tim_ban_dang_chay() {
            let p = nen::pid(h);
            let hp = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, p) }.ok();
            nen::gui("thoat", "");
            if let Some(hp) = hp {
                unsafe {
                    if WaitForSingleObject(hp, 3000) == WAIT_TIMEOUT {
                        let _ = TerminateProcess(hp, 3);
                        WaitForSingleObject(hp, 2000);
                    }
                    let _ = CloseHandle(hp);
                }
            }
        }
        (hieu_ung::tra_lai() != 0) as i32
    }

    /// Người điều phối, sống trên luồng chính.
    pub struct Chu {
        pub ini: Ini,
        /// bộ đo hoặc người khác nhờ nghỉ một lúc
        pub tam_nghi: bool,
        pub tiet_kiem_pin: bool,
        pub da_bat_hieu_ung: bool,
        pub so_hieu_ung: usize,
        /// người dùng tự tắt hoạt ảnh trong Cài đặt khi Smooth đang chạy
        pub nguoi_dung_tat: bool,
        /// hoạt ảnh trong app đã thật sự bật được, nên nếu sau đó thấy tắt thì là do người dùng
        pub bat_duoc: bool,
        pub da_canh: bool,
    }
    thread_local!(pub static CHU: RefCell<Option<Chu>> = const { RefCell::new(None) });
    pub fn voi<R: Default>(f: impl FnOnce(&mut Chu) -> R) -> R {
        CHU.with(|c| c.try_borrow_mut().ok().and_then(|mut c| c.as_mut().map(f)).unwrap_or_default())
    }
    impl Chu {
        pub fn bat(&self) -> bool {
            self.ini.bat("bat", false)
        }
        fn muc() -> Muc {
            Muc::doc(Ini::doc("chung").lay("chuyen-dong"))
        }
        /// Lý do đang nghỉ, để nói cho người dùng.
        pub fn ly_do(&self) -> Option<&'static str> {
            if !self.bat() {
                Some("Smooth đang tắt. Windows đang chạy đúng như cũ.")
            } else if unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0 {
                Some("Đang nghỉ vì máy được điều khiển từ xa.")
            } else if Self::muc() == Muc::Tat {
                Some("Đang nghỉ vì chuyển động của cả bộ Monika Rust đang tắt.")
            } else if self.nguoi_dung_tat {
                Some("Đang nghỉ vì bạn vừa tắt hoạt ảnh trong Cài đặt Windows.")
            } else if self.tiet_kiem_pin {
                Some("Đang nghỉ vì máy ở chế độ tiết kiệm pin.")
            } else if self.tam_nghi {
                Some("Đang nghỉ trong lúc đo.")
            } else {
                None
            }
        }
        /// Đưa mọi thứ về đúng với cài đặt và tình trạng máy. Gọi bao nhiêu lần cũng được.
        pub fn ap(&mut self) {
            let tu_xa = unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0;
            // Hiệu ứng của Windows không tốn thêm gì khi đứng yên nên tiết kiệm pin vẫn để.
            let muon = self.bat() && self.ini.bat("hieu-ung-windows", true) && Self::muc() != Muc::Tat && !tu_xa;
            if muon && !self.da_bat_hieu_ung {
                self.so_hieu_ung = hieu_ung::bat();
                self.bat_duoc = !hieu_ung::nguoi_dung_tat();
                self.da_bat_hieu_ung = true;
                self.nguoi_dung_tat = false;
            } else if !muon && self.da_bat_hieu_ung {
                hieu_ung::tra_lai();
                self.da_bat_hieu_ung = false;
                self.so_hieu_ung = 0;
                self.nguoi_dung_tat = false;
            }
            if self.bat() && !self.da_canh {
                self.da_canh = nen::bat_canh();
            }
            cuon::dat_ds(self.ini.lay("cuon-them").unwrap_or(""), self.ini.lay("cuon-tru").unwrap_or(""));
            nhip::dat(nhip::Lenh {
                chay: self.ly_do().is_none(),
                cuon: self.ini.bat("cuon", true),
                cua_so: self.ini.bat("chuyen-cua-so", true),
                muc: Self::muc(),
            });
        }
        pub fn dat(&mut self, k: &str, v: &str) {
            self.ini.dat(k, v);
            self.ini.luu(ID);
            self.ap();
        }
    }

    /// Cửa sổ ẩn cấp cao nhất (không phải loại chỉ nhận tin) để nghe Windows báo đổi cài đặt, pin, phiên.
    unsafe extern "system" fn proc_an(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            WM_SETTINGCHANGE => {
                voi(|c| {
                    let tat = c.da_bat_hieu_ung && c.bat_duoc && hieu_ung::nguoi_dung_tat();
                    if tat != c.nguoi_dung_tat {
                        c.nguoi_dung_tat = tat;
                        c.ap();
                    }
                });
            }
            WM_POWERBROADCAST if w.0 as u32 == PBT_POWERSETTINGCHANGE && l.0 != 0 => {
                let s = &*(l.0 as *const POWERBROADCAST_SETTING);
                if s.PowerSetting == GUID_POWER_SAVING_STATUS {
                    let on = s.Data[0] != 0;
                    voi(|c| {
                        c.tiet_kiem_pin = on;
                        c.ap();
                    });
                }
            }
            WM_WTSSESSION_CHANGE | WM_DISPLAYCHANGE => voi(|c| c.ap()),
            WM_ENDSESSION if w.0 != 0 => {
                hieu_ung::tra_lai();
            }
            _ => return DefWindowProcW(h, m, w, l),
        }
        bang::lam_moi();
        LRESULT(1)
    }

    fn chay(hien: bool) -> i32 {
        let Some(_khoa) = nen::mot_ban() else {
            nen::gui(if hien { "hien" } else { "bat" }, "");
            return 0;
        };
        unsafe {
            let mut st = SYSTEM_POWER_STATUS::default();
            let _ = GetSystemPowerStatus(&mut st);
            CHU.with(|c| {
                *c.borrow_mut() = Some(Chu {
                    ini: Ini::doc(ID),
                    tam_nghi: false,
                    tiet_kiem_pin: st.SystemStatusFlag == 1,
                    da_bat_hieu_ung: false,
                    so_hieu_ung: 0,
                    nguoi_dung_tat: false,
                    bat_duoc: false,
                    da_canh: false,
                })
            });
            let t1 = std::thread::Builder::new().name("moc".into()).stack_size(128 * 1024).spawn(cuon::chay).ok();
            let t2 = std::thread::Builder::new().name("nhip".into()).stack_size(256 * 1024).spawn(nhip::chay).ok();
            let c = w!("MonikaRust.Smooth.An");
            let wc = WNDCLASSW { lpfnWndProc: Some(proc_an), hInstance: nen::hinst(), lpszClassName: PCWSTR(c.as_ptr()), ..Default::default() };
            RegisterClassW(&wc);
            let an = CreateWindowExW(WS_EX_TOOLWINDOW, c, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(nen::hinst()), None).unwrap_or_default();
            let _ = RegisterPowerSettingNotification(HANDLE(an.0), &GUID_POWER_SAVING_STATUS, DEVICE_NOTIFY_WINDOW_HANDLE);
            let _ = WTSRegisterSessionNotification(an, NOTIFY_FOR_THIS_SESSION);
            nen::lang_nghe(lenh);
            voi(|c| c.ap());
            if hien {
                bang::mo();
            }
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                if !bang::phim(&m) {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            hieu_ung::tra_lai();
            cuon::dat(false);
            nhip::dung();
            if let Some(t) = t2 {
                let _ = t.join();
            }
            drop(t1);
            nk!("thoát sạch");
        }
        0
    }
    pub fn thoat() {
        unsafe { PostQuitMessage(0) };
    }
    fn lenh(c: &str, a: &str) -> isize {
        use std::sync::atomic::Ordering::*;
        match c {
            "ping" => 1,
            "bat" => {
                voi(|c| c.dat("bat", if a == "0" { "0" } else { "1" }));
                bang::lam_moi();
                1
            }
            "dang-bat" => voi(|c| c.bat() as isize),
            "hien" => {
                bang::mo();
                1
            }
            "thoat" => {
                thoat();
                1
            }
            "cai-dat-doi" => {
                voi(|c| {
                    c.ini = Ini::doc(ID);
                    c.ap();
                });
                bang::lam_moi();
                1
            }
            // dành cho bộ đo
            "tam-nghi" => {
                voi(|c| {
                    c.tam_nghi = a == "1";
                    c.ap();
                });
                1
            }
            "dem" => a.parse::<usize>().ok().and_then(|i| nhip::SO.get(i)).map_or(-1, |x| x.load(Relaxed) as isize),
            "moc" => cuon::DANG_MOC.load(Acquire) as isize,
            "so-hieu-ung" => voi(|c| c.so_hieu_ung as isize),
            _ => 0,
        }
    }
}
