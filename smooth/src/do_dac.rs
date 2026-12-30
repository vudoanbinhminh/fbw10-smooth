//! Bộ đo chạy ngay trên máy người dùng: cùng một loạt thao tác, lúc Smooth nghỉ và lúc Smooth chạy.
//! Thao tác được gửi qua SendInput nên đi đúng con đường của chuột thật. Không gửi gì ra mạng.
use crate::cuon::DAU_DO;
use crate::loi::{phan_vi, NAC};
use crate::nen::{self, hinst, wide};
use crate::nhip::{gui_cuon, ngu};
use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WindowsProgramming::{QueryIdleProcessorCycleTime, QueryProcessCycleTime};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const DAU_RE: usize = 0x4D53_5245;
thread_local! {
    static RE: Cell<i64> = const { Cell::new(0) };
    static LAN: RefCell<Vec<(i64, i32)>> = const { RefCell::new(Vec::new()) };
}
fn qpc() -> i64 {
    let mut v = 0;
    unsafe { let _ = QueryPerformanceCounter(&mut v); }
    v
}
fn ms(d: i64) -> f64 {
    let mut f = 1;
    unsafe { let _ = QueryPerformanceFrequency(&mut f); }
    d as f64 * 1000.0 / f as f64
}
fn bom(tin: f32) {
    // xử lý tin nhắn trong `tin` ms
    let t = qpc();
    loop {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            let con = tin as f64 - ms(qpc() - t);
            if con <= 0.0 {
                return;
            }
            MsgWaitForMultipleObjectsEx(None, con.ceil() as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}
unsafe extern "system" fn nghe_edit(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    match m {
        WM_MOUSEMOVE if GetMessageExtraInfo().0 as usize == DAU_RE => RE.set(qpc()),
        // số dòng của từng bước, dù tới dưới dạng nấc lăn hay lệnh đi từng dòng
        WM_MOUSEWHEEL => LAN.with(|x| x.borrow_mut().push((qpc(), (w.0 >> 16) as i16 as i32 / 40))),
        WM_VSCROLL => LAN.with(|x| x.borrow_mut().push((qpc(), 1))),
        _ => {}
    }
    DefSubclassProc(h, m, w, l)
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}
struct Cua {
    h: HWND,
    e: HWND,
}
fn tao(ten: &str, lech: i32) -> Cua {
    unsafe {
        let c = w!("Smooth.Do");
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hinst(), lpszClassName: c, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), hbrBackground: GetSysColorBrush(COLOR_WINDOW), ..Default::default() };
        RegisterClassW(&wc);
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let (rw, rh) = (sw * 7 / 10, sh * 7 / 10);
        let t = wide(ten);
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), c, PCWSTR(t.as_ptr()), WS_OVERLAPPEDWINDOW | WS_VISIBLE, sw / 10 + lech, sh / 10 + lech, rw, rh, None, None, Some(hinst()), None).unwrap_or_default();
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        let kieu = WS_CHILD | WS_VISIBLE | WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_READONLY) as u32);
        let e = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), None, kieu, 0, 0, r.right, r.bottom, Some(h), None, Some(hinst()), None).unwrap_or_default();
        let f = GetStockObject(DEFAULT_GUI_FONT);
        SendMessageW(e, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1)));
        let s: String = (1..=3000).map(|i| format!("Dòng {i}: Smooth đang đo, bạn để yên chuột và bàn phím một chút.\r\n")).collect();
        let s = wide(&s);
        SendMessageW(e, EM_SETLIMITTEXT, Some(WPARAM(0)), None);
        let _ = SetWindowTextW(e, PCWSTR(s.as_ptr()));
        let _ = SetWindowSubclass(e, Some(nghe_edit), 1, 0);
        Cua { h, e }
    }
}
fn re(d: i32) {
    let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: d, dwFlags: MOUSEEVENTF_MOVE, dwExtraInfo: DAU_RE, ..Default::default() } } };
    unsafe { SendInput(&[i], std::mem::size_of::<INPUT>() as i32) };
}
fn len_truoc(h: HWND) {
    unsafe {
        let _ = SetForegroundWindow(h);
        if GetForegroundWindow() != h {
            // Windows chỉ cho đổi cửa sổ khi vừa có thao tác: bấm giả một phím không ai dùng rồi thử lại
            let mut i = [INPUT { r#type: INPUT_KEYBOARD, ..Default::default() }; 2];
            i[0].Anonymous.ki = KEYBDINPUT { wVk: VK_F24, ..Default::default() };
            i[1].Anonymous.ki = KEYBDINPUT { wVk: VK_F24, dwFlags: KEYEVENTF_KEYUP, ..Default::default() };
            SendInput(&i, std::mem::size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(h);
        }
    }
}
fn vao_giua(c: &Cua) {
    unsafe {
        let mut r = RECT::default();
        let _ = GetWindowRect(c.e, &mut r);
        len_truoc(c.h);
        let _ = SetCursorPos((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    }
}

// ---- máy đang tốn bao nhiêu ----
fn so100(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}
/// (chu kỳ rảnh của mọi nhân, đồng hồ chu kỳ, số nhân). Chính xác hơn cách đếm theo nhịp 15 ms của Windows.
fn cpu_may() -> (u64, u64, u64) {
    unsafe {
        let mut n = 0u32;
        let _ = QueryIdleProcessorCycleTime(&mut n, None);
        let mut v = vec![0u64; n as usize / 8];
        let _ = QueryIdleProcessorCycleTime(&mut n, Some(v.as_mut_ptr()));
        (v.iter().sum(), core::arch::x86_64::_rdtsc(), v.len() as u64)
    }
}
/// Mọi tiến trình của Smooth trừ bộ đo này: (CPU 100 ns, chu kỳ CPU, RAM riêng, RAM đang nằm trong bộ nhớ)
#[derive(Default, Clone, Copy)]
struct Ton {
    cpu: u64,
    chu_ky: u64,
    rieng: usize,
    nam: usize,
    so: u32,
}
fn ton() -> Ton {
    let mut r = Ton::default();
    unsafe {
        let mut p = vec![0u32; 4096];
        let mut n = 0;
        let _ = EnumProcesses(p.as_mut_ptr(), (p.len() * 4) as u32, &mut n);
        for &p in &p[..n as usize / 4] {
            if p == 0 || p == std::process::id() || !nen::ten_exe(p).eq_ignore_ascii_case("MonikaSmooth.exe") {
                continue;
            }
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, false, p) else { continue };
            let (mut a, mut b, mut k, mut u) = Default::default();
            let _ = GetProcessTimes(h, &mut a, &mut b, &mut k, &mut u);
            let mut c = 0;
            let _ = QueryProcessCycleTime(h, &mut c);
            let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
            let _ = GetProcessMemoryInfo(h, &mut m as *mut _ as *mut _, m.cb);
            let _ = CloseHandle(h);
            r.cpu += so100(k) + so100(u);
            r.chu_ky += c;
            r.rieng += m.PrivateUsage;
            r.nam += m.WorkingSetSize;
            r.so += 1;
        }
    }
    r
}
/// Phần trăm GPU (3D) của cả máy, lấy từ bộ đếm hiệu năng của Windows. Máy ảo thường không có.
struct Gpu(Option<(PDH_HQUERY, PDH_HCOUNTER)>);
impl Gpu {
    fn moi() -> Gpu {
        unsafe {
            let (mut q, mut c) = (PDH_HQUERY::default(), PDH_HCOUNTER::default());
            let ok = PdhOpenQueryW(None, 0, &mut q) == 0
                && PdhAddEnglishCounterW(q, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut c) == 0
                && PdhCollectQueryData(q) == 0;
            Gpu(ok.then_some((q, c)))
        }
    }
    fn lay(&self) -> Option<f64> {
        let (q, c) = self.0?;
        unsafe {
            if PdhCollectQueryData(q) != 0 {
                return None;
            }
            let (mut n, mut so) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut n, &mut so, None);
            if n == 0 {
                return None;
            }
            let mut b = vec![0u64; n as usize / 8 + 1];
            let p = b.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut n, &mut so, Some(p)) != 0 || so == 0 {
                return None;
            }
            Some(std::slice::from_raw_parts(p, so as usize).iter().map(|x| x.FmtValue.Anonymous.doubleValue).sum())
        }
    }
}
/// Ghi khoảng cách giữa các khung hình Windows ghép trong lúc `f` chạy.
fn ghi_khung<R>(f: impl FnOnce() -> R) -> (R, Vec<f64>) {
    let dung = Arc::new(AtomicBool::new(false));
    let d = dung.clone();
    let t = std::thread::spawn(move || {
        let mut v = vec![];
        let mut t = qpc();
        while !d.load(Relaxed) {
            if unsafe { DwmFlush() }.is_err() {
                break;
            }
            let n = qpc();
            v.push(ms(n - t));
            t = n;
        }
        v
    });
    let r = f();
    dung.store(true, Relaxed);
    let mut v = t.join().unwrap_or_default();
    if v.len() > 2 {
        v.remove(0);
    }
    v.sort_by(f64::total_cmp);
    (r, v)
}

#[derive(Default)]
struct Kq {
    re: Vec<f64>,
    lan_dau: Vec<f64>,
    buoc_lon: i32,
    so_buoc: usize,
    dong: i32,
    khung_cuon: Vec<f64>,
    cpu_cuon: f64,
    gpu_cuon: Option<f64>,
    khung_doi: Vec<f64>,
    cpu_doi: f64,
    gpu_doi: Option<f64>,
    san_sang: Vec<f64>,
}
fn do_ban<R>(f: impl FnOnce() -> R) -> (f64, Option<f64>, Vec<f64>) {
    let g = Gpu::moi();
    let a = cpu_may();
    let (_, k) = ghi_khung(f);
    let b = cpu_may();
    (100.0 - (b.0 - a.0) as f64 * 100.0 / ((b.1 - a.1).max(1) * a.2.max(1)) as f64, g.lay(), k)
}
fn mot_luot(a: &Cua, b: &Cua, k: &mut Kq) {
    unsafe {
        vao_giua(a);
        bom(400.0);
        // 1. rê chuột: từ lúc gửi tới lúc cửa sổ nhận được
        for i in 0..200 {
            RE.set(0);
            let t = qpc();
            re(if i % 2 == 0 { 3 } else { -3 });
            while RE.get() == 0 && ms(qpc() - t) < 100.0 {
                bom(0.0);
            }
            if RE.get() != 0 {
                k.re.push(ms(RE.get() - t));
            }
            bom(2.0);
        }
        // 2. lăn một nấc: bao lâu thì app nhận bước đầu tiên, chia thành mấy bước
        for i in 0..15 {
            LAN.with(|x| x.borrow_mut().clear());
            let d0 = SendMessageW(a.e, EM_GETFIRSTVISIBLELINE, None, None).0 as i32;
            let t = qpc();
            gui_cuon(if i < 10 { -NAC } else { NAC }, DAU_DO);
            bom(350.0);
            let d1 = SendMessageW(a.e, EM_GETFIRSTVISIBLELINE, None, None).0 as i32;
            LAN.with(|x| {
                let x = x.borrow();
                if let Some(f) = x.first() {
                    k.lan_dau.push(ms(f.0 - t));
                }
                k.buoc_lon = k.buoc_lon.max(x.iter().map(|x| x.1.abs()).max().unwrap_or(0));
                k.so_buoc = k.so_buoc.max(x.len());
            });
            k.dong = k.dong.max((d1 - d0).abs());
        }
        // 3. lăn liên tục 4 giây
        let (c, g, v) = do_ban(|| {
            for i in 0..40 {
                gui_cuon(if i < 20 { -NAC } else { NAC }, DAU_DO);
                bom(100.0);
            }
        });
        k.cpu_cuon += c / 2.0;
        k.gpu_cuon = g.map(|g| g / 2.0 + k.gpu_cuon.unwrap_or(0.0));
        k.khung_cuon.extend(v);
        // 4. đổi qua lại hai cửa sổ; đo xem cửa sổ mới nhận chuột sau bao lâu
        let mut ss = vec![];
        let (c, g, v) = do_ban(|| {
            for i in 0..16 {
                let x = if i % 2 == 0 { b } else { a };
                RE.set(0);
                let t = qpc();
                len_truoc(x.h);
                re(if i % 2 == 0 { 3 } else { -3 });
                while RE.get() == 0 && ms(qpc() - t) < 200.0 {
                    bom(0.0);
                }
                if RE.get() != 0 {
                    ss.push(ms(RE.get() - t));
                }
                bom(250.0);
            }
        });
        k.san_sang.extend(ss);
        k.cpu_doi += c / 2.0;
        k.gpu_doi = g.map(|g| g / 2.0 + k.gpu_doi.unwrap_or(0.0));
        k.khung_doi.extend(v);
    }
}
fn tv(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    phan_vi(v, p)
}
fn s(v: f64, n: usize) -> String {
    if v.is_finite() { format!("{v:.n$}").replace('.', ",") } else { "không đo được".into() }
}

/// `ra`: ghi báo cáo vào tệp này và không mở gì lên (dùng khi chạy tự động).
pub fn chay(ra: Option<&str>) -> i32 {
    unsafe {
        if ra.is_none() {
            let r = MessageBoxW(None, w!("Bộ đo sẽ tự rê chuột, lăn chuột và đổi qua lại hai cửa sổ trong khoảng 1 phút.\n\nTrong lúc đó bạn để yên chuột và bàn phím. Cắm sạc và đóng bớt app nặng thì số đo mới công bằng."), w!("Smooth - Đo trên máy này"), MB_OKCANCEL | MB_ICONINFORMATION);
            if r != IDOK {
                return 1;
            }
        }
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        // cần một bản đang bật; nếu chưa có thì mở tạm, đo xong tắt
        let truoc_do = nen::gui("dang-bat", "");
        let da_bat = truoc_do == Some(1);
        if !da_bat {
            if let Ok(e) = std::env::current_exe() {
                let _ = std::process::Command::new(e).arg("--bat").spawn();
            }
            for _ in 0..50 {
                if nen::gui("dang-bat", "") == Some(1) {
                    break;
                }
                ngu(100.0);
            }
        }
        if nen::gui("ping", "") != Some(1) {
            return 2;
        }
        let (a, b) = (tao("Smooth đang đo (1)", 0), tao("Smooth đang đo (2)", 40));
        // cho hai cửa sổ được "quen mặt" trước khi tính
        for x in [&a, &b, &a] {
            vao_giua(x);
            bom(500.0);
        }
        // đo xen kẽ để máy nóng dần hay việc nền không nghiêng về một bên
        let (mut tat, mut bat) = (Kq::default(), Kq::default());
        let dem = || (0..4).map(|i| nen::gui("dem", &i.to_string()).unwrap_or(0)).collect::<Vec<_>>();
        let truoc = dem();
        let mut moc = [0; 2];
        let mut ban = 0u64;
        for i in [0, 1, 1, 0] {
            nen::gui("tam-nghi", if i == 0 { "1" } else { "0" });
            vao_giua(&a);
            bom(300.0);
            moc[i] = nen::gui("moc", "").unwrap_or(-1);
            let t = ton().cpu;
            mot_luot(&a, &b, if i == 0 { &mut tat } else { &mut bat });
            if i == 1 {
                ban += ton().cpu - t;
            }
        }
        nen::gui("tam-nghi", "0");
        let sau = dem();
        let _ = DestroyWindow(a.h);
        let _ = DestroyWindow(b.h);
        // nằm chờ 10 giây
        bom(1500.0);
        let t0 = ton();
        bom(10_000.0);
        let t1 = ton();

        let mut o = String::new();
        let hz = { let d = GetDC(None); let v = GetDeviceCaps(Some(d), VREFRESH); ReleaseDC(None, d); v };
        let dong = |o: &mut String, ten: &str, x: String, y: String| { let _ = writeln!(o, "{ten:<46}{x:>16}{y:>16}"); };
        let _ = writeln!(o, "SMOOTH - KẾT QUẢ ĐO TRÊN MÁY NÀY\r\n");
        let _ = writeln!(o, "Máy: {} nhân, màn hình {}x{} ở {hz} Hz", std::thread::available_parallelism().map_or(0, |x| x.get()), GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let _ = writeln!(o, "Mỗi cột là 2 lượt đo, xếp xen kẽ. Số nhỏ hơn là tốt hơn, trừ dòng \"số bước\".\r\n");
        dong(&mut o, "", "Smooth nghỉ".into(), "Smooth chạy".into());
        let v = |o: &mut String, ten: &str, a: &mut [f64], b: &mut [f64], p: f64, n: usize| { let (x, y) = (tv(a, p), tv(b, p)); dong(o, ten, s(x, n), s(y, n)); };
        v(&mut o, "Trễ khi rê chuột, trung vị (ms)", &mut tat.re, &mut bat.re, 50.0, 3);
        v(&mut o, "Trễ khi rê chuột, 95% dưới mức (ms)", &mut tat.re, &mut bat.re, 95.0, 3);
        v(&mut o, "Lăn chuột: app nhận sau, trung vị (ms)", &mut tat.lan_dau, &mut bat.lan_dau, 50.0, 2);
        v(&mut o, "Lăn chuột: app nhận sau, 95% dưới mức (ms)", &mut tat.lan_dau, &mut bat.lan_dau, 95.0, 2);
        dong(&mut o, "Một nấc lăn chia thành số bước", tat.so_buoc.to_string(), bat.so_buoc.to_string());
        dong(&mut o, "Bước nhảy lớn nhất (số dòng)", tat.buoc_lon.to_string(), bat.buoc_lon.to_string());
        dong(&mut o, "Số dòng đi được sau một nấc", tat.dong.to_string(), bat.dong.to_string());
        v(&mut o, "Đổi cửa sổ: nhận chuột sau, trung vị (ms)", &mut tat.san_sang, &mut bat.san_sang, 50.0, 2);
        for (ten, x, y) in [("cuộn", &mut tat.khung_cuon, &mut bat.khung_cuon), ("đổi cửa sổ", &mut tat.khung_doi, &mut bat.khung_doi)] {
            v(&mut o, &format!("Khung hình lúc {ten}, trung vị (ms)"), x, y, 50.0, 2);
            v(&mut o, &format!("Khung hình lúc {ten}, 99% dưới mức (ms)"), x, y, 99.0, 2);
        }
        dong(&mut o, "CPU cả máy lúc cuộn (%)", s(tat.cpu_cuon, 1), s(bat.cpu_cuon, 1));
        dong(&mut o, "CPU cả máy lúc đổi cửa sổ (%)", s(tat.cpu_doi, 1), s(bat.cpu_doi, 1));
        dong(&mut o, "GPU cả máy lúc cuộn (%)", s(tat.gpu_cuon.unwrap_or(f64::NAN), 1), s(bat.gpu_cuon.unwrap_or(f64::NAN), 1));
        dong(&mut o, "GPU cả máy lúc đổi cửa sổ (%)", s(tat.gpu_doi.unwrap_or(f64::NAN), 1), s(bat.gpu_doi.unwrap_or(f64::NAN), 1));
        let _ = writeln!(o, "\r\nSMOOTH TỰ TỐN BAO NHIÊU ({} tiến trình: bản chính và bản canh)", t1.so);
        let _ = writeln!(o, "RAM riêng: {} MB, đang nằm trong bộ nhớ: {} MB (gồm cả phần dùng chung với Windows)", s(t1.rieng as f64 / 1048576.0, 1), s(t1.nam as f64 / 1048576.0, 1));
        let _ = writeln!(o, "CPU khi nằm chờ 10 giây: {} ms, {} nghìn chu kỳ", s((t1.cpu - t0.cpu) as f64 / 1e4, 1), (t1.chu_ky - t0.chu_ky) / 1000);
        let _ = writeln!(o, "CPU trong hai lượt chạy ở trên: {} ms", s(ban as f64 / 1e4, 1));
        let _ = writeln!(o, "Khung đã vẽ: {}, khung trễ: {}, lượt chuyển cửa sổ: {}, lượt cuộn: {}", sau[0] - truoc[0], sau[1] - truoc[1], sau[2] - truoc[2], sau[3] - truoc[3]);
        let _ = writeln!(o, "Móc chuột: lúc nghỉ {}, lúc chạy {}", if moc[0] == 0 { "đã gỡ" } else { "còn" }, if moc[1] == 1 { "có" } else { "không" });
        let o = o.replace("\r\n", "\n").replace('\n', "\r\n");
        let p = ra.map(std::path::PathBuf::from).unwrap_or_else(|| nen::thu_muc().join("smooth-ket-qua-do.txt"));
        nen::ghi_chac(&p, format!("\u{feff}{o}").as_bytes());
        if truoc_do == Some(0) {
            nen::gui("bat", "0"); // cửa sổ cài đặt đang mở với Smooth tắt: trả về đúng như vậy
        } else if !da_bat {
            if let Ok(e) = std::env::current_exe() {
                let _ = std::process::Command::new(e).arg("--tat").status();
            }
        }
        if ra.is_none() {
            let f = wide(&p.to_string_lossy());
            ShellExecuteW(None, w!("open"), PCWSTR(f.as_ptr()), None, None, SW_SHOWNORMAL);
        }
    }
    0
}
