<div align="center">

# SyncBeat

**Nghe cùng một bản nhạc trên hai hay nhiều tai nghe, loa Bluetooth, từ một máy Windows.**

Plays the sound of one Windows 11 PC on several Bluetooth headphones or speakers at the same time. Experimental, no results with real Bluetooth devices yet. The app is in Vietnamese.

[Cách dùng](#first-song) · [Cài đặt](#install) · [Xem phim với ba loa](#cinema) · [Khi có trục trặc](#trouble) · [Nên biết](#notes) · [Dành cho lập trình viên](#dev)

![Trạng thái: thử nghiệm](https://img.shields.io/badge/tr%E1%BA%A1ng%20th%C3%A1i-th%E1%BB%AD%20nghi%E1%BB%87m-orange)
![Phiên bản: 0.7.0](https://img.shields.io/badge/phi%C3%AAn%20b%E1%BA%A3n-0.7.0-555555)
![Nền tảng: Windows 11 x64](https://img.shields.io/badge/n%E1%BB%81n%20t%E1%BA%A3ng-Windows%2011%20x64-0078D4)
![Viết bằng: Rust](https://img.shields.io/badge/vi%E1%BA%BFt%20b%E1%BA%B1ng-Rust-B7410E)

<img src="images/dang-phat.png" width="430" alt="Cửa sổ SyncBeat đang phát nhạc ra hai tai nghe. Mỗi tai nghe là một dòng có dấu chọn. Phía dưới có dòng chữ Đang phát trên 2 thiết bị và nút Dừng chia sẻ." />

<sub>Đang phát ra hai tai nghe. Ảnh chụp với thiết bị giả lập.</sub>

</div>

> [!IMPORTANT]
> **Bản 0.7.0 là bản thử nghiệm và chưa có kết quả với tai nghe hay loa Bluetooth thật.** Giao diện và phần lõi được viết lại vì bản 0.6.0 không phát được ra hai tai nghe Bluetooth. Phần đã kiểm tra và chưa kiểm tra nằm trong [Bao-cao-0.7.md](../Bao-cao-0.7.md).

| SyncBeat làm | SyncBeat không làm |
|---|---|
| Phát tiếng của máy ra mọi thiết bị bạn chọn, dù nhạc mở trong trình duyệt hay ứng dụng khác. | Không ghép đôi Bluetooth. Bạn làm việc đó trong Windows. |
| Cho mỗi thiết bị một mức âm lượng riêng. | Không tự đo độ trễ của từng loa. |
| Tự phát lại khi một thiết bị mất kết nối rồi quay lại. | Không phát được nội dung mà ứng dụng gốc chặn, ví dụ một số phim có bản quyền. |
| Dùng hai hoặc ba loa để xem phim trong trang Rạp. | Không tạo ra âm thanh 5.1 thật. |

<a id="first-song"></a>

## Cách dùng

1. Kết nối các tai nghe hoặc loa với Windows.
2. Mở SyncBeat và chọn từ hai thiết bị trở lên. Nếu có đúng hai thiết bị Bluetooth, cả hai đã được chọn sẵn.
3. Bấm **Chia sẻ**, rồi mở nhạc như bình thường.

Khi đang phát, bạn có thể thu nhỏ cửa sổ, hoặc bấm vào một thiết bị để thêm hay bớt. Nghe xong, bấm **Dừng chia sẻ** hoặc đóng cửa sổ. Nhạc vẫn phát tiếp ở một thiết bị.

Muốn chỉnh âm lượng từng thiết bị, mở **Âm lượng và đồng bộ** ở phía dưới. Trong đó có **Bù trễ**, chỉ cần khi các loa đặt chung phòng và nghe như bị vọng: tăng bù trễ của loa phát sớm hơn, đến khi hết vọng.

<a id="install"></a>

## Cài đặt

Bạn cần máy Windows 11 x64 (chip Intel hoặc AMD).

1. Mở [trang của bản thử 0.7.0](https://github.com/b0yblake/Sync-Beat/releases/tag/v0.7.0) và tải `SyncBeat-Setup-0.7.0-x64.exe` ở mục **Assets**.
2. Mở tệp vừa tải và bấm **Cài đặt**. Bộ cài không cần quyền quản trị, tự đóng SyncBeat nếu đang mở và cài đè lên bản cũ.

> [!WARNING]
> Bộ cài chưa có chữ ký số, nên Windows có thể hiện cảnh báo SmartScreen. Chỉ mở tệp tải từ trang ở trên hoặc do chính bạn [tự tạo](#dev), rồi chọn **More info** và **Run anyway**. Muốn chắc tệp không bị thay đổi, chạy `Get-FileHash SyncBeat-Setup-0.7.0-x64.exe` trong PowerShell và so với mã SHA-256 trong [Kiem-thu.txt](../Kiem-thu.txt).

<a id="cinema"></a>

## Xem phim với hai hoặc ba loa

<div align="center">

<img src="images/rap.png" width="430" alt="Trang Rạp của SyncBeat. Hình căn phòng nhìn từ sau ghế, có một loa dưới màn hình và hai loa hai bên. Phía dưới là thanh âm lượng và bù trễ của từng loa." />

<sub>Trang Rạp khi mở phần Âm lượng và đồng bộ. Ảnh chụp với thiết bị giả lập.</sub>

</div>

1. Kết nối các loa với Windows, rồi mở trang **Rạp**.
2. Loa tự vào chỗ trong hình. Bấm vào một loa để đổi, hoặc kéo sang chỗ khác.
3. Bấm **Bật Rạp**, rồi mở phim.

Lời thoại nằm ở loa giữa. Hai loa bên chỉ phát phần tiếng riêng của từng bên, nên im lặng ở đoạn chỉ có lời thoại.

<a id="trouble"></a>

## Khi có trục trặc

Dòng chữ ngay trên nút lớn cho biết điều gì đang xảy ra.

| Bạn thấy | Cách xử lý |
|---|---|
| “… đã ngắt kết nối. Sẽ tự phát lại khi kết nối lại.” | Bật lại thiết bị, hoặc kết nối lại trong cài đặt Bluetooth của Windows. Không cần bấm gì trong SyncBeat. |
| “Chưa mở được …. Đang thử lại…” | Tắt rồi bật lại thiết bị đó. Đóng ứng dụng khác nếu nó đang dùng riêng thiết bị. |
| “… đang tắt tiếng.” | Bấm **Bật tiếng**. |
| “Ứng dụng đang phát không cho chia sẻ tiếng.” | Thử ứng dụng hoặc trình duyệt khác. Thường gặp với phim có bản quyền. |
| Không thấy tai nghe trong danh sách | Kiểm tra trong cài đặt Bluetooth của Windows xem tai nghe đã kết nối chưa. |
| Tiếng bỗng rè và nhỏ | Có ứng dụng đang dùng mic của tai nghe. Đóng ứng dụng đó hoặc chọn mic khác. |
| Tiếng ngắt quãng | Đặt thiết bị gần máy hơn, hoặc tắt bớt thiết bị Bluetooth khác. |

Vẫn không được thì báo tại [GitHub Issues](https://github.com/b0yblake/Sync-Beat/issues), kèm tệp `log.txt` trong thư mục `%LOCALAPPDATA%\SyncBeat`. Tệp này không ghi tên thiết bị, tên bài hay âm thanh.

<a id="notes"></a>

## Nên biết

- **Để âm lượng nhỏ trước khi đeo tai nghe.** SyncBeat không giới hạn âm lượng. Khi dùng một thiết bị lần đầu mà âm lượng đang trên 50%, SyncBeat hạ xuống 50%, trừ thiết bị Windows đang phát sẵn.
- **Đầu ra chính của Windows có thể đổi.** Khi cần, SyncBeat chuyển nó sang một thiết bị bạn đã chọn. Dừng chia sẻ thì Windows vẫn phát ra thiết bị đó.
- **Tự dừng sau 30 phút không có tiếng.**
- **Dữ liệu ở lại trên máy.** SyncBeat không ghi âm và không gửi gì qua mạng. Cài đặt và nhật ký nằm trong `%LOCALAPPDATA%\SyncBeat` và bị xóa khi gỡ ứng dụng trong Settings > Apps.

<a id="dev"></a>

## Dành cho lập trình viên

SyncBeat viết bằng Rust. Cửa sổ dùng GPUI Kit, âm thanh dùng WASAPI. Windows tự phát tiếng ra một thiết bị, SyncBeat nghe lại thiết bị đó rồi phát bản sao ra các thiết bị còn lại.

```powershell
git clone https://github.com/b0yblake/Sync-Beat.git
cd Sync-Beat
cargo test --locked
cargo run --locked --release
```

Bạn cần Rust stable MSVC từ 1.100.1, Visual Studio 2022 với Desktop development with C++ và Windows SDK. Cách tạo bộ cài, tổ chức mã và các bài kiểm thử khác nằm trong [README.md](../README.md).

| Tệp | Nội dung |
|---|---|
| [Huong-dan.txt](../Huong-dan.txt) | Hướng dẫn cho người dùng, đi kèm bộ cài. |
| [README.md](../README.md) | Cách hoạt động, tổ chức mã, đóng gói và kiểm thử. |
| [Bao-cao-0.7.md](../Bao-cao-0.7.md) | Vì sao viết lại, phần đã kiểm tra và chưa kiểm tra. |
| [Kiem-thu.txt](../Kiem-thu.txt) | Các bước thử với thiết bị Bluetooth thật và kết quả kiểm thử. |

## Giấy phép

Dự án chưa có tệp giấy phép cho mã nguồn của mình. Giấy phép của các thành phần bên thứ ba nằm trong [THIRD-PARTY.txt](../THIRD-PARTY.txt).
