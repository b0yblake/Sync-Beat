# SyncBeat 0.6.0 • Rust • Windows x64

GPUI Kit 1.1.0, GPUI 0.3.0, Direct3D 11, CPAL, WASAPI và Symphonia. Ghép đôi trong cài đặt Bluetooth Windows rồi nhấn Làm mới. Đọc Huong-dan.txt và Bao-cao-0.6.md trước khi chạy. Đây là bản thử nghiệm, chưa xác minh mức âm hoặc độ bền của thiết bị thật.

## Biên dịch trên Windows

Dùng Rust stable MSVC từ 1.100.1, Visual Studio 2022 với Desktop development with C++, Windows SDK có fxc.exe trong thư mục bin, NSIS 3 (winget install NSIS.NSIS). Dự án dùng Cargo.lock. Xem [cài đặt GPUI Kit](https://github.com/longbridge/gpui-kit/blob/main/website/docs/installation.md).

```powershell
cargo test --locked --release
cargo test --locked --release --test soak -- --ignored --nocapture
$hide = "--remap-path-prefix=$env:USERPROFILE\.cargo\registry\src=crates"
cargo build --locked --profile compact --config "target.x86_64-pc-windows-msvc.rustflags=['$hide']"
Copy-Item target/compact/syncbeat.exe SyncBeat.exe
& "${env:ProgramFiles(x86)}\NSIS\makensis.exe" installer.nsi
```

Biến $hide giữ tên tài khoản Windows của máy biên dịch khỏi tệp phát hành. Tệp .cargo/config.toml gộp thư viện C của MSVC vào tệp chạy, nếu thiếu thì máy người dùng phải có Visual C++ Redistributable. Vỏ bộ cài là chương trình 32-bit vì NSIS chính thức không kèm bản 64-bit, ứng dụng bên trong vẫn là 64-bit. Bản phát hành dùng cấu hình compact với ThinLTO. Để so sánh, dùng cargo build --locked --release và lấy tệp chạy từ target/release. Các biến môi trường như CARGO_TARGET_DIR có thể làm thay đổi đường dẫn. Bộ cài đọc SyncBeat.exe trong thư mục gốc của dự án.

Bản 0.6.0 và 0.5.1 được biên dịch và đóng gói trên Windows 11, Rust 1.100.1, đích x86_64-pc-windows-msvc, NSIS 3.13. Đã cài, mở rồi gỡ trên chính máy đó, có một loa Realtek. Chưa thử tai nghe hay loa Bluetooth. Kết quả từng bản nằm trong Kiem-thu.txt. Các công cụ biên dịch chỉ dùng lúc xây dựng, người dùng không cần cài chúng.

Bản 0.5.0 được biên dịch chéo trên Linux, Rust 1.101.0, đích x86_64-pc-windows-gnu. Khi đó GPUI_SHADERS_DIR trỏ đến 16 tệp DXBC tạo từ shaders.hlsl của gpui_renderer_d3d11 0.3.0 bằng D3DCompile của Windows SDK, tối ưu mức 3, theo cấu hình vs_4_1 và ps_4_1 của thư viện.

## Tổ chức mã

- src/ui.rs dựng điều khiển từ GPUI Kit. src/panel.rs tách điều kiện cho phép phát, giới hạn điều chỉnh, cách tính CPU và lịch cập nhật. src/usage.rs đọc thời gian CPU và working set của chính tiến trình trên Windows. Lấy mẫu bên ngoài callback âm thanh.
- src/media.rs và src/process_audio.rs đưa PCM qua src/ingress.rs trước Timeline. Đường đo mic không phát lại âm thu. Xung thử nội bộ có trần riêng.
- src/engine.rs thực hiện đồng bộ và đổi tần số. src/safety.rs giới hạn đầu ra và giữ khóa lỗi chung. src/windows.rs chờ mọi đầu ra chạy đều rồi mới mở khóa phát, làm im lặng bộ đệm trước khi ghi và kiểm tra lần cuối. src/endpoint.rs theo dõi phiên và âm lượng. src/logbook.rs tổng kết từng đầu ra.
- Chế độ Rạp đi đường riêng, không qua Timeline của tệp nhạc và không dùng giới hạn của src/safety.rs dành cho tai nghe. src/theater.rs nghe đầu ra của loa giữa qua WASAPI loopback, phát ra hai loa bên và tự nối lại khi mất loa. src/cinema.rs giữ phần không cần Windows: tách tiếng hai bên, vị trí loa, trần đỉnh. src/hall.rs dựng thẻ Rạp, src/room.rs chỉ vẽ căn phòng.
- Trong qa, lệnh cargo run --locked chạy kiểm tra giao diện GPUI trên máy phát triển Linux hoặc Windows. Dùng TestAppContext của GPUI 0.3.0, thay thế thiết bị và hộp chọn tệp bằng dữ liệu mô phỏng. Không mở thiết bị âm thanh. Công cụ này độc lập với tệp phát hành.
- Chạy cargo run --release --locked --example check_decode -- path/to/local.wav để kiểm tra giải mã ngoại tuyến. Chỉ dùng tệp tin cậy. Khi thay đổi đường âm thanh, chạy lại cả bài mô phỏng dài và bài trên thiết bị thật, cargo test --locked --release --test device -- --ignored. Bài này cần một đầu ra Windows ở mức 1–40%, không có ứng dụng khác đang phát, và chỉ gửi im lặng.

## So sánh tài nguyên trên máy đích

Dùng cùng máy Windows, cùng chế độ nguồn điện, cùng độ phân giải và kích thước cửa sổ, cùng tệp cục bộ, mức âm, định dạng và thiết bị. Mở từng phiên bản riêng. Chờ khởi động xong, quan sát tiến trình SyncBeat.exe trong Task Manager. So sánh lúc chờ, phát hai đầu ra, phát bốn đầu ra nếu có, bật chi tiết và thu nhỏ. Với từng trường hợp ghi CPU, working set, GPU và bộ nhớ GPU trong khoảng thời gian bằng nhau. Lặp lại, đối chiếu số lần hụt đệm và căn lại ở sessions.csv. Không suy ra tài nguyên máy đích từ dung lượng tệp hay tần suất cập nhật giao diện.
