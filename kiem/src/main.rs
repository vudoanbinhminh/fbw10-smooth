//! Dùng: kiem.exe <MonikaSmooth.exe> <thư mục ghi kết quả>. Thoát với số mục hỏng.
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() {
    std::process::exit(w::main());
}
#[cfg(windows)]
mod w {
    use std::ffi::c_void;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::{Duration, Instant};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    use windows::Win32::System::LibraryLoader::*;
    use windows::Win32::System::Registry::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::Controls::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    // ---- cài đặt hiệu ứng ----
    const DS: &[(&str, u32, u32)] = &[
        ("giao diện", 0x103E, 0x103F), ("thu nhỏ", 0x48, 0x49), ("trong app", 0x1042, 0x1043), ("menu", 0x1002, 0x1003),
        ("chọn mờ", 0x1014, 0x1015), ("chú thích", 0x1016, 0x1017), ("combo", 0x1004, 0x1005), ("danh sách", 0x1006, 0x1007), ("kéo", 0x26, 0x25),
    ];
    fn doc() -> Vec<bool> {
        DS.iter().map(|&(_, g, _)| unsafe {
            let mut v = 0i32;
            let mut a = ANIMATIONINFO { cbSize: 8, iMinAnimate: 0 };
            let p: *mut c_void = if g == 0x48 { &mut a as *mut _ as _ } else { &mut v as *mut _ as _ };
            let _ = SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(g), 8, Some(p), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
            (if g == 0x48 { a.iMinAnimate } else { v }) != 0
        }).collect()
    }
    fn dat(i: usize, on: bool, bao: bool) {
        unsafe {
            let s = DS[i].2;
            let mut a = ANIMATIONINFO { cbSize: 8, iMinAnimate: on as i32 };
            let (u, p): (u32, *mut c_void) = match s { 0x49 => (8, &mut a as *mut _ as _), 0x25 => (on as u32, std::ptr::null_mut()), _ => (0, on as usize as _) };
            let _ = SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(s), u, Some(p), if bao { SPIF_SENDCHANGE } else { SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0) });
        }
    }
    fn reg() -> Vec<Vec<u8>> {
        [("Control Panel\\Desktop", "UserPreferencesMask"), ("Control Panel\\Desktop\\WindowMetrics", "MinAnimate"), ("Control Panel\\Desktop", "DragFullWindows")].iter().map(|(k, n)| unsafe {
            let (k, n) = (wide(k), wide(n));
            let mut b = vec![0u8; 256];
            let mut l = 256u32;
            if RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_ANY, None, Some(b.as_mut_ptr() as _), Some(&mut l)).is_ok() { b.truncate(l as usize) } else { b.clear() }
            b
        }).collect()
    }
    // ---- nói chuyện với Smooth ----
    fn ipc() -> Option<HWND> {
        unsafe { FindWindowExW(Some(HWND_MESSAGE), None, w!("MonikaRust.smooth"), None) }.ok().filter(|h| !h.is_invalid())
    }
    fn gui(s: &str) -> Option<isize> {
        let d = COPYDATASTRUCT { dwData: 0x4D4F_4E4B, cbData: s.len() as u32, lpData: s.as_ptr() as _ };
        let mut r = 0;
        let ok = unsafe { SendMessageTimeoutW(ipc()?, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as isize), SMTO_ABORTIFHUNG, 3000, Some(&mut r)) };
        (ok.0 != 0).then_some(r as isize)
    }
    fn cho(ms: u64, mut f: impl FnMut() -> bool) -> bool {
        let t = Instant::now();
        loop {
            bom(10);
            if f() {
                return true;
            }
            if t.elapsed() > Duration::from_millis(ms) {
                return false;
            }
        }
    }
    fn bom(ms: u64) {
        let t = Instant::now();
        unsafe {
            loop {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                let e = t.elapsed().as_millis() as u64;
                if e >= ms {
                    return;
                }
                MsgWaitForMultipleObjectsEx(None, (ms - e) as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }
    unsafe extern "system" fn proc(h: HWND, m: u32, a: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_ERASEBKGND {
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let b = CreateSolidBrush(COLORREF(GetWindowLongPtrW(h, GWLP_USERDATA) as u32));
            FillRect(HDC(a.0 as _), &r, b);
            let _ = DeleteObject(b.into());
            return LRESULT(1);
        }
        DefWindowProcW(h, m, a, l)
    }
    fn cua(ten: &str, mau: u32, r: (i32, i32, i32, i32), kieu: WINDOW_STYLE) -> HWND {
        unsafe {
            let hi = HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0);
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: w!("Kiem.Cua"), ..Default::default() };
            RegisterClassW(&wc);
            let t = wide(ten);
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Kiem.Cua"), PCWSTR(t.as_ptr()), kieu, r.0, r.1, r.2, r.3, None, None, Some(hi), None).unwrap_or_default();
            SetWindowLongPtrW(h, GWLP_USERDATA, mau as isize);
            let _ = ShowWindow(h, SW_SHOW);
            let _ = InvalidateRect(Some(h), None, true);
            h
        }
    }
    fn truoc(h: HWND) {
        unsafe {
            let _ = SetForegroundWindow(h);
            if GetForegroundWindow() != h {
                // Windows chỉ cho đổi cửa sổ khi vừa có thao tác: giả một phím vô hại rồi thử lại
                let mut i = [INPUT { r#type: INPUT_KEYBOARD, ..Default::default() }; 2];
                i[0].Anonymous.ki = KEYBDINPUT { wVk: VK_F24, ..Default::default() };
                i[1].Anonymous.ki = KEYBDINPUT { wVk: VK_F24, dwFlags: KEYEVENTF_KEYUP, ..Default::default() };
                SendInput(&i, std::mem::size_of::<INPUT>() as i32);
                bom(20);
                let _ = SetForegroundWindow(h);
            }
        }
    }
    fn lan(d: i32, dau: usize) {
        let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { mouseData: d as u32, dwFlags: MOUSEEVENTF_WHEEL, dwExtraInfo: dau, ..Default::default() } } };
        unsafe { SendInput(&[i], std::mem::size_of::<INPUT>() as i32) };
    }
    /// Chụp một vùng màn hình ra BMP.
    fn chup(p: &Path, x: i32, y: i32, rw: i32, rh: i32) {
        unsafe {
            let d = GetDC(None);
            let m = CreateCompatibleDC(Some(d));
            let b = CreateCompatibleBitmap(d, rw, rh);
            let cu = SelectObject(m, b.into());
            let _ = BitBlt(m, 0, 0, rw, rh, Some(d), x, y, SRCCOPY);
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: rw, biHeight: -rh, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut px = vec![0u8; (rw * rh * 4) as usize];
            GetDIBits(m, b, 0, rh as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
            SelectObject(m, cu);
            let _ = DeleteObject(b.into());
            let _ = DeleteDC(m);
            ReleaseDC(None, d);
            let mut f = b"BM".to_vec();
            f.extend((54 + px.len() as u32).to_le_bytes());
            f.extend([0; 4]);
            f.extend(54u32.to_le_bytes());
            f.extend(std::slice::from_raw_parts(&bi.bmiHeader as *const _ as *const u8, 40));
            f.extend(px);
            let _ = std::fs::write(p, f);
        }
    }

    struct Kiem {
        exe: PathBuf,
        hong: i32,
        nk: String,
    }
    impl Kiem {
        fn ghi(&mut self, s: String) {
            println!("{s}");
            self.nk += &s;
            self.nk += "\r\n";
        }
        fn xem(&mut self, ten: &str, ok: bool, ct: String) {
            self.hong += !ok as i32;
            self.ghi(format!("{} {ten}{}", if ok { "ĐẠT " } else { "HỎNG" }, if ct.is_empty() { ct } else { format!(" ({ct})") }));
        }
        fn chay(&self, a: &[&str]) -> i32 {
            Command::new(&self.exe).args(a).status().ok().and_then(|s| s.code()).unwrap_or(-99)
        }
        fn bat(&self) -> bool {
            let _ = Command::new(&self.exe).arg("--bat").spawn();
            let ok = cho(5000, || gui("dang-bat|") == Some(1));
            bom(300);
            ok
        }
    }

    pub fn main() -> i32 {
        let a: Vec<String> = std::env::args().collect();
        let ra = PathBuf::from(&a[2]);
        let _ = std::fs::create_dir_all(&ra);
        std::env::set_var("MONIKA_DIR", ra.join("cai-dat"));
        let mut k = Kiem { exe: PathBuf::from(&a[1]), hong: 0, nk: String::new() };
        let dau = doc();
        let r0 = reg();
        k.ghi(format!("Hiệu ứng ban đầu: {dau:?}"));

        // máy này có cho đổi hiệu ứng không?
        unsafe {
            let d = GetDC(None);
            let bit = GetDeviceCaps(Some(d), BITSPIXEL);
            ReleaseDC(None, d);
            k.ghi(format!("Từ xa: {}, {bit} bit màu, CPU chậm: {}", GetSystemMetrics(SM_REMOTESESSION), GetSystemMetrics(SM_SLOWMACHINE)));
            for co in [0u32, 2, 3] {
                let r = SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(0x103F), 0, Some(1 as *mut c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(co));
                let r2 = SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(0x1043), 0, Some(1 as *mut c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(co));
                k.ghi(format!("  đặt giao diện + trong app, cờ {co}: {r:?} {r2:?} -> {:?}, registry {:02x?}", doc(), reg()[0]));
            }
            dat(0, dau[0], false);
            dat(2, dau[2], false);
            let mut m = r0[0].clone();
            if !m.is_empty() {
                let (a, b) = (wide("Control Panel\\Desktop"), wide("UserPreferencesMask"));
                let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr()), REG_BINARY.0, Some(m.as_mut_ptr() as _), m.len() as u32);
            }
        }
        dat(0, true, false);
        let khoa = !doc()[0];
        if !dau[0] {
            dat(0, false, false);
        }
        if khoa {
            k.ghi("Máy này khoá nhóm hiệu ứng giao diện (máy ảo không có card hình): chỉ kiểm được 2 mục còn lại".into());
        }
        // ---- trả lại Windows ----
        for i in [1, 2, 3, 5] {
            dat(i, false, false);
        }
        let tat = doc();
        let ma = k.chay(&["--trang-thai"]);
        k.xem("chưa bật thì trạng thái là tắt", ma == 0, format!("mã {ma}"));
        let ok = k.bat();
        let now = doc();
        k.xem("bật: mọi hiệu ứng Windows đang tắt được mở", ok && now.iter().enumerate().all(|(i, x)| *x || (khoa && i != 1 && i != 8)), format!("{now:?}"));
        let ma = k.chay(&["--trang-thai"]);
        k.xem("trạng thái là đang bật", ma == 1, format!("mã {ma}"));
        k.xem("registry không bị đổi lúc đang bật", reg() == r0, String::new());
        let ma = k.chay(&["--tat"]);
        let now = doc();
        k.xem("tắt: hiệu ứng về đúng như trước", ma == 0 && now == tat, format!("mã {ma}, {now:?}"));
        let ma = k.chay(&["--tat"]);
        k.xem("tắt lần nữa vẫn an toàn", ma == 0 && doc() == tat && ipc().is_none(), format!("mã {ma}"));

        let ma = k.chay(&["--tu-chay"]);
        k.xem("đã tắt thì lần đăng nhập sau không tự chạy", ma == 0 && ipc().is_none(), format!("mã {ma}"));

        k.bat();
        let p = ipc().map(|h| unsafe { let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); p }).unwrap_or(0);
        let t = Instant::now();
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, p) {
                let _ = TerminateProcess(h, 9);
                let _ = CloseHandle(h);
            }
        }
        let ok = cho(6000, || doc() == tat);
        k.xem("bị tắt ngang: tiến trình canh trả lại Windows", ok, format!("sau {} ms", t.elapsed().as_millis()));
        let ma = k.chay(&["--trang-thai"]);
        k.xem("sau khi hỏng, trạng thái báo có lỗi", ma == 2, format!("mã {ma}"));
        let _ = Command::new(&k.exe).args(["--thu-hong", "treo-va-chet"]).status();
        let ok = cho(6000, || doc() == tat);
        k.xem("chết ngay sau khi vừa bật hiệu ứng: vẫn trả lại", ok, String::new());

        // ---- tự nhường ----
        let ok = k.bat();
        let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let r = (sw / 8, sh / 8, sw * 3 / 4, sh * 3 / 4);
        let do_ = cua("Đỏ", 0x0000FF, r, WS_OVERLAPPEDWINDOW);
        truoc(do_);
        let m = cho(3000, || gui("moc|") == Some(1));
        k.xem("app thường ở phía trước: có móc chuột", ok && m, String::new());
        if !khoa {
        dat(2, false, true);
        let m = cho(3000, || gui("moc|") == Some(0));
        k.xem("người dùng tắt hoạt ảnh trong Windows: tự nghỉ", m, String::new());
        dat(2, true, true);
        let m = cho(3000, || gui("moc|") == Some(1));
        k.xem("người dùng bật lại: tự chạy tiếp", m, String::new());
        }
        let kin = cua("Kín", 0x404040, (0, 0, sw, sh), WS_POPUP);
        truoc(kin);
        let m = cho(3000, || gui("moc|") == Some(0));
        k.xem("app phủ kín màn hình (game, video): gỡ móc chuột", m, String::new());
        unsafe { let _ = DestroyWindow(kin); }

        // ---- hiểu bước cuộn nhỏ ----
        truoc(do_);
        bom(300);
        gui("tam-nghi|1");
        unsafe {
            let ic = INITCOMMONCONTROLSEX { dwSize: 8, dwICC: ICC_LISTVIEW_CLASSES | ICC_TREEVIEW_CLASSES };
            let _ = InitCommonControlsEx(&ic);
            let _ = LoadLibraryW(w!("msftedit.dll"));
        }
        let _ = &do_;
        for lop in ["EDIT", "RICHEDIT50W", "SysListView32", "SysTreeView32", "LISTBOX"] {
            o_cuon(&mut k, do_, lop);
        }
        app_that(&mut k, &ra);
        gui("tam-nghi|0");

        // ---- chuyển êm giữa hai cửa sổ: nhìn điểm ảnh thật trên màn hình ----
        let xanh = cua("Xanh", 0xFF0000, (r.0 + 30, r.1 + 30, r.2, r.3), WS_OVERLAPPEDWINDOW);
        for h in [xanh, do_, xanh, do_] {
            truoc(h);
            bom(500);
        }
        let (x, y) = (sw / 2, sh / 2);
        for (ten, che) in [("nghỉ", "1"), ("chạy", "0")] {
            gui(&format!("tam-nghi|{che}"));
            bom(200);
            let mut giua = 0;
            let mut dai = 0.0f64;
            let mut chop = 0;
            let mut mau = vec![];
            for i in 0..8 {
                let h = if i % 2 == 0 { xanh } else { do_ };
                let dc = unsafe { GetDC(None) };
                let t = Instant::now();
                truoc(h);
                let mut v: Vec<(f64, u32)> = vec![];
                while t.elapsed() < Duration::from_millis(350) {
                    let c = unsafe { GetPixel(dc, x, y) }.0;
                    if v.last().map(|x| x.1) != Some(c) {
                        v.push((t.elapsed().as_secs_f64() * 1000.0, c));
                    }
                    bom(1);
                }
                unsafe { ReleaseDC(None, dc) };
                let tron: Vec<_> = v.iter().filter(|(_, c)| c & 0xFF > 12 && c & 0xFF < 243 && (c >> 16) & 0xFF > 12).collect();
                giua += tron.len();
                // lỗi hay gặp: cửa sổ mới lộ ra nguyên vẹn một khung rồi tấm phủ mới tới
                let moi = if i % 2 == 0 { 0xFF0000 } else { 0x0000FF };
                chop += (v.iter().position(|x| x.1 == moi) < v.iter().position(|x| x.1 != 0xFF0000 && x.1 != 0x0000FF) && !tron.is_empty()) as i32;
                if let Some(x) = tron.last() {
                    dai = dai.max(x.0);
                }
                if i == 0 || i == 3 {
                    mau.push(v.iter().map(|(t, c)| format!("{t:.0}ms đỏ{} xanh{}", c & 0xFF, (c >> 16) & 0xFF)).collect::<Vec<_>>().join(", "));
                }
            }
            k.ghi(format!("  Smooth {ten}: màu giữa màn hình khi đổi cửa sổ: {}", mau.join(" | ")));
            if che == "1" {
                k.xem("lúc nghỉ thì đổi cửa sổ nhảy thẳng", giua == 0, format!("{giua} màu trung gian"));
            } else {
                k.xem("lúc chạy thì đổi cửa sổ có chuyển êm", giua >= 8 && chop == 0, format!("{giua} màu trung gian trong 8 lần, dài nhất {dai:.0} ms, chớp hình mới rồi mới mờ: {chop} lần"));
            }
        }
        // chụp giữa chừng một lần chuyển
        truoc(xanh);
        bom(500);
        truoc(do_);
        bom(35);
        chup(&ra.join("giua-luc-chuyen.bmp"), 0, 0, sw, sh);
        bom(400);
        chup(&ra.join("sau-khi-chuyen.bmp"), 0, 0, sw, sh);
        unsafe {
            let _ = DestroyWindow(xanh);
            let _ = DestroyWindow(do_);
        }

        // ---- cửa sổ cài đặt ----
        let _ = Command::new(&k.exe).status();
        bom(800);
        unsafe {
            if let Ok(h) = FindWindowW(w!("MonikaRust.Smooth.Bang"), None) {
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 60, 60, 0, 0, SWP_NOSIZE);
                bom(500);
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                chup(&ra.join("cua-so-cai-dat.bmp"), r.left, r.top, r.right - r.left, r.bottom - r.top);
                k.xem("mở lại file thì hiện cửa sổ cài đặt", true, String::new());
                chu_vua(&mut k, h);
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                bom(300);
                let on = gui("ping|") == Some(1);
                k.xem("đóng cửa sổ thì Smooth vẫn chạy", on, String::new());
            } else {
                k.xem("mở lại file thì hiện cửa sổ cài đặt", false, String::new());
            }
        }
        let ma = k.chay(&["--tat"]);
        k.xem("cuối cùng mọi thứ về như trước", ma == 0 && doc() == tat && reg() == r0, String::new());
        for (i, v) in dau.iter().enumerate() {
            dat(i, *v, false);
        }
        let s = format!("Tổng: {} mục hỏng", k.hong);
        k.ghi(s);
        let _ = std::fs::write(ra.join("kiem.txt"), format!("\u{feff}{}", k.nk));
        k.hong
    }
    /// Chữ trong từng ô của cửa sổ cài đặt có bị cắt không.
    fn chu_vua(k: &mut Kiem, cha: HWND) {
        unsafe extern "system" fn f(h: HWND, l: LPARAM) -> windows::core::BOOL {
            (*(l.0 as *mut Vec<HWND>)).push(h);
            true.into()
        }
        unsafe {
            let mut v: Vec<HWND> = vec![];
            let _ = EnumChildWindows(Some(cha), Some(f), LPARAM(&mut v as *mut _ as isize));
            let d = GetDC(None);
            let mut hong = vec![];
            for h in &v {
                let mut b = [0u16; 512];
                let n = SendMessageW(*h, WM_GETTEXT, Some(WPARAM(512)), Some(LPARAM(b.as_mut_ptr() as isize))).0 as usize;
                let mut r = RECT::default();
                let _ = GetWindowRect(*h, &mut r);
                let (rw, rh) = (r.right - r.left, r.bottom - r.top);
                let dam = GetDlgCtrlID(*h) == 10;
                let ft = CreateFontW(if dam { -15 } else { -13 }, 0, 0, 0, if dam { 600 } else { 400 }, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
                let cu = SelectObject(d, ft.into());
                let mut t = RECT { left: 0, top: 0, right: rw, bottom: 0 };
                let mut lp = [0u16; 32];
                let n2 = GetClassNameW(*h, &mut lp) as usize;
                let nut = String::from_utf16_lossy(&lp[..n2]) == "Button";
                DrawTextW(d, &mut b[..n], &mut t, if nut { DT_CALCRECT | DT_SINGLELINE } else { DT_CALCRECT | DT_WORDBREAK });
                SelectObject(d, cu);
                let _ = DeleteObject(ft.into());
                if t.right > rw - if nut { 22 } else { 0 } || t.bottom > rh {
                    hong.push(format!("{} cần {}x{} mà ô có {rw}x{rh}", String::from_utf16_lossy(&b[..n]), t.right, t.bottom));
                }
            }
            ReleaseDC(None, d);
            k.xem("chữ trong cửa sổ cài đặt không bị cắt", hong.is_empty() && v.len() == 9, format!("{} ô; {}", v.len(), hong.join("; ")));
        }
    }
    fn anh(h: HWND) -> Vec<u32> {
        let mut r = RECT::default();
        unsafe { let _ = GetWindowRect(h, &mut r); }
        anh_vung(r)
    }
    fn anh_vung(r: RECT) -> Vec<u32> {
        unsafe {
            let (rw, rh) = (r.right - r.left, r.bottom - r.top);
            let d = GetDC(None);
            let m = CreateCompatibleDC(Some(d));
            let b = CreateCompatibleBitmap(d, rw, rh);
            let cu = SelectObject(m, b.into());
            let _ = BitBlt(m, 0, 0, rw, rh, Some(d), r.left, r.top, SRCCOPY);
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: rw, biHeight: -rh, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut px = vec![0u32; (rw * rh).max(0) as usize];
            GetDIBits(m, b, 0, rh as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
            SelectObject(m, cu);
            let _ = DeleteObject(b.into());
            let _ = DeleteDC(m);
            ReleaseDC(None, d);
            px
        }
    }
    fn khac(a: &[u32], b: &[u32]) -> f64 {
        a.iter().zip(b).filter(|(x, y)| x != y).count() as f64 * 100.0 / a.len().max(1) as f64
    }
    fn cua_so_hien() -> Vec<HWND> {
        unsafe extern "system" fn f(h: HWND, l: LPARAM) -> windows::core::BOOL {
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            if IsWindowVisible(h).as_bool() && r.right - r.left > 200 && r.bottom - r.top > 200 {
                (*(l.0 as *mut Vec<HWND>)).push(h);
            }
            true.into()
        }
        let mut v: Vec<HWND> = vec![];
        unsafe { let _ = EnumWindows(Some(f), LPARAM(&mut v as *mut _ as isize)); }
        v
    }
    /// App thật của Windows: bước cuộn nhỏ có làm hình đổi dần không, và tổng quãng đường có đúng bằng một nấc không.
    fn app_that(k: &mut Kiem, ra: &Path) {
        let txt = ra.join("dai.txt");
        let _ = std::fs::write(&txt, (1..2000).map(|i| format!("dong {i} {}\r\n", "x".repeat(i % 60))).collect::<String>());
        let ps = ra.join("cua.ps1");
        let _ = std::fs::write(&ps, r#"param($loai)
Add-Type -AssemblyName System.Windows.Forms,PresentationFramework
if ($loai -eq 'wpf') {
  $w = New-Object Windows.Window; $w.Width=700; $w.Height=500; $s = New-Object Windows.Controls.ScrollViewer; $t = New-Object Windows.Controls.TextBlock
  $t.Text = (1..800 | % { "dong $_ " + ('x' * ($_ % 50)) }) -join "`n"; $s.Content=$t; $w.Content=$s; [void]$w.ShowDialog()
} else {
  $f = New-Object Windows.Forms.Form; $f.Width=700; $f.Height=500
  if ($loai -eq 'luoi') { $g = New-Object Windows.Forms.DataGridView; $g.ColumnCount=3; $g.Dock='Fill'; 1..400 | % { [void]$g.Rows.Add("a$_","b$($_*7)","c$($_*13)") }; $f.Controls.Add($g) }
  else { $p = New-Object Windows.Forms.Panel; $p.Dock='Fill'; $p.AutoScroll=$true; $l = New-Object Windows.Forms.Label; $l.AutoSize=$true; $l.Text = (1..600 | % { "dong $_ " + ('x' * ($_ % 50)) }) -join "`n"; $p.Controls.Add($l); $f.Controls.Add($p) }
  [void]$f.ShowDialog()
}"#);
        let ps = ps.canonicalize().map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_string()).unwrap_or_default();
        let t = txt.canonicalize().map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_string()).unwrap_or_default();
        let w = |l: &str| vec!["powershell".to_string(), "-sta".into(), "-ExecutionPolicy".into(), "Bypass".into(), "-WindowStyle".into(), "Hidden".into(), "-File".into(), ps.clone(), l.into()];
        let ds: Vec<(&str, Vec<String>)> = vec![
            ("Notepad", vec!["notepad".into(), t]),
            ("File Explorer", vec!["explorer".into(), r"C:\Windows\System32".into()]),
            (".NET bảng (DataGridView)", w("luoi")),
            (".NET khung cuộn", w("khung")),
            ("WPF", w("wpf")),
            ("Registry Editor", vec!["regedit".into()]),
        ];
        for (ten, lenh) in ds {
            let cu = cua_so_hien();
            let Ok(mut c) = Command::new(&lenh[0]).args(&lenh[1..]).spawn() else {
                k.ghi(format!("  app {ten}: không mở được"));
                continue;
            };
            let mut h = HWND::default();
            cho(15000, || {
                h = cua_so_hien().into_iter().find(|x| !cu.contains(x)).unwrap_or_default();
                !h.is_invalid()
            });
            if h.is_invalid() {
                k.ghi(format!("  app {ten}: không thấy cửa sổ"));
                let _ = c.kill();
                continue;
            }
            bom(2500);
            unsafe {
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 40, 40, 800, 560, SWP_SHOWWINDOW);
                truoc(h);
                let _ = SetCursorPos(560, 380);
                bom(1200);
                let mut b = [0u16; 128];
                let n = GetClassNameW(WindowFromPoint(POINT { x: 560, y: 380 }), &mut b);
                let lop = String::from_utf16_lossy(&b[..n as usize]);
                let a0 = anh(h);
                lan(-120, 0);
                bom(900);
                let a1 = anh(h);
                lan(120, 0);
                bom(900);
                let mut t = anh(h);
                let ve = khac(&a0, &t);
                let mut doi = 0;
                for _ in 0..15 {
                    lan(-8, 0);
                    bom(60);
                    let m = anh(h);
                    doi += (khac(&t, &m) > 0.2) as i32;
                    t = m;
                }
                bom(900);
                let t = anh(h);
                k.ghi(format!("  app {ten} (lớp {lop}): một nấc đổi {:.1}% hình, lăn ngược về lệch {ve:.1}%; 15 bước nhỏ đổi hình {doi} lần, cuối cùng lệch {:.1}% so với một nấc", khac(&a0, &a1), khac(&a1, &t)));
                // lượt có Smooth: một nấc lăn như thật, so với một nấc lúc Smooth nghỉ, cùng xuất phát từ đầu trang
                let ve_dau = || {
                    for _ in 0..40 {
                        lan(120, 0);
                    }
                    bom(900);
                };
                ve_dau();
                let g0 = anh(h);
                lan(-120, 0);
                bom(900);
                let g1 = anh(h);
                ve_dau();
                let lech0 = khac(&g0, &anh(h));
                gui("tam-nghi|0");
                bom(300);
                // dải hẹp giữa cửa sổ, chụp nhanh nên đếm được nhiều lần đổi hơn
                let dai = RECT { left: 120, top: 200, right: 220, bottom: 480 };
                let mut t = anh_vung(dai);
                let mut luc = vec![];
                let mut chup = 0;
                let d = Instant::now();
                lan(-120, 0x4D53_4D44);
                while d.elapsed() < Duration::from_millis(500) {
                    bom(1);
                    let m = anh_vung(dai);
                    chup += 1;
                    if m != t {
                        luc.push(d.elapsed().as_millis());
                    }
                    t = m;
                }
                bom(500);
                let lech = khac(&g1, &anh(h));
                let can = match ten { "Notepad" | ".NET bảng (DataGridView)" | ".NET khung cuộn" => 2, _ => 0 };
                k.xem(&format!("cuộn trong {ten} khi có Smooth"), lech < 0.5 && luc.len() >= can, format!("hình đổi ở {luc:?} ms, {chup} lần chụp; tới nơi lệch {lech:.1}% so với không có Smooth, lăn về đầu lệch {lech0:.1}%"));
                gui("tam-nghi|1");
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                bom(600);
            }
            let _ = c.kill();
        }
    }
    /// Gửi thẳng 15 bước nhỏ (8) và so với một nấc (120): ô này đi từng chút hay gom đủ mới nhảy, hay đi quá đà?
    fn o_cuon(k: &mut Kiem, cha: HWND, lop: &str) {
        unsafe {
            let c = wide(lop);
            let kieu = match lop {
                "EDIT" | "RICHEDIT50W" => ES_MULTILINE as u32,
                "SysListView32" => LVS_REPORT,
                _ => 0,
            };
            let mut r = RECT::default();
            let _ = GetClientRect(cha, &mut r);
            let hi = HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0);
            let Ok(e) = CreateWindowExW(WINDOW_EX_STYLE(0), PCWSTR(c.as_ptr()), None, WS_CHILD | WS_VISIBLE | WS_VSCROLL | WINDOW_STYLE(kieu), 0, 0, r.right, r.bottom, Some(cha), None, Some(hi), None) else {
                k.xem(lop, false, "không tạo được".into());
                return;
            };
            let t = wide("dòng thử");
            match lop {
                "EDIT" | "RICHEDIT50W" => {
                    let s = wide(&"dòng thử\r\n".repeat(500));
                    let _ = SetWindowTextW(e, PCWSTR(s.as_ptr()));
                }
                "SysListView32" => {
                    let c = LVCOLUMNW { mask: LVCF_WIDTH, cx: 200, ..Default::default() };
                    SendMessageW(e, LVM_INSERTCOLUMNW, Some(WPARAM(0)), Some(LPARAM(&c as *const _ as isize)));
                    for i in 0..500 {
                        let it = LVITEMW { mask: LVIF_TEXT, iItem: i, pszText: windows::core::PWSTR(t.as_ptr() as _), ..Default::default() };
                        SendMessageW(e, LVM_INSERTITEMW, Some(WPARAM(0)), Some(LPARAM(&it as *const _ as isize)));
                    }
                }
                "SysTreeView32" => {
                    for _ in 0..500 {
                        let mut it = TVINSERTSTRUCTW { hInsertAfter: TVI_LAST, ..Default::default() };
                        it.Anonymous.item = TVITEMW { mask: TVIF_TEXT, pszText: windows::core::PWSTR(t.as_ptr() as _), ..Default::default() };
                        SendMessageW(e, TVM_INSERTITEMW, Some(WPARAM(0)), Some(LPARAM(&it as *const _ as isize)));
                    }
                }
                _ => {
                    for _ in 0..500 {
                        SendMessageW(e, LB_ADDSTRING, Some(WPARAM(0)), Some(LPARAM(t.as_ptr() as isize)));
                    }
                }
            }
            bom(300);
            let vt = || {
                let mut s = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_POS, ..Default::default() };
                let _ = GetScrollInfo(e, SB_VERT, &mut s);
                s.nPos
            };
            let mut p = RECT::default();
            let _ = GetWindowRect(e, &mut p);
            let _ = SetCursorPos((p.left + p.right) / 2, (p.top + p.bottom) / 2);
            let _ = SetFocus(Some(e));
            bom(100);
            let a0 = vt();
            lan(-120, 0);
            bom(500);
            let ca = vt() - a0;
            let mut v = vec![];
            let b0 = vt();
            for _ in 0..15 {
                lan(-8, 0);
                bom(40);
                v.push(vt() - b0);
            }
            bom(400);
            let tong = vt() - b0;
            v.dedup();
            v.retain(|x| *x != 0);
            k.ghi(format!("  ô {lop}: {}", format!("một nấc đi {ca}, 15 bước nhỏ đi {tong}, dừng ở {} chỗ: {v:?}", v.len())));
            // cùng ô đó, một nấc lăn như thật khi Smooth chạy
            gui("tam-nghi|0");
            bom(300);
            let mut cac = vec![];
            for _ in 0..5 {
                let b0 = vt();
                let mut v = vec![];
                lan(-120, 0x4D53_4D44);
                let d = Instant::now();
                while d.elapsed() < Duration::from_millis(400) {
                    bom(1);
                    v.push((vt() - b0, d.elapsed().as_millis()));
                }
                v.dedup_by_key(|x| x.0);
                v.retain(|x| x.0 != 0);
                cac.push(v);
            }
            let dung = cac.iter().all(|v| v.last().map(|x| x.0) == Some(ca));
            let chia = cac.iter().filter(|v| v.len() > 1).count();
            k.xem(&format!("ô {lop}: có Smooth thì đi từng chút và tới đúng chỗ"), dung && chia >= 4, format!("5 nấc, (chỗ, ms): {}; không có Smooth thì đi {ca}", cac.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>().join(" ")));
            if lop == "EDIT" {
                let b0 = vt();
                for _ in 0..8 {
                    lan(-120, 0x4D53_4D44);
                }
                bom(30);
                let bam = |co| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: co, ..Default::default() } } };
                SendInput(&[bam(MOUSEEVENTF_LEFTDOWN), bam(MOUSEEVENTF_LEFTUP)], std::mem::size_of::<INPUT>() as i32);
                bom(20);
                let luc = vt() - b0;
                bom(500);
                let sau = vt() - b0;
                k.xem("đang trượt mà bấm chuột thì dừng ngay", sau < 8 * ca && sau - luc <= 1, format!("lúc bấm ở dòng {luc}, nửa giây sau ở {sau}, đi hết sẽ là {}", 8 * ca));
            }
            gui("tam-nghi|1");
            bom(200);
            let _ = DestroyWindow(e);
        }
    }
}
