<div align="center">

<img src="docs/images/hero.vi.jpg" alt="SyncBeat. Một máy tính, hai tai nghe, cùng bài hát. Cửa sổ ứng dụng cho thấy hai tai nghe đang phát cùng lúc." />

# SyncBeat

**Nghe cùng nhau. SyncBeat phát tiếng của một máy Windows ra hai hay nhiều tai nghe, loa Bluetooth cùng lúc.**

[English](README.md) · Tiếng Việt

[![Bản mới nhất](https://img.shields.io/github/v/release/b0yblake/Sync-Beat?label=b%E1%BA%A3n%20m%E1%BB%9Bi%20nh%E1%BA%A5t&color=00786b)](https://github.com/b0yblake/Sync-Beat/releases/latest)
![Nền tảng: Windows 11 x64](https://img.shields.io/badge/n%E1%BB%81n%20t%E1%BA%A3ng-Windows%2011%20x64-0078D4)
![Viết bằng Rust](https://img.shields.io/badge/vi%E1%BA%BFt%20b%E1%BA%B1ng-Rust-B7410E)
[![Giấy phép: MIT](https://img.shields.io/badge/gi%E1%BA%A5y%20ph%C3%A9p-MIT-6F42C1)](LICENSE)

### [⬇ Tải về cho Windows 11](https://github.com/b0yblake/Sync-Beat/releases/latest)

[Bắt đầu](#first-song) · [Hình ảnh](#screenshots) · [Rạp](#cinema) · [Cách hoạt động](#how) · [Hỏi đáp](#questions) · [Khi có trục trặc](#trouble) · [Biên dịch](#dev)

</div>

---

Một máy tính, một bộ phim, hai người đều có tai nghe Bluetooth. Bình thường, Windows chỉ phát ra một tai nghe.

SyncBeat phát ra cả hai. Chọn thiết bị, bấm một nút, rồi mở nhạc hay phim trong ứng dụng bạn vẫn dùng.

- **Dùng ngay tai nghe bạn đang có.** Không cần loại Bluetooth đặc biệt. Tai nghe có dây, thiết bị USB và loa của máy cũng dùng được.
- **Không phải chỉnh gì trong ứng dụng khác.** SyncBeat lấy tiếng mà Windows đang phát, dù từ trình duyệt, ứng dụng nghe nhạc hay trình xem phim.
- **Một nút bấm.** Nếu có đúng hai thiết bị Bluetooth đang kết nối, cả hai đã được chọn sẵn.
- **Mỗi người một mức âm lượng.** Chỉnh thiết bị này không ảnh hưởng thiết bị kia.
- **Tự phát lại.** Một thiết bị mất kết nối thì các thiết bị khác phát tiếp. Khi quay lại, nó tự có tiếng.
- **Nhẹ và riêng tư.** Tải về 3,3 MB, không cần driver, tài khoản hay quyền quản trị. SyncBeat không lên mạng và không ghi âm.

<a id="first-song"></a>

## Bắt đầu

Bạn cần máy Windows 11 64-bit (chip Intel hoặc AMD).

1. **Cài đặt.** Tải `SyncBeat-Setup-0.8.1-x64.exe` từ [bản mới nhất](https://github.com/b0yblake/Sync-Beat/releases/latest) rồi mở tệp.
2. **Kết nối.** Kết nối các tai nghe hoặc loa trong cài đặt Bluetooth của Windows.
3. **Chia sẻ.** Mở SyncBeat, chọn từ hai thiết bị trở lên và bấm **Chia sẻ**. Sau đó mở nhạc như bình thường.

Khi đang phát, bạn có thể thu nhỏ cửa sổ, hoặc bấm vào một thiết bị để thêm hay bớt. Nghe xong, bấm **Dừng chia sẻ** hoặc đóng cửa sổ. Nhạc vẫn phát tiếp ở một thiết bị.

SyncBeat có tiếng Việt và tiếng Anh. Nếu cửa sổ hiện tiếng Anh, bấm **Tiếng Việt** ở góc trên bên phải.

> [!WARNING]
> **Để âm lượng nhỏ trước khi đeo tai nghe.** SyncBeat không giới hạn âm lượng.

> [!NOTE]
> Bộ cài chưa có chữ ký số, nên Windows có thể hiện cảnh báo SmartScreen. Nếu bạn tải từ đúng trang này, chọn **More info** rồi **Run anyway**.

<a id="screenshots"></a>

## Hình ảnh

| Chia sẻ | Âm lượng và đồng bộ | Rạp |
|:---:|:---:|:---:|
| <img src="docs/images/share.vi.png" width="270" alt="Hai tai nghe đã được chọn và đang phát. Nút lớn ở dưới cùng dùng để dừng chia sẻ." /> | <img src="docs/images/mixer.vi.png" width="270" alt="Cùng cửa sổ khi mở phần chỉnh: âm lượng và bù trễ của từng tai nghe." /> | <img src="docs/images/cinema.vi.png" width="270" alt="Căn phòng tối nhìn từ sau ghế, một loa dưới màn hình và mỗi bên một loa." /> |
| Chọn, bấm, nghe. | Ẩn đi cho tới khi cần. | Xếp loa quanh màn hình. |

<sub>Ảnh chụp với thiết bị giả lập.</sub>

<a id="cinema"></a>

## Rạp

Bạn có hai hoặc ba loa Bluetooth? Trang **Rạp** xếp chúng quanh màn hình.

Lời thoại nằm ở loa giữa. Mỗi loa bên chỉ phát phần tiếng riêng của bên đó, nên im lặng ở những đoạn chỉ có lời thoại. Bấm vào một loa trong hình để đổi, hoặc kéo sang chỗ khác, rồi bấm **Bật Rạp** và mở phim.

Hiệu ứng này được tách ra từ phim hai kênh, không phải âm thanh 5.1 thật. Chế độ này còn thử nghiệm và chưa được xác nhận với loa thật, nên [rất mong nhận được phản hồi](https://github.com/b0yblake/Sync-Beat/issues).

<a id="how"></a>

## Cách hoạt động

```mermaid
flowchart TB
    app(["Ứng dụng bất kỳ"]) --> win["Đầu ra chính của Windows"]
    win --> a(["Tai nghe A"])
    win -. "nghe lại" .-> sync["SyncBeat"]
    sync -- "bản sao" --> b(["Tai nghe B"])
    sync -- "bản sao" --> c(["Loa C"])
```

Windows vẫn tự phát ra một thiết bị. SyncBeat nghe lại đầu ra đó và phát bản sao ra các thiết bị còn lại. Nếu SyncBeat gặp lỗi, thiết bị đầu tiên vẫn có tiếng.

Mỗi thiết bị chạy theo đồng hồ riêng, nên để lâu sẽ lệch nhau dần. SyncBeat giữ mọi bản sao trên cùng một dòng thời gian và liên tục chỉnh tốc độ của chúng, ở mức tai không nhận ra. Trong một giờ nhạc mô phỏng với đồng hồ lệch nhau, sau phút đầu tiên các bản sao chỉ lệch dưới 0,05 ms và không hụt tiếng lần nào.

<a id="questions"></a>

## Hỏi đáp

**Dùng được bao nhiêu thiết bị cùng lúc?**<br>
SyncBeat không đặt giới hạn, nhưng bộ Bluetooth của máy thì có. Hai tai nghe cùng lúc đã được xác nhận. Nhiều hơn thì tùy máy.

**Windows 11 đã có Shared audio rồi mà?**<br>
Đúng, nhưng tính năng đó cần hai thiết bị LE Audio và một máy có phần cứng, driver hỗ trợ phát LE Audio ([yêu cầu của Microsoft](https://techcommunity.microsoft.com/blog/windowsosplatform/share-the-moment-listen-together-with-shared-audio/4522401)). SyncBeat dùng các đầu ra âm thanh bình thường của Windows, nên chạy được cả với thiết bị Bluetooth không có LE Audio, tai nghe có dây và thiết bị USB.

**Các thiết bị có phát đúng cùng một lúc không?**<br>
Bản sao phát muộn hơn thiết bị đầu tiên một chút, và mỗi thiết bị Bluetooth có thêm độ trễ riêng mà SyncBeat không đo được. Khi đeo tai nghe thì gần như không ảnh hưởng, vì mỗi người chỉ nghe tai nghe của mình. Nếu các loa đặt chung phòng nghe như bị vọng, mở **Âm lượng và đồng bộ** và tăng bù trễ của loa phát sớm hơn.

**Có dùng được với mọi ứng dụng không?**<br>
SyncBeat chia sẻ những gì Windows phát. Một số ứng dụng không cho chương trình khác nghe tiếng của chúng, thường là với phim có bản quyền. SyncBeat sẽ báo khi gặp trường hợp này.

**Tiếng có bị ghi lại hay gửi đi đâu không?**<br>
Không. Tiếng chỉ đi qua bộ nhớ của máy. Cài đặt và một tệp nhật ký nhỏ nằm trong `%LOCALAPPDATA%\SyncBeat`, và bị xóa khi bạn gỡ ứng dụng.

**SyncBeat thay đổi gì trong Windows?**<br>
Khi cần, SyncBeat chuyển đầu ra chính của Windows sang một thiết bị bạn đã chọn và giữ nguyên ở đó. Thiết bị chia sẻ lần đầu mà đang trên 50% thì được hạ xuống 50%, trừ thiết bị Windows đang phát sẵn. Sau 30 phút không có tiếng, SyncBeat tự dừng.

<a id="trouble"></a>

## Khi có trục trặc

Dòng chữ ngay trên nút lớn luôn cho biết điều gì đang xảy ra.

| Bạn thấy | Cách xử lý |
|---|---|
| “*Tên thiết bị* đã ngắt kết nối. Sẽ tự phát lại khi kết nối lại.” | Bật lại thiết bị, hoặc kết nối lại trong Windows. SyncBeat tự phát tiếp. |
| “Chưa mở được *tên thiết bị*. Đang thử lại…” | Tắt rồi bật lại thiết bị đó. Đóng ứng dụng đang chiếm riêng thiết bị, nếu có. |
| “*Tên thiết bị* đang tắt tiếng.” | Bấm **Bật tiếng**. |
| “Ứng dụng đang phát không cho chia sẻ tiếng. Hãy thử ứng dụng khác.” | Thử ứng dụng hoặc trình duyệt khác. |
| Không thấy tai nghe trong danh sách | Kiểm tra trong cài đặt Bluetooth của Windows xem tai nghe đã kết nối chưa. |
| Tiếng bỗng rè và nhỏ | Có ứng dụng đang dùng mic của tai nghe. Đóng ứng dụng đó hoặc chọn mic khác. |
| Tiếng ngắt quãng | Đặt thiết bị gần máy hơn, hoặc tắt bớt thiết bị Bluetooth khác. |

Vẫn không được thì [báo lỗi tại đây](https://github.com/b0yblake/Sync-Beat/issues), kèm tệp `log.txt` trong thư mục `%LOCALAPPDATA%\SyncBeat`. Tệp này không ghi tên thiết bị, tên bài hay âm thanh.

<a id="dev"></a>

## Biên dịch từ mã nguồn

SyncBeat viết bằng Rust. Cửa sổ dùng GPUI, âm thanh dùng WASAPI. Bạn cần Rust stable MSVC từ 1.100.1, Visual Studio 2022 với *Desktop development with C++* và Windows SDK.

```powershell
git clone https://github.com/b0yblake/Sync-Beat.git
cd Sync-Beat
cargo test --locked
cargo run --locked --release
```

Cách tạo bộ cài nằm trong [README tiếng Anh](README.md#dev). Các tài liệu khác:

| Tệp | Nội dung |
|---|---|
| [Huong-dan.txt](Huong-dan.txt) | Hướng dẫn cho người dùng, đi kèm bộ cài. Có cả [bản tiếng Anh](User-guide.txt). |
| [docs/ky-thuat.md](docs/ky-thuat.md) | Cách hoạt động, tổ chức mã và các bài kiểm thử. |
| [Kiem-thu.txt](Kiem-thu.txt) | Các bước thử với thiết bị thật và kết quả kiểm thử. |
| [Bao-cao-0.7.md](Bao-cao-0.7.md) | Vì sao viết lại ở bản 0.7.0. |

## Góp ý

Báo lỗi và ý tưởng xin gửi vào [Issues](https://github.com/b0yblake/Sync-Beat/issues). Nếu được, hãy cho biết bạn dùng tai nghe hay loa nào và có chạy tốt không.

## Giấy phép

SyncBeat là phần mềm mã nguồn mở, theo [giấy phép MIT](LICENSE). Bạn được tự do dùng, sửa và chia sẻ lại, miễn là giữ nguyên dòng bản quyền và nội dung giấy phép. Các thành phần bên thứ ba có giấy phép riêng, ghi trong [THIRD-PARTY.txt](THIRD-PARTY.txt).
