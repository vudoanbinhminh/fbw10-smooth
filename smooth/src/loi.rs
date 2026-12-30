//! Phần tính toán thuần, không đụng Windows, để `cargo test` chạy được ở mọi máy.

/// Thời lượng (ms) dùng chung cho cả bộ Monika Rust: 90 / 150 / 220.
pub const MS_MO: u32 = 150;
/// Hằng số thời gian của cuộn: sau 3 lần khoảng này là đi được 95% quãng đường.
pub const TAU_CUON: f32 = 45.0;
/// Một nấc lăn chuột theo quy ước của Windows.
pub const NAC: i32 = 120;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Muc {
    DayDu,
    /// Chỉ còn mờ rất ngắn, cuộn dứt nhanh gấp đôi.
    Gon,
    Tat,
}
impl Muc {
    pub fn doc(s: Option<&str>) -> Muc {
        match s {
            Some("gon") => Muc::Gon,
            Some("tat") => Muc::Tat,
            _ => Muc::DayDu,
        }
    }
    fn so(self) -> u8 {
        self as u8
    }
    fn tu(n: u8) -> Muc {
        [Muc::DayDu, Muc::Gon, Muc::Tat][n.min(2) as usize]
    }
    pub fn ms(self, day_du: u32) -> u32 {
        match self {
            Muc::DayDu => day_du,
            Muc::Gon => day_du.min(80) / 2,
            Muc::Tat => 0,
        }
    }
}

/// Vào nhanh, dừng êm.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Cuộn mượt: gom các nấc lăn rồi chia ra từng khung hình. Quãng đường tổng luôn đúng bằng
/// số nấc người dùng đã lăn; khung đầu tiên đi xa nhất nên không có cảm giác chờ.
#[derive(Default, Debug)]
pub struct Cuon {
    con: i32,
}
impl Cuon {
    pub fn them(&mut self, d: i32) {
        // đổi chiều: bỏ phần dở của chiều cũ, đi ngay theo chiều mới
        if self.con.signum() * d.signum() < 0 {
            self.con = 0;
        }
        self.con = self.con.saturating_add(d).clamp(-NAC * 60, NAC * 60);
    }
    pub fn xong(&self) -> bool {
        self.con == 0
    }
    pub fn huy(&mut self) {
        self.con = 0;
    }
    /// Lượng cuộn của khung này. `hat` là bước nhỏ nhất gửi đi.
    pub fn buoc(&mut self, dt_ms: f32, tau: f32, hat: i32) -> i32 {
        let (n, hat) = (self.con.abs(), hat.max(1));
        if n == 0 {
            return 0;
        }
        let muon = n as f32 * (1.0 - (-dt_ms.max(1.0) / tau.max(1.0)).exp());
        let mut d = ((muon / hat as f32).round() as i32).max(1) * hat;
        if n - d < hat {
            d = n;
        }
        let d = d * self.con.signum();
        self.con -= d;
        d
    }
}

/// Bộ điều tiết: rớt khung thì tự hạ một mức, nghỉ một phút rồi mới thử lại mức cũ.
#[derive(Default, Debug)]
pub struct DieuTiet {
    ha: u8,
    loi: u8,
    het: u64,
}
pub const NGHI_MS: u64 = 60_000;
impl DieuTiet {
    /// Gọi sau mỗi hoạt ảnh: `lo` là số khung tới trễ trong `khung` khung.
    pub fn sau(&mut self, khung: u32, lo: u32, gio: u64) {
        if khung < 4 {
            return;
        }
        if lo * 2 >= khung {
            self.loi += 1;
            if self.loi >= 2 {
                self.loi = 0;
                self.ha = (self.ha + 1).min(2);
                self.het = gio + NGHI_MS;
            }
        } else {
            self.loi = 0;
        }
    }
    pub fn muc(&mut self, goc: Muc, gio: u64) -> Muc {
        if self.ha > 0 && gio >= self.het {
            self.ha -= 1;
            self.het = gio + NGHI_MS;
        }
        Muc::tu(goc.so() + self.ha)
    }
}

