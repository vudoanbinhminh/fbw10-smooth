# Smooth

Làm Windows 10 chuyển động mượt hơn mà không làm máy nặng thêm. Viết bằng Rust, một file .exe, không cài đặt, không cần quyền quản trị. Đang làm dở.

## Làm được gì

- **Cuộn chuột mượt:** một nấc lăn được chia thành nhiều bước nhỏ theo nhịp màn hình, bước đầu đi ngay. Quãng đường tổng giữ nguyên. Notepad, danh sách và cây đi từng dòng; app .NET đi từng đoạn nhỏ hơn.
- **Chuyển êm khi đổi cửa sổ:** cửa sổ mới nhận thao tác ngay, hình cửa sổ cũ mờ dần trong 150 ms ở trên.
- **Bật lại hiệu ứng có sẵn của Windows** (mở, đóng, thu nhỏ cửa sổ, menu, danh sách...) nếu chúng đang bị tắt, chỉ trong phiên đăng nhập này.

## Không làm

Không chèn mã vào app khác hay vào trình ghép hình của Windows (`dwm.exe`), không sửa registry, không gửi gì ra mạng. Vì vậy Smooth không đổi được đường cong hay tốc độ của hoạt ảnh mở, đóng, thu nhỏ cửa sổ do Windows tự vẽ.

Cũng chưa làm mượt được cuộn trong File Explorer (chỉ nhận đủ cả nấc) và app WPF (chia nhỏ thì cuộn quá đà). Ở những chỗ đó Smooth để yên như cũ.

## Tự nhường

Tự gỡ khỏi đường đi của chuột khi app phía trước đã tự cuộn mượt (Chrome, Edge, Firefox...) hoặc phủ kín màn hình (game, video). Nghỉ khi máy tiết kiệm pin, đang điều khiển từ xa, hoặc khi hoạt ảnh bị tắt trong Cài đặt Windows. Rớt khung hai lần liền thì tự hạ mức một phút.

## Lệnh

| Lệnh | Việc |
|---|---|
| `MonikaSmooth.exe` | mở cửa sổ bật tắt |
| `--bat` | bật, chạy ngầm |
| `--tat` | tắt và trả Windows về như cũ, gọi lúc nào cũng an toàn |
| `--trang-thai` | mã thoát 0 tắt, 1 bật, 2 có lỗi |
| `--do` | đo trên máy này, lúc Smooth nghỉ và lúc chạy |

## Build

`./build.sh` trên Linux (cần Rust đích `x86_64-pc-windows-gnu` và mingw-w64). `kiem/` là bộ kiểm chạy trên Windows thật.
