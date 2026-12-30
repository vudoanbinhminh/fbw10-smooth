//! Hiệu ứng có sẵn của Windows. Nhiều máy bị các công cụ "tối ưu" tắt mất; ở đây chỉ bật lại phần đang tắt.
//!
//! Chỉ bật cho phiên đăng nhập này: không truyền SPIF_UPDATEINIFILE nên registry không đổi, khởi động lại máy
//! là Windows tự về như cũ. Giá trị cũ được ghi ra sổ trước khi đổi, để tắt app hoặc app hỏng cũng trả lại được.
use crate::nen::{ghi_chac, thu_muc};
use crate::nk;
use std::ffi::c_void;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq)]
enum Kieu {
    /// giá trị nằm ngay trong pvParam
    Pv,
    /// giá trị nằm trong uiParam
    Ui,
    /// cấu trúc ANIMATIONINFO
    Cua,
}
pub struct Muc {
    doc: u32,
    ghi: u32,
    kieu: Kieu,
}
const fn m(_ten: &'static str, doc: u32, ghi: u32, kieu: Kieu) -> Muc {
    Muc { doc, ghi, kieu }
}
/// Mã lấy từ tài liệu SystemParametersInfo của Microsoft.
pub const DS: &[Muc] = &[
    m("Cho phép hiệu ứng giao diện", 0x103E, 0x103F, Kieu::Pv),
    m("Thu nhỏ, phóng to cửa sổ", 0x48, 0x49, Kieu::Cua),
    m("Chuyển động bên trong app", 0x1042, 0x1043, Kieu::Pv),
    m("Menu hiện dần", 0x1002, 0x1003, Kieu::Pv),
    m("Mục menu mờ đi sau khi bấm", 0x1014, 0x1015, Kieu::Pv),
    m("Chú thích hiện dần", 0x1016, 0x1017, Kieu::Pv),
    m("Danh sách xổ xuống trượt ra", 0x1004, 0x1005, Kieu::Pv),
    m("Danh sách cuộn êm", 0x1006, 0x1007, Kieu::Pv),
    m("Hiện nội dung khi kéo cửa sổ", 0x26, 0x25, Kieu::Ui),
];
/// Mục cho biết người dùng muốn giảm chuyển động (Cài đặt > Dễ truy cập > Hiện hoạt ảnh).
const TRONG_APP: u32 = 0x1043;
/// Công tắc chung của mọi hiệu ứng giao diện.
const CHUNG: u32 = 0x103F;

pub fn doc(x: &Muc) -> Option<bool> {
    unsafe {
        let mut v = 0i32;
        let mut a = ANIMATIONINFO { cbSize: 8, iMinAnimate: 0 };
        let (p, n): (*mut c_void, u32) = if x.kieu == Kieu::Cua { (&mut a as *mut _ as _, 8) } else { (&mut v as *mut _ as _, 0) };
        SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(x.doc), n, Some(p), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?;
        Some(if x.kieu == Kieu::Cua { a.iMinAnimate != 0 } else { v != 0 })
    }
}
fn ghi(x: &Muc, on: bool) -> bool {
    unsafe {
        let mut a = ANIMATIONINFO { cbSize: 8, iMinAnimate: on as i32 };
        let (u, p): (u32, Option<*mut c_void>) = match x.kieu {
            Kieu::Pv => (0, Some(on as usize as *mut c_void)),
            Kieu::Ui => (on as u32, None),
            Kieu::Cua => (8, Some(&mut a as *mut _ as _)),
        };
        SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(x.ghi), u, p, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok()
    }
}
/// Báo các app đọc lại cài đặt. Gửi rồi đi tiếp, không chờ app nào trả lời.
fn bao() {
    unsafe {
        let _ = SendNotifyMessageW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(TRONG_APP as usize), LPARAM(0));
    }
}
fn so() -> std::path::PathBuf {
    thu_muc().join("hoan-tac").join("smooth-phien.txt")
}
pub fn dang_giu() -> bool {
    so().exists()
}
/// Dấu của phiên đăng nhập hiện tại: số phiên + lúc máy khởi động. Sổ của phiên khác thì Windows đã tự
/// trả về giá trị trong registry rồi, đụng vào chỉ có hại.
fn phien() -> (i64, i64) {
    use windows::Win32::Security::*;
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let khoi_dong = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) - (crate::nen::gio() / 1000) as i64;
    unsafe {
        let mut t = HANDLE::default();
        let mut st = TOKEN_STATISTICS::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_ok() {
            let mut n = 0;
            let _ = GetTokenInformation(t, TokenStatistics, Some(&mut st as *mut _ as _), std::mem::size_of_val(&st) as u32, &mut n);
            let _ = CloseHandle(t);
        }
        (((st.AuthenticationId.HighPart as i64) << 32) | st.AuthenticationId.LowPart as i64, khoi_dong)
    }
}
fn cung_phien(dong: &str) -> bool {
    let (id, luc) = phien();
    let mut f = dong.split(' ').map(|x| x.parse::<i64>().unwrap_or(-1));
    // giờ máy có thể bị chỉnh vài phút giữa chừng
    f.next() == Some(id) && f.next().is_some_and(|x| (x - luc).abs() < 600)
}
/// Bật những mục đang tắt. Trả về số mục vừa bật.
pub fn bat() -> usize {
    tra_lai(); // sổ cũ còn sót thì khép lại trước
    let (id, luc) = phien();
    let mut s = format!("{id} {luc}\n");
    let (mut n, mut khoa) = (0, false);
    // Công tắc chung đứng đầu: khi nó tắt, các mục sau đều đọc ra là tắt dù thật ra đang bật,
    // nên phải mở nó xong mới đọc mục kế tiếp.
    for x in DS {
        if doc(x) != Some(false) {
            continue;
        }
        if khoa && x.kieu == Kieu::Pv {
            continue;
        }
        s += &format!("{:x}\n", x.ghi);
        if !ghi_chac(&so(), s.as_bytes()) {
            nk!("không ghi được sổ hoàn tác, dừng bật hiệu ứng");
            break;
        }
        // đọc lại mới tính: có máy (máy ảo của GitHub chẳng hạn) nhận lệnh mà không đổi
        let duoc = ghi(x, true) && doc(x) == Some(true);
        n += duoc as usize;
        // Công tắc chung không mở được thì mọi mục kiểu này đều đọc ra là tắt, không biết giá trị thật: đừng đụng.
        khoa |= !duoc && x.ghi == CHUNG;
    }
    if n > 0 {
        bao();
    }
    nk!("bật lại {n} hiệu ứng Windows đang tắt");
    n
}
/// Tắt lại đúng những mục mình đã bật. Trả về số mục không trả lại được.
pub fn tra_lai() -> usize {
    let Ok(s) = std::fs::read_to_string(so()) else { return 0 };
    let mut dong = s.lines();
    let mut hong = 0;
    if dong.next().is_some_and(cung_phien) {
        // thả ngược thứ tự: công tắc chung phải đóng sau cùng
        for l in dong.rev() {
            let Some(x) = DS.iter().find(|x| format!("{:x}", x.ghi) == l) else { continue };
            if doc(x) == Some(true) && !ghi(x, false) {
                hong += 1;
            }
        }
        bao();
    }
    if hong == 0 {
        let _ = std::fs::remove_file(so());
    }
    hong
}
/// Người dùng (hoặc app khác) đang muốn không có chuyển động?
pub fn nguoi_dung_tat() -> bool {
    DS.iter().find(|x| x.ghi == TRONG_APP).and_then(doc) == Some(false)
}