/// Cách đối xử với chỗ đang được cuộn, suy từ lớp cửa sổ.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CachCuon {
    /// Để yên: app tự cuộn mượt, hoặc chia nhỏ ra chỉ làm hỏng thêm.
    DeYen,
    /// App đi được theo bước lăn nhỏ: chia nấc thành nhiều bước.
    Nho,
    /// Ô gom đủ một nấc mới nhảy, nhưng đi được từng dòng: chia nấc thành từng dòng.
    Dong,
}
/// Đổi quãng đường cuộn thành số dòng đã phải đi. Dòng đầu tiên đi ngay từ khung đầu.
pub fn so_dong(tong: i32, dong_moi_nac: i32) -> i32 {
    let n = (tong.abs() * dong_moi_nac + NAC - 1) / NAC;
    n * tong.signum()
}
/// App tự cuộn mượt sẵn: khi app này ở phía trước thì gỡ hẳn móc chuột.
pub fn tu_muot(lop: &str) -> bool {
    lop.starts_with("Chrome_") || lop.starts_with("Mozilla") || lop == "ApplicationFrameWindow" || lop == "Windows.UI.Core.CoreWindow"
}
/// `lop` là lớp của ô ngay dưới con trỏ. Xếp loại theo kết quả thử trên Windows Server 2022 (kiem/):
/// - Edit (Notepad), danh sách, cây: gom đủ nấc mới nhảy, phải đi theo dòng.
/// - DirectUIHWND (File Explorer): gom đủ nấc mới nhảy và không có lệnh đi từng dòng, đành để yên.
/// - RichEdit: đã tự trượt. WPF (HwndWrapper): chỉ xem dấu của bước lăn, chia nhỏ sẽ cuộn quá đà.
/// - Office, Scintilla: chưa thử được, xếp vào nhóm bước nhỏ vì chúng nhận bàn di chuột theo cách này.
pub fn cach_cuon(lop: &str) -> CachCuon {
    // ô trong app .NET mang tên kiểu WindowsForms10.EDIT.app.0...
    let net = lop.strip_prefix("WindowsForms10.").and_then(|x| x.split('.').next());
    let goc = net.unwrap_or(lop);
    let co = |ds: &[&str]| ds.iter().any(|x| x.eq_ignore_ascii_case(goc));
    if co(&["Edit", "ListBox", "ComboLBox", "SysListView32", "SysTreeView32"]) {
        CachCuon::Dong
    } else if co(&["Scintilla", "_WwG", "EXCEL7", "mdiClass", "paneClassDC", "Internet Explorer_Server"]) || net.is_some_and(|x| x == "Window") {
        CachCuon::Nho
    } else {
        CachCuon::DeYen
    }
}

