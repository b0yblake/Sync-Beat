# SyncBeat 0.7.0 • Đánh giá lại và viết lại

Ngày 28/12/2026.

## Kết luận

- **Bản 0.6.0 không nên được phát hành.** Trước khi phát hành, nó chưa chạy với thiết bị Bluetooth nào. Khi được thử với hai tai nghe Bluetooth, nó không phát được và giao diện khó hiểu.
- **Bản 0.7.0 viết lại phần lõi và toàn bộ giao diện.** Người dùng chỉ còn chọn thiết bị rồi bấm **Chia sẻ**.
- **Bản 0.7.0 cũng chưa chạy với thiết bị Bluetooth thật.** Nó đạt mọi bài kiểm tra làm được trên một máy chỉ có loa trong. Trên GitHub, nó chỉ được đăng dưới dạng bản thử (Pre-release). Nó chỉ thành bản chính thức khi các bước thử bằng tay trong [Kiem-thu.txt](Kiem-thu.txt) đã đạt.

## Vì sao 0.6.0 không dùng được

| Người dùng gặp | Nguyên nhân | Trong 0.7.0 |
|---|---|---|
| Nút bấm không có tác dụng | Muốn chia sẻ thì nguồn phải có đúng một ứng dụng đang phát, phải bấm Làm mới, bấm “Cho phép chia sẻ”, và âm lượng mọi thiết bị phải từ 1% đến 40%. Thiếu một điều là nút mờ đi, hoặc báo lỗi rồi dừng. | Chỉ cần chọn từ hai thiết bị. Khi chưa đủ, dòng chữ trên nút nói phải làm gì. |
| Đang phát thì tự dừng | Có thêm ứng dụng phát tiếng, âm lượng Windows tăng 5 điểm hoặc bài nhạc quá to đều dừng tất cả thiết bị. | Không còn quy tắc nào như vậy. Một thiết bị mất kết nối thì các thiết bị khác phát tiếp, và nó tự phát lại khi quay lại. |
| Tai nghe đã kết nối mà không có nhạc | Tai nghe Bluetooth thường có hai đầu ra, một để nghe nhạc và một để gọi điện. Danh sách hiện cả hai mà không phân biệt. | Mỗi thiết bị một dòng, tự dùng đầu ra nghe nhạc. |
| Có tiếng nhưng rất nhỏ | Mỗi lần phát bắt đầu ở mức không quá 15%, và tín hiệu bị chặn ở −24 dBFS. | Phát đúng mức của nguồn. Chỉnh bằng âm lượng Windows của từng thiết bị. |
| Bấm Làm mới thì mất hết lựa chọn | Mỗi lần tìm thiết bị, danh sách và các dấu chọn bị xóa, mọi nút bị khóa. | Thiết bị tự hiện khi kết nối. Không còn nút Làm mới. |
| Quá nhiều nút, chữ khó hiểu | Năm thẻ, nhiều hàng nút, hiện sẵn cả mã tiến trình và bộ đệm. | Hai trang, một nút lớn. Phần chỉnh thêm được ẩn. |

Các bài kiểm tra của 0.6.0 chỉ dùng một loa trong máy và tín hiệu im lặng, nên không phát hiện được điều nào ở trên. Lẽ ra phải có kết quả với tai nghe thật trước khi phát hành.

## Đã thay đổi

- **Bỏ hẳn:** Tệp nhạc, Thử nhịp, Đo bằng mic, chọn nguồn, bước cho phép, nút Làm mới, giới hạn 45 phút và các ngưỡng âm lượng.
- **Chia sẻ:** chọn thiết bị, bấm một nút, mở nhạc. Thiết bị Windows đang phát và hai thiết bị Bluetooth được chọn sẵn.
- **Âm lượng và đồng bộ:** ẩn sau một dòng. Mở ra mới thấy âm lượng, bù trễ và số liệu đồng bộ.
- **Rạp:** giữ lại, chỉ còn hình căn phòng và một nút.
- **Phần lõi:** Windows tự phát tiếng ra một thiết bị, SyncBeat chỉ phát bản sao ra các thiết bị còn lại. Nếu SyncBeat gặp lỗi, vẫn còn một thiết bị có tiếng. Chi tiết nằm trong [ghi chú kỹ thuật](docs/ky-thuat.md).

## Đã kiểm tra

Trên một máy Windows 11 chỉ có loa Realtek:

- 63 bài kiểm thử tự động, phần lớn chạy trên máy tính giả lập: tai nghe Bluetooth ra vào, Windows tự đổi đầu ra, thiết bị mở chậm hoặc từ chối mở.
- Một giờ nhạc ở bốn tần số lấy mẫu với đồng hồ lệch nhau: không hụt tiếng, lệch nhiều nhất 33 µs.
- Đầu ra thật của máy: nghe lại và phát 20 giây, không hụt tiếng.
- Cửa sổ thật với chuột và bàn phím, từ cỡ nhỏ nhất tới toàn màn hình.
- Bộ cài: cài đè lên 0.6.0 khi ứng dụng đang mở, chạy, rồi gỡ. Không sót tệp, lối tắt hay mục đăng ký.

## Chưa kiểm tra

- Tai nghe và loa Bluetooth thật, một hay nhiều thiết bị.
- Từ hai đầu ra thật trở lên cùng lúc.
- Đổi đầu ra chính của Windows từ thiết bị này sang thiết bị khác. Trên máy này mới xác nhận Windows nhận lệnh đổi.
- Rạp với loa thật.
- Máy ngủ rồi thức dậy.

## Giới hạn đã biết

- **Độ trễ của từng loa.** SyncBeat không đo được phần trễ bên trong thiết bị Bluetooth. Nếu các loa đặt chung phòng, phải chỉnh Bù trễ bằng tai.
- **Sóng Bluetooth.** Số thiết bị phát được cùng lúc phụ thuộc vào bộ Bluetooth của máy.
- **Nội dung có bản quyền.** Một số ứng dụng không cho nghe lại tiếng của chúng. SyncBeat nhận ra và báo cho người dùng.
- **Âm lượng.** SyncBeat không giới hạn âm lượng. Thiết bị dùng lần đầu mà đang trên 50% thì được hạ xuống 50%, trừ thiết bị Windows đang phát sẵn. Bản sao luôn bắt đầu bằng cách tăng tiếng dần.
- **Đổi đầu ra chính** dùng một giao diện của Windows không có trong tài liệu chính thức. Nếu Microsoft đổi nó, SyncBeat sẽ đi theo đầu ra đang có tiếng.
- **Chữ ký số.** Bộ cài chưa được ký, nên Windows có thể hiện cảnh báo SmartScreen.
