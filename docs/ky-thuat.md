# SyncBeat 0.8.0 • Ghi chú kỹ thuật

Ứng dụng Windows viết bằng Rust, phát tiếng của máy ra nhiều tai nghe hoặc loa cùng lúc. Cách dùng nằm trong [Huong-dan.txt](../Huong-dan.txt) và [User-guide.txt](../User-guide.txt) (tiếng Anh), lý do viết lại và phần chưa kiểm chứng nằm trong [Bao-cao-0.7.md](../Bao-cao-0.7.md).

## Cách hoạt động

Windows tự phát tiếng ra **thiết bị dẫn**, tức là đầu ra chính của Windows. SyncBeat nghe lại đầu ra đó (WASAPI loopback) rồi phát một **bản sao** ra từng thiết bị còn lại. Nếu SyncBeat gặp lỗi, thiết bị dẫn vẫn có tiếng.

- **Một thiết bị, một dòng.** Tai nghe Bluetooth thường hiện thành hai đầu ra, một để nghe nhạc và một để gọi điện. Các đầu ra có chung container id được gộp lại, và đầu ra để gọi điện chỉ được dùng khi không còn cái nào khác.
- **Chọn thiết bị dẫn.** Người dùng không phải chọn. Bình thường đó là thiết bị Windows đang phát. Chỉ bản sao mới phát muộn được, nên thiết bị có bù trễ nhỏ nhất luôn dẫn, và chỉ phần chênh lệch giữa các thiết bị được tính.
- **Đổi đầu ra chính của Windows** đi qua `IPolicyConfig`. Giao diện này không có trong tài liệu của Microsoft, nhưng nhiều công cụ dùng từ thời Windows 7. Nếu Windows từ chối, SyncBeat đi theo đầu ra đang có tiếng.
- **Đồng bộ.** Mỗi bản sao có đầu đọc riêng trên cùng một dòng thời gian, tự bù chênh lệch đồng hồ tối đa 0,2%. Phần đệm bắt đầu ở 30 ms và tăng 20 ms khi hụt, tối đa 150 ms.
- **Nghe không được thì đổi cách.** Nếu Windows báo có tiếng mà loopback chỉ nhận im lặng, SyncBeat chuyển sang nghe mọi chương trình trừ chính nó. Cả hai cách đều im lặng thì ứng dụng đang phát không cho nghe lại, và cửa sổ nói rõ điều này.
- **Rạp** dùng chung đường này. Loa giữa là thiết bị dẫn, hai loa bên nhận phần tiếng riêng của mỗi bên do `cinema.rs` tách ra.

## Tổ chức mã

| Tệp | Nhiệm vụ |
|---|---|
| `src/share.rs` | Gộp đầu ra thành thiết bị, chọn sẵn, quyết định thiết bị nào dẫn. |
| `src/desk.rs` | Toàn bộ ứng dụng, không cần Windows và không cần cửa sổ: phiên phát, âm lượng, bù trễ, nhật ký. |
| `src/engine.rs`, `src/mix.rs` | Dòng thời gian, đổi tần số lấy mẫu, bù trôi, phần đệm, tăng và giảm tiếng êm. |
| `src/cinema.rs` | Tách tiếng hai bên và vị trí loa của Rạp. |
| `src/words.rs` | Hai ngôn ngữ, mọi câu báo trạng thái và tên của thiết bị không có tên riêng. |
| `src/sound.rs`, `src/system.rs` | WASAPI và các lời gọi Windows khác. Chỉ `system.rs` được dùng `unsafe`. |
| `src/ui.rs`, `src/hall.rs`, `src/room.rs`, `src/icon.rs`, `src/window.rs` | Cửa sổ GPUI. |
| `tests/pretend` | Máy tính giả lập, có thiết bị ra vào và Windows tự đổi đầu ra như thật. |

Phần trong `lib.rs` không gọi Windows nên chạy được trong bài kiểm thử. Bàn điều khiển (`Desk`) có luồng riêng, mỗi đầu ra cũng có luồng riêng, nên một thiết bị Bluetooth chậm không làm treo cửa sổ hay thiết bị khác.

## Hai ngôn ngữ

- **Chọn ngôn ngữ.** Lần đầu mở, SyncBeat theo ngôn ngữ hiển thị của Windows: tiếng Việt thì dùng tiếng Việt, còn lại dùng tiếng Anh. Bộ cài cũng theo quy tắc này. Sau đó, SyncBeat nhớ ngôn ngữ đã chọn. Tệp cài đặt của các bản trước 0.8 chưa có mục này nên vẫn là tiếng Việt.
- **Viết câu chữ.** Hai bản dịch luôn đứng cạnh nhau: `l.pick("…", "…")` cho câu cố định, `both!(l, "…", "…")` cho câu có giá trị bên trong. Thêm một câu thì phải viết đủ cả hai.
- **Tên thiết bị** có thể là số nhiều (AirPods), nên không viết câu tiếng Anh nào bắt đầu bằng tên rồi tới “is”.
- **Thiết bị không có tên riêng** mang dấu `~pc`, `~wired` hoặc `~nameless` ở bên trong. `words::name` đổi dấu đó thành chữ khi hiển thị, nên đổi ngôn ngữ khi đang phát thì tên cũng đổi theo.

## Biên dịch và đóng gói

Công cụ cần có và các lệnh nằm trong mục “Build from source” của [README.md](../README.md#dev). Windows SDK phải có `fxc.exe` và `rc.exe`.

- `$hide` giữ tên tài khoản Windows của máy biên dịch khỏi tệp phát hành.
- `.cargo/config.toml` gộp thư viện C của MSVC vào tệp chạy, nên người dùng không cần cài Visual C++ Redistributable.
- Số phiên bản nằm trong `Cargo.toml`, `qa/Cargo.toml`, ở đầu `installer.nsi`, `THIRD-PARTY.txt` và hai tệp hướng dẫn.

## Kiểm thử

| Lệnh | Kiểm tra gì |
|---|---|
| `cargo test --locked` | Quy tắc chọn thiết bị, các phiên phát trên máy giả lập, câu chữ ở cả hai ngôn ngữ, xử lý tín hiệu. |
| `cargo test --locked --test soak -- --ignored --nocapture` | Một giờ nhạc với đồng hồ lệch, ở bốn tần số lấy mẫu. |
| `cargo test --locked --test device -- --ignored --nocapture --test-threads=1` | Đầu ra thật của máy. Phát một tiếng ở −80 dBFS, tai không nghe được. Không đổi âm lượng hay đầu ra chính. |
| `cargo run --locked` trong thư mục `qa` | Cửa sổ thật với chuột và bàn phím, ở cả hai ngôn ngữ, trên máy giả lập. |

Khi sửa đường âm thanh, hãy chạy cả `soak` và `device`. Thiết bị Bluetooth thật vẫn phải thử bằng tay, các bước nằm trong [Kiem-thu.txt](../Kiem-thu.txt).

## Khi có báo lỗi

Tệp `%LOCALAPPDATA%\SyncBeat\log.txt` ghi thiết bị theo số thứ tự, kèm loại kết nối (`BTHENUM/3` là tai nghe Bluetooth, `BTHHFENUM/5` là đầu ra gọi điện), mã lỗi của Windows, số lần hụt tiếng và phần đệm. Tệp không có tên thiết bị, tên bài hay âm thanh.