/// Danh sách `a.exe;b.exe` trong tệp cài đặt.
pub fn co_trong(ds: &str, exe: &str) -> bool {
    ds.split(';').any(|x| x.trim().eq_ignore_ascii_case(exe))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Khung {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}
impl Khung {
    pub fn w(&self) -> i32 {
        self.r - self.l
    }
    pub fn h(&self) -> i32 {
        self.b - self.t
    }
    pub fn giao(&self, o: &Khung) -> Option<Khung> {
        let k = Khung { l: self.l.max(o.l), t: self.t.max(o.t), r: self.r.min(o.r), b: self.b.min(o.b) };
        (k.w() > 0 && k.h() > 0).then_some(k)
    }
    pub fn phu(&self, o: &Khung) -> bool {
        self.l <= o.l && self.t <= o.t && self.r >= o.r && self.b >= o.b
    }
}

/// Phân vị theo thứ tự (0..=100) của dãy đã sắp.
pub fn phan_vi(v: &[f64], p: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v[((v.len() - 1) as f64 * p / 100.0).round() as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chay(c: &mut Cuon, dt: f32, tau: f32, hat: i32) -> Vec<i32> {
        let mut v = vec![];
        while !c.xong() {
            v.push(c.buoc(dt, tau, hat));
            assert!(v.len() < 2000, "cuộn không dừng");
        }
        v
    }
    #[test]
    fn cuon_du_quang_duong_o_moi_toc_do_man_hinh() {
        for hz in [30.0, 60.0, 75.0, 120.0, 144.0, 240.0] {
            for hat in [1, 8, 12, 40, 120] {
                for nac in [-7, -1, 1, 3, 20] {
                    let mut c = Cuon::default();
                    c.them(nac * NAC);
                    let v = chay(&mut c, 1000.0 / hz, TAU_CUON, hat);
                    assert_eq!(v.iter().sum::<i32>(), nac * NAC);
                    assert!(v.iter().all(|d| d.signum() == nac.signum()));
                }
            }
        }
    }
    #[test]
    fn khung_dau_di_xa_nhat_va_xong_nhanh() {
        let mut c = Cuon::default();
        c.them(NAC);
        let v = chay(&mut c, 16.7, TAU_CUON, 8);
        assert_eq!(v.iter().max(), v.first());
        assert!(v[0] >= NAC / 4, "khung đầu phải thấy ngay: {v:?}");
        assert!(v.len() <= 11, "một nấc phải xong trong khoảng 180 ms: {v:?}");
    }
    #[test]
    fn lan_don_dap_thi_cong_don_doi_chieu_thi_bo_phan_cu() {
        let mut c = Cuon::default();
        c.them(NAC);
        let a = c.buoc(16.0, TAU_CUON, 8);
        c.them(NAC);
        assert_eq!(a + chay(&mut c, 16.0, TAU_CUON, 8).iter().sum::<i32>(), 2 * NAC);
        c.them(5 * NAC);
        c.them(-NAC);
        assert_eq!(chay(&mut c, 16.0, TAU_CUON, 8).iter().sum::<i32>(), -NAC);
    }
    #[test]
    fn dieu_tiet_ha_muc_roi_thu_lai() {
        let mut d = DieuTiet::default();
        d.sau(10, 4, 0);
        d.sau(10, 4, 0);
        d.sau(10, 5, 0);
        assert_eq!(d.muc(Muc::DayDu, 1), Muc::DayDu, "trễ một lần chưa hạ");
        d.sau(10, 5, 0);
        assert_eq!(d.muc(Muc::DayDu, 1), Muc::Gon);
        d.sau(10, 9, 2);
        d.sau(10, 9, 2);
        assert_eq!(d.muc(Muc::DayDu, 3), Muc::Tat);
        assert_eq!(d.muc(Muc::DayDu, 2 + NGHI_MS), Muc::Gon);
        assert_eq!(d.muc(Muc::DayDu, 2 + 2 * NGHI_MS), Muc::DayDu);
        assert_eq!(d.muc(Muc::Tat, 0), Muc::Tat);
    }
    #[test]
    fn di_theo_dong_du_so_dong_va_dong_dau_di_ngay() {
        for moi_nac in [1, 3, 5, 10] {
            let mut c = Cuon::default();
            c.them(-2 * NAC);
            let (mut tong, mut da, mut khung) = (0, 0, 0);
            while !c.xong() {
                tong += c.buoc(16.7, TAU_CUON, 8);
                let d = so_dong(tong, moi_nac);
                assert!(khung > 0 || d != 0, "dòng đầu phải đi ở khung đầu");
                assert!(d <= da, "không được lùi lại");
                da = d;
                khung += 1;
            }
            assert_eq!(da, -2 * moi_nac);
        }
    }
    #[test]
    fn phan_loai_lop() {
        assert_eq!(cach_cuon("Edit"), CachCuon::Dong);
        assert_eq!(cach_cuon("RICHEDIT50W"), CachCuon::DeYen);
        assert_eq!(cach_cuon("DirectUIHWND"), CachCuon::DeYen);
        assert_eq!(cach_cuon("WindowsForms10.EDIT.app.0.141b42a_r8_ad1"), CachCuon::Dong);
        assert_eq!(cach_cuon("WindowsForms10.Window.8.app.0.8d6b6_r9_ad1"), CachCuon::Nho);
        assert_eq!(cach_cuon("HwndWrapper[App;;1]"), CachCuon::DeYen, "WPF chỉ xem dấu, sẽ cuộn quá đà");
        assert_eq!(cach_cuon("Chrome_RenderWidgetHostHWND"), CachCuon::DeYen);
        assert!(tu_muot("Chrome_WidgetWin_1") && !tu_muot("Notepad"));
        assert!(co_trong("a.exe; B.EXE", "b.exe") && !co_trong("", "b.exe"));
    }
    #[test]
    fn khung_giao_va_phan_vi() {
        let a = Khung { l: 0, t: 0, r: 100, b: 100 };
        let b = Khung { l: 50, t: 60, r: 200, b: 200 };
        assert_eq!(a.giao(&b), Some(Khung { l: 50, t: 60, r: 100, b: 100 }));
        assert_eq!(a.giao(&Khung { l: 100, ..b }), None);
        assert!(a.phu(&Khung { l: 1, t: 1, r: 9, b: 9 }) && !a.phu(&b));
        assert_eq!(phan_vi(&[1.0, 2.0, 3.0], 50.0), 2.0);
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
    }
}
