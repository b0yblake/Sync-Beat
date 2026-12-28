<div align="center">

# SyncBeat

**Phát cùng một bài nhạc ra nhiều tai nghe hoặc loa Bluetooth trên một máy Windows, hoặc xem phim với ba loa.**

Experimental Windows app for playing the same music through several Bluetooth headphones or speakers on one PC, or for watching films with three speakers. Not tested with Bluetooth devices yet. The app and its documents are in Vietnamese.

[Có hợp với bạn không?](#fit) · [Cài đặt](#install) · [Phát bài đầu tiên](#first-song) · [Xem phim với ba loa](#cinema) · [Khi SyncBeat tự dừng](#stops) · [Dành cho lập trình viên](#dev) · [Tài liệu](#docs)

![Trạng thái: thử nghiệm](https://img.shields.io/badge/tr%E1%BA%A1ng%20th%C3%A1i-th%E1%BB%AD%20nghi%E1%BB%87m-orange)
![Phiên bản: 0.6.0](https://img.shields.io/badge/phi%C3%AAn%20b%E1%BA%A3n-0.6.0-555555)
![Nền tảng: Windows 11 x64](https://img.shields.io/badge/n%E1%BB%81n%20t%E1%BA%A3ng-Windows%2011%20x64-0078D4)
![Viết bằng: Rust](https://img.shields.io/badge/vi%E1%BA%BFt%20b%E1%BA%B1ng-Rust-B7410E)

<img src="images/dang-phat.png" alt="Cửa sổ SyncBeat đang phát một tệp nhạc ra một loa. Thanh dưới có đồng hồ và nút Dừng màu đỏ." />

<sub>SyncBeat đang phát một tệp ra một loa. Khi phát, đồng hồ và nút Dừng luôn nằm ở thanh dưới. Ảnh từ bản 0.5.1, chưa có thẻ Rạp.</sub>

</div>

> [!IMPORTANT]
> **Bản 0.6.0 còn là bản thử nghiệm. Chưa có kết quả nghe thử, cũng chưa có kết quả với tai nghe hay loa Bluetooth nào.**
>
> - **Đã kiểm tra trên một máy Windows 11:** 50 bài kiểm thử tự động, việc phát và dừng trên một loa Realtek (chỉ với tín hiệu im lặng), đường âm thanh của Rạp trên chính loa đó, cùng việc cài, mở và gỡ ứng dụng.
> - **Chưa kiểm tra:** tai nghe và loa Bluetooth, Rạp với ba loa thật, phát ra hai thiết bị trở lên và độ khớp giữa chúng, chế độ Âm thanh Windows, Đo bằng mic, máy ngủ rồi thức dậy, thiết bị mất kết nối khi đang phát.
> - **SyncBeat không bảo vệ thính giác hay tai nghe.** Chưa ai đo mức âm tại tai. Khi thử, hãy để âm lượng thấp và đừng đeo tai nghe.

<a id="fit"></a>

## SyncBeat có hợp với bạn không?

| SyncBeat làm | SyncBeat không làm |
|---|---|
| Phát một tệp nhạc trên máy ra các tai nghe và loa bạn chọn. Nhận MP3, WAV, FLAC, Ogg Vorbis và một số tệp AAC, M4A. | Không có danh sách phát, tạm dừng hay tua. Mỗi lần phát một tệp, từ đầu bài. |
| Cho chỉnh riêng âm lượng và độ trễ của từng thiết bị. | Không ghép đôi hay kết nối Bluetooth. Bạn làm việc đó trong Windows. |
| Chia sẻ âm thanh của một ứng dụng đang phát sang thiết bị khác. | Không ghi lại âm thanh. Riêng Rạp có nghe mọi tiếng Windows phát ra loa giữa, kể cả thông báo. |
| Dùng ba loa để xem phim: một loa dưới màn hình, hai loa hai bên. | Không tạo ra âm thanh 5.1 thật. |
| Dừng mọi thiết bị khi gặp điều bất thường và hiện lý do. | Không tự phát lại sau khi dừng. |

Bạn cần có:

- Máy Windows 11 x64 (dùng chip Intel hoặc AMD), card đồ họa tương thích Direct3D 11 và đã cài driver.
- Tai nghe hoặc loa đã kết nối với Windows.

Nên biết trước:

- **Mỗi lần phát dài tối đa 45 phút.** Hết giờ, SyncBeat dừng và bạn phải tự bấm phát lại.
- **Tiếng sẽ nhỏ hơn trình phát nhạc thông thường.** SyncBeat giữ tín hiệu ở mức thấp và chỉ phát khi âm lượng Windows của thiết bị không quá 40%.
- **Có lúc dừng nhầm bài bình thường.** Khi cho 60 bài MP3 chọn ngẫu nhiên chạy qua bộ kiểm tra tín hiệu, 9 bài bị dừng giữa chừng.
- **Chưa rõ dùng được bao nhiêu thiết bị cùng lúc.** Ứng dụng không đặt giới hạn, nhưng đến nay mới chạy với một thiết bị.
- **Rạp phát to hơn và không có các giới hạn trên.** Chế độ này chỉ dành cho loa đặt trong phòng. Đừng đeo tai nghe khi dùng Rạp.

<a id="install"></a>

## Cài đặt

1. Mở [trang Releases](https://github.com/b0yblake/Sync-Beat/releases) và tải `SyncBeat-Setup-0.6.0-x64.exe`. Nếu chưa thấy tệp này ở đó, bạn có thể [tự tạo bộ cài](#build) từ mã nguồn.
2. Đóng SyncBeat bản cũ nếu đang mở. Sau đó mở tệp vừa tải và làm theo các bước trên màn hình.
3. Mở **SyncBeat** từ Start menu.

Bộ cài không cần quyền quản trị và chỉ cài cho tài khoản Windows đang dùng.

> [!WARNING]
> Bộ cài chưa có chữ ký số, nên Windows có thể hiện cảnh báo SmartScreen. Chỉ mở tệp tải từ trang Releases ở trên hoặc do chính bạn tạo, rồi chọn **More info** và **Run anyway**. Muốn chắc tệp tải về không bị thay đổi, chạy `Get-FileHash SyncBeat-Setup-0.6.0-x64.exe` trong PowerShell và so với mã SHA-256 ở đầu [Kiem-thu.txt](../Kiem-thu.txt).

Bản 0.6.0 thêm chế độ Rạp và sửa lỗi thiết bị khởi động chậm bị dừng ngay khi bấm phát. Có thể cài đè lên bản cũ, các mức đã lưu được giữ lại. Xem mục “Thay đổi trong 0.6.0” trong [Bao-cao-0.6.md](../Bao-cao-0.6.md).

<a id="first-song"></a>

## Phát bài đầu tiên

Khi thử lần đầu, đừng đeo tai nghe. Hãy thử từng thiết bị một, rồi mới chọn nhiều thiết bị cùng lúc.

1. Kết nối tai nghe hoặc loa với Windows qua Bluetooth. Nút **Bluetooth Windows** trong SyncBeat mở trang cài đặt này.
2. Đặt âm lượng Windows của từng thiết bị ở mức thấp, trong khoảng 1% đến 40%. Mục này nằm ở Settings > System > Sound. SyncBeat không phát nếu âm lượng cao hơn 40% hoặc đang tắt tiếng.
3. Đóng các ứng dụng khác đang phát âm thanh.
4. Trong SyncBeat, bấm **Làm mới** để tìm lại thiết bị.
5. Ở thẻ **Tệp nhạc**, bấm **Mở tệp…** và chọn một bài.
6. Bấm **+ Chọn** ở đầu ra muốn phát. Đầu ra là tai nghe hoặc loa mà Windows đang nhận. Đọc kỹ tên để không phát nhầm ra loa khác.
7. Bấm **Phát nhạc**. Thiết bị Bluetooth có thể cần vài giây để sẵn sàng, SyncBeat chờ tối đa 5 giây rồi mới phát. Âm lượng trong SyncBeat bắt đầu ở mức không quá 15%. Khi nhạc đang chạy, dùng nút **−** và **+** để chỉnh từ từ.
8. Muốn dừng, bấm **Dừng** hoặc nhấn `Esc` khi cửa sổ SyncBeat đang ở phía trước. Tiếng có thể vang thêm một lúc.

Nếu có tiếng lạ, hãy tháo tai nghe, dừng SyncBeat và dừng cả các ứng dụng khác đang phát.

<a id="sync"></a>

## Khi các thiết bị lệch nhau

| Công cụ | Cách dùng |
|---|---|
| **Bù trễ** | Làm một thiết bị phát muộn hơn, từ 0 đến 600 ms (0,6 giây). Tăng mức này ở thiết bị đang phát sớm. Nút − và + đổi 1 ms, giữ `Shift` đổi 20 ms. |
| **Thử nhịp** | Phát một tiếng ngắn mỗi giây trong 10 giây, để bạn nghe độ lệch và chỉnh Bù trễ. |
| **Đo bằng mic** | Dùng mic của máy để đo độ lệch giữa ít nhất hai thiết bị, rồi đề xuất mức bù để bạn áp dụng. Đặt các thiết bị cách đều mic. |
| **Căn lại** | Đưa các đầu ra về đúng vị trí chung trong bài. Nút này hiện cạnh nút Dừng khi đang phát. |

Trước khi dùng Thử nhịp hoặc Đo bằng mic, hãy tháo tai nghe và xác nhận trong ứng dụng. SyncBeat nhớ mức bù của từng thiết bị cho lần sau.

<a id="cinema"></a>

## Xem phim với ba loa

<img src="images/rap.png" alt="Thẻ Rạp của SyncBeat. Hình vẽ căn phòng nhìn từ sau ghế: một loa dưới màn hình, một loa bên trái và một loa bên phải đang sáng theo mức tiếng. Bên dưới là ba thẻ điều chỉnh của từng loa." />

<sub>Thẻ Rạp khi đang bật. Ảnh chụp với ba loa giả lập.</sub>

Trong chế độ **Rạp**, Windows phát phim thẳng ra loa giữa, nên lời thoại luôn nằm dưới màn hình. SyncBeat chỉ đưa sang hai loa bên phần tiếng riêng của bên trái và bên phải. Nếu SyncBeat dừng, phim vẫn có tiếng.

1. Kết nối các loa trong Bluetooth Windows, rồi mở thẻ **Rạp**. Có hai loa vẫn dùng được, khi đó để trống một bên.
2. Xem loa nào đang đứng ở đâu. Muốn đổi, bấm vào loa trong hình, kéo sang vị trí khác, hoặc bấm **Đổi trái ↔ phải**.
3. Chọn loa giữa làm đầu ra của Windows. Nếu chưa đúng, thẻ **Giữa** báo bằng chữ đỏ.
4. Kiểm tra tên từng thiết bị rồi xác nhận đều là loa. Bấm **Nghe thử** để biết loa nào đang ở đâu.
5. Bấm **Bật Rạp**, mở phim, rồi tăng dần từ mức nhỏ. Loa giữa chỉnh bằng âm lượng Windows, hai loa bên chỉnh trong SyncBeat.

Hai loa bên phát sau loa giữa khoảng 0,1 giây trên máy đã thử, và mỗi loa Bluetooth có thêm độ trễ riêng. Nếu nghe như tiếng vọng, hãy giảm âm lượng hai bên hoặc đổi loa ở giữa. Các lưu ý khác nằm ở mục “Chế độ Rạp cho ba loa” trong [Huong-dan.txt](../Huong-dan.txt).

<a id="stops"></a>

## Khi SyncBeat tự dừng

Mục này nói về các chế độ ngoài Rạp. SyncBeat dừng mọi đầu ra cùng lúc và hiện lý do bằng chữ đỏ ở góc dưới bên trái. Hãy tháo tai nghe trước, rồi xử lý theo bảng này. Đừng tăng âm lượng để vượt cảnh báo.

| Dòng chữ đỏ có nội dung | Vì sao | Cách xử lý |
|---|---|---|
| “có ứng dụng khác đang phát” hoặc “có ứng dụng khác trên đầu ra” | Một ứng dụng khác dùng cùng tai nghe hoặc loa, kể cả khi chưa phát tiếng. | Đóng ứng dụng đó, rồi phát lại. |
| “Hạ âm lượng Windows của từng thiết bị” hoặc “Thiết bị đang tắt tiếng” | Âm lượng Windows của một thiết bị cao hơn 40%, bằng 0 hoặc đang tắt. | Đặt trong khoảng 1% đến 40%, rồi phát lại. |
| “Không xác minh được âm lượng” hoặc “Âm lượng Windows tăng từ 5 điểm phần trăm” | Âm lượng Windows đổi trong lúc phát: tăng từ 5 điểm phần trăm (ví dụ 20% lên 25%), vượt 40%, về 0 hoặc bị tắt tiếng. | Kiểm tra lại âm lượng, rồi phát lại. Khi đang phát, chỉ chỉnh âm lượng trong SyncBeat. |
| “Nguồn quá lớn”, “Phát hiện âm đơn tần mạnh” hoặc “Nguồn có thành phần một chiều lớn” | Bài có đoạn quá to hoặc tín hiệu lạ. Cũng có thể SyncBeat nhận nhầm một bài bình thường. | Chọn bài khác. |
| “Mức RMS cao kéo dài” hoặc “Năng lượng tín hiệu cao” | Âm lượng trong SyncBeat đang cao so với bài nhạc. | Phát lại với âm lượng trong SyncBeat thấp hơn. |
| “Chưa sẵn sàng sau 5 giây” | Thiết bị có số trong thông báo chưa bắt đầu nhận âm thanh. | Kết nối lại thiết bị đó, bấm **Làm mới** rồi chọn lại. |
| “Mất luồng âm thanh”, “Đã ngắt thiết bị”, “Luồng âm thanh bị gián đoạn” hoặc “Một đầu ra ngừng nhận dữ liệu” | Thiết bị mất kết nối, hoặc máy đang quá tải. | Kết nối lại trong Windows, bấm **Làm mới** rồi chọn lại thiết bị. |
| “Không thể xác minh hoặc đọc nguồn âm thanh” | Tệp hỏng hoặc có phần không đọc được. | Chọn tệp khác. |
| “Đã hết thời gian phiên” | Đã phát đủ 45 phút. | Nghỉ, rồi bấm **Phát nhạc** nếu muốn nghe tiếp. |

- Khi phát lại, bài chạy từ đầu.
- “Thiết bị 2” là đầu ra thứ hai trong số đã chọn, đếm từ trên xuống. Ở chế độ Âm thanh Windows, nguồn được đếm trước.
- Nếu chỉ thấy “SyncBeat đã dừng” và không có chữ đỏ, bài đã hết hoặc bạn vừa bấm Dừng.
- Gặp dòng khác, xem mục “Theo dõi và xử lý sự cố” trong [Bao-cao-0.6.md](../Bao-cao-0.6.md). Vẫn chưa rõ thì báo tại [GitHub Issues](https://github.com/b0yblake/Sync-Beat/issues).

<a id="windows-audio"></a>

## Phát âm thanh từ ứng dụng khác

Chế độ **Âm thanh Windows** lấy âm thanh của một ứng dụng, ví dụ trình phát nhạc, rồi phát thêm ra các đầu ra khác. Chế độ này chưa được thử trên máy thật.

- Ứng dụng gốc vẫn phát thẳng qua Windows, ngoài các giới hạn của SyncBeat. Nút **Dừng** chỉ dừng các bản sao, nên bạn phải dừng cả ứng dụng gốc.
- Nguồn phải là đầu ra đang có đúng một ứng dụng phát. Mọi tiếng của ứng dụng đó đều được chia sẻ, kể cả quảng cáo hay thẻ khác của trình duyệt.
- Bản sao có thể đến muộn hơn tiếng gốc dù Bù trễ là 0 ms. Khi đó, nên dùng **Tệp nhạc**.

Các bước nằm ở mục “Chia sẻ từ một ứng dụng Windows” trong [Huong-dan.txt](../Huong-dan.txt).

<a id="data"></a>

## Dữ liệu trên máy và gỡ cài đặt

- **Nơi lưu:** thư mục `%LOCALAPPDATA%\SyncBeat`. Nút **Nhật ký** mở thư mục này sau lần phát đầu tiên.
- **Cài đặt** (`levels.json`): âm lượng và mức bù của từng đầu ra, kèm mã thiết bị của Windows. Với Rạp còn có tên và vị trí của từng loa.
- **Nhật ký** (`sessions.csv`): số liệu kỹ thuật và lý do dừng, không có tên bài, tên thiết bị hay âm thanh. SyncBeat không gửi nhật ký ra ngoài.
- **Mic:** âm thanh thu khi đo chỉ nằm trong bộ nhớ, không ghi ra tệp.
- **Rạp:** tiếng nghe từ loa giữa chỉ đi qua bộ nhớ để phát ra hai bên, không ghi ra tệp.
- **Gỡ ứng dụng:** vào Settings > Apps của Windows. Các tệp trên được giữ lại, bạn có thể tự xóa sau khi đóng SyncBeat.

<a id="dev"></a>

## Dành cho lập trình viên

SyncBeat viết bằng Rust. Cửa sổ dùng GPUI Kit và Direct3D 11, âm thanh dùng CPAL và WASAPI, giải mã tệp dùng Symphonia. Phiên bản thư viện nằm trong [Cargo.toml](../Cargo.toml).

<a id="build"></a>

### Biên dịch và đóng gói

Cần có trên Windows:

- Rust stable MSVC từ 1.100.1
- Visual Studio 2022 với Desktop development with C++
- Windows SDK có `fxc.exe` trong thư mục `bin`
- NSIS 3 (`winget install NSIS.NSIS`)

Mở PowerShell và tải mã nguồn về:

```powershell
git clone https://github.com/b0yblake/Sync-Beat.git
cd Sync-Beat
```

Rồi dán cả khối này:

```powershell
cargo test --locked --release
cargo test --locked --release --test soak -- --ignored --nocapture
$hide = "--remap-path-prefix=$env:USERPROFILE\.cargo\registry\src=crates"
cargo build --locked --profile compact --config "target.x86_64-pc-windows-msvc.rustflags=['$hide']"
Copy-Item target/compact/syncbeat.exe SyncBeat.exe
& "${env:ProgramFiles(x86)}\NSIS\makensis.exe" installer.nsi
```

Hai dòng đầu chạy 50 bài kiểm thử tự động và một bài mô phỏng một giờ với bốn đầu ra. Bốn dòng sau tạo `SyncBeat.exe`, rồi đóng gói thành `SyncBeat-Setup-0.6.0-x64.exe` trong thư mục dự án. Nếu một dòng báo lỗi, đừng dùng bộ cài tạo ra sau đó.

- `$hide` giữ tên tài khoản Windows của bạn không lọt vào tệp chạy.
- [.cargo/config.toml](../.cargo/config.toml) gộp thư viện C của MSVC vào tệp chạy, nên người dùng không cần cài Visual C++ Redistributable.
- Nếu máy có đặt biến `CARGO_TARGET_DIR`, đường dẫn ở dòng `Copy-Item` sẽ khác.
- Git bỏ qua mọi tệp `.exe`, nên bộ cài không nằm trong kho mã.

### Các phép kiểm tra khác

| Lệnh | Kiểm tra gì |
|---|---|
| `cargo test --locked --release --test device -- --ignored` | Phát và dừng trên đầu ra thật, chỉ gửi im lặng. Cần một đầu ra Windows ở mức 1–40% và không có ứng dụng khác đang phát. |
| `cargo run --release --locked --example check_decode -- path/to/local.wav` | Giải mã một tệp mà không phát ra loa. Chỉ dùng tệp tin cậy. |
| `cargo run --locked` trong thư mục `qa` | Bố cục cửa sổ, nút Dừng, phím `Esc` và việc đổi chỗ loa trong Rạp, với thiết bị giả lập. |

Khi sửa phần xử lý âm thanh, hãy chạy lại bài mô phỏng một giờ và bài trên đầu ra thật. Những việc còn phải thử trên máy thật nằm ở mục “Bằng chứng và điều kiện trước khi dùng rộng rãi” trong [Bao-cao-0.6.md](../Bao-cao-0.6.md).

### Tổ chức mã

Âm thanh đi lần lượt qua `media.rs` (tệp nhạc) hoặc `process_audio.rs` (ứng dụng khác), rồi `ingress.rs`, `engine.rs`, `safety.rs`, `windows.rs` và tới từng đầu ra. Rạp đi đường riêng: `theater.rs` nghe đầu ra của loa giữa, `cinema.rs` tách phần tiếng cho hai loa bên.

<details>
<summary><b>Nhiệm vụ của từng tệp</b></summary>

| Tệp | Nhiệm vụ |
|---|---|
| [src/main.rs](../src/main.rs), [src/lib.rs](../src/lib.rs) | Điểm khởi động, chỉ cho một cửa sổ SyncBeat chạy. `lib.rs` gom phần không cần thiết bị âm thanh để kiểm thử riêng. |
| [src/ui.rs](../src/ui.rs), [src/panel.rs](../src/panel.rs) | Cửa sổ và nút bấm. Điều kiện được phép phát, giới hạn chỉnh và lịch cập nhật giao diện. |
| [src/hall.rs](../src/hall.rs), [src/room.rs](../src/room.rs) | Thẻ Rạp và hình vẽ căn phòng. |
| [src/cinema.rs](../src/cinema.rs) | Phần của Rạp không cần Windows: tách tiếng hai bên, vị trí các loa, giới hạn đỉnh. |
| [src/theater.rs](../src/theater.rs) | Rạp trên đầu ra thật: nghe loa giữa, phát ra hai loa bên, tự nối lại khi mất loa. |
| [src/media.rs](../src/media.rs) | Mở tệp ở chế độ chỉ đọc và giải mã. |
| [src/process_audio.rs](../src/process_audio.rs) | Thu âm thanh của một ứng dụng và các tiến trình con. |
| [src/ingress.rs](../src/ingress.rs) | Kiểm tra tín hiệu trước khi đưa vào phần đồng bộ. Các ngưỡng dừng theo nội dung nằm ở đây. |
| [src/engine.rs](../src/engine.rs) | Đồng hồ chung, bù trễ và đổi tần số lấy mẫu cho từng đầu ra. |
| [src/safety.rs](../src/safety.rs) | Giới hạn mức đầu ra, quy tắc âm lượng Windows, thời hạn phiên và khóa chung khi có lỗi. |
| [src/windows.rs](../src/windows.rs) | Dò thiết bị, mở luồng âm thanh, chờ mọi đầu ra sẵn sàng và giám sát từng phiên. |
| [src/endpoint.rs](../src/endpoint.rs) | Theo dõi âm lượng và các phiên âm thanh trên từng đầu ra. |
| [src/probe.rs](../src/probe.rs) | Tiếng dùng cho Thử nhịp và phép đo độ trễ bằng mic. |
| [src/prefs.rs](../src/prefs.rs), [src/logbook.rs](../src/logbook.rs), [src/usage.rs](../src/usage.rs) | Cài đặt từng thiết bị, nhật ký phiên, số liệu CPU và RAM. |
| [tests](../tests/), [examples](../examples/), [qa](../qa/) | Bài kiểm thử, công cụ kiểm tra giải mã và bài kiểm tra giao diện. |

</details>

<a id="docs"></a>

## Tài liệu

| Tệp | Nội dung |
|---|---|
| [Huong-dan.txt](../Huong-dan.txt) | Hướng dẫn sử dụng đầy đủ, gồm chia sẻ từ ứng dụng khác, chế độ Rạp và căn chỉnh. |
| [Bao-cao-0.6.md](../Bao-cao-0.6.md) | Các thay đổi và lỗi đã sửa, ngưỡng dừng, cách đọc nhật ký và phần chưa kiểm chứng. |
| [Kiem-thu.txt](../Kiem-thu.txt) | Kết quả kiểm thử. |
| [README.md](../README.md) | Ghi chú biên dịch và cách so sánh mức dùng tài nguyên. |

## Giấy phép

Dự án chưa có tệp giấy phép cho mã nguồn của mình. Giấy phép của các thành phần bên thứ ba nằm trong [THIRD-PARTY.txt](../THIRD-PARTY.txt).
