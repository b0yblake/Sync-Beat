# SyncBeat 0.6.0 • GPUI Kit, hiệu năng và an toàn âm thanh

**Kết luận phát hành** — Chỉ phù hợp thử nghiệm có kiểm soát trên Windows x64. Mới chạy trên một loa laptop, chưa xác nhận với tai nghe hay loa Bluetooth thật. Chưa đủ căn cứ công bố an toàn cho mọi tai nghe hoặc cho thính giác. Không dùng SyncBeat làm lớp bảo vệ duy nhất. Chưa ký số bộ cài và tệp chạy.

Ưu tiên **Tệp nhạc** với tệp cục bộ tin cậy. Chế độ này cho phép kiểm tra từng bản âm thanh SyncBeat gửi đi. Ở chế độ **Âm thanh Windows**, trình phát gốc vẫn có đường phát trực tiếp. Bấm Dừng trong SyncBeat chỉ dừng các bản sao. Ứng dụng khác cũng có thể phát trực tiếp đến từng tai nghe. Nếu có âm thanh lạ, tháo tai nghe, dừng cả trình phát gốc và SyncBeat, ngắt kết nối nếu cần. Không cố phát lại để vượt cảnh báo.

Chế độ **Rạp** chỉ dành cho loa đặt trong phòng. Các giới hạn dành cho tai nghe không áp dụng ở đó, nên không đeo tai nghe khi dùng Rạp.

## Thay đổi trong 0.6.0

Ngày 28/12/2026. Chạy trên một máy Windows 11 với một loa laptop Realtek. Chưa thử tai nghe hay loa Bluetooth, từ hai đầu ra trở lên, chế độ Âm thanh Windows và đo bằng mic.

- **Thiết bị khởi động chậm bị dừng ngay khi bấm phát.** Bản 0.5.1 tính hạn 250 ms ngay sau khi yêu cầu mở đầu ra, gồm cả thời gian thiết bị khởi động. Đầu ra cần lâu hơn, Bluetooth có thể thuộc loại này, sẽ hỏng ở mọi lần phát. Nay SyncBeat chờ tới khi mọi đầu ra nhận dữ liệu đều trong 250 ms rồi mới mở khóa, tối đa 5 giây. Trong lúc chờ, mọi đầu ra im lặng. Sau khi mở khóa, hạn 250 ms áp dụng như trước. Đã thử bằng cách cố ý làm trễ callback từ 0,3 đến 3 giây trên loa Realtek, chỉ gửi im lặng.
- **Chế độ Rạp cho ba loa.** Windows phát phim thẳng ra loa giữa. SyncBeat nghe lại đầu ra đó qua WASAPI loopback, tách phần tiếng riêng của kênh trái và kênh phải rồi phát ra một loa mỗi bên. Âm thanh không được ghi lại. Nếu SyncBeat dừng, phim vẫn có tiếng ở loa giữa. Đây không phải âm thanh 5.1 thật.
- **Ranh giới an toàn của Rạp.** Mức khởi đầu 15%, ngưỡng Windows 40%, trần −24 dBFS, bộ lọc tín hiệu và giới hạn 45 phút không áp dụng. Rạp chỉ tăng dần trong 0,4 giây, giảm dần trong 20 ms và giữ đỉnh mẫu dưới khoảng −1 dBFS. SyncBeat chỉ phát ra thiết bị mà người dùng đã xác nhận là loa, nhưng không tự kiểm chứng được. Tai nghe bị xác nhận nhầm có thể phát rất to.
- **Độ trễ của loa bên.** Đo trên loa Realtek, loa bên phát sau loa giữa khoảng 104 ms, trong đó khoảng 75 ms thuộc về Windows và driver. Độ trễ riêng của loa Bluetooth chưa đo.

## Giao diện và kiến trúc từ 0.5

Bản này dùng [GPUI Kit của Longbridge](https://github.com/longbridge/gpui-kit) 1.1.0 và GPUI 0.3.0. Đích sử dụng là Windows 11 x64 có đồ họa Direct3D 11. Bản phát hành chỉ bật gpui-pre, không kèm gpui-component, gpui-kit-assets, bộ kiểm thử giao diện, webview hay giao diện egui cũ. Đã kiểm tra đồ thị phụ thuộc Windows và đối chiếu 16 shader Direct3D biên dịch từ mã của thư viện với dữ liệu trong tệp chạy.

- Năm chế độ nằm ở thanh trên. Chọn đầu ra mới hiện phần điều chỉnh của thiết bị đó. Dùng − và + để thay đổi 1 điểm phần trăm hoặc 1 ms. Giữ Shift để đổi 5 điểm hoặc 20 ms. Nút Dừng nằm ngoài vùng cuộn. Esc được bắt ở cấp cửa sổ để vẫn dùng được nếu nút vừa mất tiêu điểm.
- Việc mở tệp và dò thiết bị không chạy trong callback âm thanh. Khi chuyển sang 0.5, mã của bộ đồng bộ, giới hạn, đường thu, phép đo và nhật ký giữ nguyên từng byte so với 0.4. Bộ lọc, giám sát Windows và bộ giải mã đã đổi ở 0.5.1, bước khởi động đầu ra đã đổi ở 0.6.0. Các điều kiện khởi động và xác nhận được kiểm tra trước khi tạo phiên.
- Khi bật **Thông số đồng bộ** trong lúc phát, ứng dụng hiển thị mức dùng CPU và RAM của chính SyncBeat. Chỉ lấy mẫu ở cửa sổ đang hoạt động, tối đa một lần mỗi giây. CPU là chênh lệch tổng thời gian kernel và user chia thời gian thực và số bộ xử lý logic khả dụng. RAM là working set, có thể chứa trang chia sẻ. Giá trị không bao gồm toàn bộ chi phí driver, GPU hoặc dịch vụ âm thanh của Windows. Số liệu tài nguyên chỉ hiện trong giao diện.

## Sửa lỗi sau khi chạy trên Windows 11

Bản 0.5.1, ngày 26/12/2026. Chạy trên một máy Windows 11 với loa Realtek, đầu ra luôn im lặng. Chưa thử tai nghe Bluetooth, từ hai đầu ra trở lên, chế độ Âm thanh Windows và đo bằng mic.

- **Vừa phát đã tự dừng.** Windows báo cả phiên âm thanh do chính SyncBeat tạo, thường đến sau khi đã đăng ký thông báo. Nay bỏ qua phiên mang PID của SyncBeat. Phiên của tiến trình khác vẫn dừng nhóm, kể cả khi chưa phát hoặc không đọc được PID.
- **Chặn nhầm nhạc bình thường.** Các quy tắc cần dấu hiệu kéo dài chờ khoảng 1 giây thay vì 60 ms. Trên 60 bài MP3 đầy đủ chọn ngẫu nhiên từ kho FMA, số bài bị bộ lọc dừng giữa chừng giảm từ 35 xuống 9. Trên 240 đoạn 30 giây, giảm từ 82 xuống 10. Đổi lại, gần 1 giây tín hiệu bất thường kéo dài có thể đã được phát trước khi dừng, vẫn dưới giới hạn đầu ra.
- **Mất cả bài vì một khung MP3.** Symphonia 0.5.5 từ chối một số khung im lặng hợp lệ. Nay bỏ qua gói không giải mã được và đọc tiếp. Nếu hơn 10 giây cuối tệp không giải mã được thì báo lỗi nguồn.
- **Bấm Dừng bị ghi thành lỗi nguồn.** Dừng chủ động nay ghi stopped và không hiện lỗi. Thử nhịp chạy đủ 10 giây cũng không hiện lỗi, nhật ký vẫn ghi timer.
- **Đóng gói trên Windows.** Tệp chạy được biên dịch bằng MSVC và gộp sẵn thư viện C, nên không cần Visual C++ Redistributable. Vỏ bộ cài chuyển sang 32-bit để dùng NSIS chính thức, ứng dụng vẫn là 64-bit.

## Tần suất cập nhật do SyncBeat yêu cầu

| Trạng thái | Lịch của giao diện |
|---|---|
| Đang chờ, quét xong, không có cấu hình cần lưu | Không đặt hẹn giờ định kỳ |
| Đang phát, cửa sổ phía trước | Đọc sự kiện mỗi 500 ms, đồng hồ thay đổi theo giây |
| Đang phát, mở chi tiết | Đọc sự kiện và cập nhật chỉ số tối đa 4 lần mỗi giây |
| Đang phát nền hoặc thu nhỏ | Kiểm tra mỗi giây, bỏ vẽ định kỳ cho đồng hồ và chỉ số, vẫn xử lý kết thúc phiên |
| Đang dò thiết bị | Kiểm tra kết quả mỗi 100 ms, kết thúc khi có kết quả |
| Mở thẻ Rạp, cửa sổ phía trước | Xem có loa mới kết nối hoặc mất kết nối mỗi 2 giây |
| Rạp đang bật, cửa sổ phía trước | Cập nhật mức tiếng của từng loa mỗi 100 ms |
| Lưu thay đổi liên tiếp | Gom thay đổi ít nhất 450 ms trước khi ghi |

Bản 0.4 yêu cầu vẽ lại sau 130 ms trong phiên. Các con số trên chỉ mô tả lịch ứng dụng. Phần nền GPUI và Windows vẫn có thể xử lý VSync, tương tác chuột, bàn phím hoặc vẽ lại theo yêu cầu. Kiểm tra an toàn trong luồng âm thanh độc lập với lịch giao diện. Thao tác Dừng đặt cờ ngay khi giao diện nhận lệnh.

## Dung lượng và giới hạn phép đo

| Tệp chạy Windows x64 | MiB |
|---|---:|
| 0.4 egui | 11.68 |
| 0.5 GPUI Kit, release | 30.41 |
| 0.5 GPUI Kit, compact với ThinLTO | 11.56 |
| 0.5.1 GPUI Kit, compact với ThinLTO, MSVC | 12.40 |
| 0.6.0 GPUI Kit, compact với ThinLTO, MSVC | 12.91 |

Đã đóng gói cấu hình **compact**, tệp SyncBeat.exe của 0.6.0 có 13541888 byte, của 0.5.1 có 13003776 byte, của 0.5.0 có 12126208 byte. Đây là đánh đổi về dung lượng. Trên máy thử mới có số đo sơ bộ, mỗi bản một lần khi đang chờ: 0.5.1 dùng khoảng 1,4% một nhân CPU và 81 MB RAM, bản dựng thử của 0.6.0 dùng khoảng 1,8% ở thẻ Rạp và 94 MB. Chưa đo GPU trên Windows. Không kết luận bản mới nhẹ hơn trên máy đích. Cả hai cấu hình đều giữ mức tối ưu 3 cho mã ứng dụng, ưu tiên giảm kích thước cho thư viện.

**Đo riêng bộ xử lý âm thanh trên Linux.** Bài kiểm tra một giờ mô phỏng bốn đầu ra, không chạy giao diện, Bluetooth hoặc WASAPI. Khi chạy đồng thời hai bản cùng lúc máy đang biên dịch, CPU cộng dồn của tiến trình thử 0.4 là 130,609 giây và 0.5 là 137,617 giây. Môi trường có cạnh tranh tài nguyên. Để kiểm tra lại, đã dùng cùng mã mô phỏng với 90 giây dữ liệu cho mỗi lượt, chạy đan xen năm lượt mỗi bản, Rust 1.93.1 và mức tối ưu 3. Trung vị CPU là 3.2374 giây ở 0.4 và 2.8849 giây ở 0.5. Xem các lượt trong Kiem-thu.txt. Không coi kết quả này là mức tải thực của ứng dụng Windows.

**Kiểm chứng trên máy đích.** Giữ nguyên máy, thiết bị, nội dung nhạc, chế độ nguồn điện và kích thước cửa sổ. So sánh từng phiên bản riêng ở trạng thái chờ, hai hoặc bốn đầu ra, có và không mở chi tiết, sau đó thu nhỏ. Dùng Task Manager để đối chiếu CPU, RAM, GPU. Kiểm tra số lần hụt đệm và căn lại trong sessions.csv. Dừng thử khi có tiếng bất thường.

## Ranh giới kiểm soát

SyncBeat kiểm tra dữ liệu âm thanh số trong tiến trình của mình trước khi trả bộ đệm cho Windows. Ứng dụng không điều khiển sóng vô tuyến, công suất bộ khuếch đại, nhiệt độ màng loa, pin, firmware hay bộ giới hạn của tai nghe. Không có phép đo áp suất âm, điện áp hoặc công suất thực trên từng mẫu tai nghe. Ghép đôi và kết nối vẫn qua Windows. Chỉ sử dụng thiết bị đã xác minh, bỏ ghép đôi nguồn lạ và tắt kết nối đa điểm không cần thiết trên tai nghe.

## Các chốt đã triển khai

Bảng này áp dụng cho Tệp nhạc, Âm thanh Windows, Thử nhịp và Đo bằng mic. Rạp có quy tắc riêng, xem mục “Thay đổi trong 0.6.0”.

| Vị trí | Điều kiện và phản ứng | Giới hạn còn lại |
|---|---|---|
| Chọn tệp | Mở chỉ đọc từ lúc chọn, giữ cùng đối tượng tệp, trên Windows chỉ chia sẻ quyền đọc. Một bộ giải mã tại mỗi thời điểm cho lựa chọn đó. Bấm Bỏ tệp để giải phóng. | Không xác thực nội dung trước khi chọn. Không cô lập hoàn toàn thư viện giải mã. Quyền chia sẻ phụ thuộc hệ thống tệp. |
| Chọn ứng dụng | Yêu cầu xác nhận tên, PID. Đối chiếu thời điểm tạo và tên, giữ handle, kiểm tra còn chạy. Chỉ thu cây tiến trình chỉ định. Không chuyển sang thu hỗn hợp khi lỗi. | Mọi âm thanh của cây tiến trình, kể cả quảng cáo hoặc thẻ khác, có thể lọt vào. Tên và PID không chứng minh nhà phát hành đáng tin cậy. |
| Phiên và đường phát | Kiểm tra ID thiết bị, chặn đầu ra trùng nhau hoặc trùng nguồn. Nguồn phải có đúng PID ngoài SyncBeat được cho phép. Đầu ra phụ phải không có phiên khác đang hoạt động. Đăng ký thông báo khi tiến trình khác tạo phiên mới, dừng nhóm ngay cả khi phiên đó chưa phát. | Việc liệt kê và thông báo có độ trễ. Một phiên cũ có thể đổi trạng thái giữa hai lần kiểm tra. Có thể dừng nhầm khi ứng dụng khác tạo phiên. Không độc quyền thiết bị. |
| Dữ liệu đầu vào | Kiểm tra 8–192 kHz, 1–8 kênh, số mẫu khớp khung, cấu trúc tệp ổn định, kích thước gói. Bỏ qua gói không giải mã được. Chặn NaN, vô cực và mẫu ngoài ±1 trên mọi kênh trước khi trộn, kể cả kênh sẽ bỏ qua. | Dữ liệu được kiểm tra sau bước giải mã hoặc chuyển đổi của Windows. Bộ giải mã có thể tự chuẩn hóa hoặc che lỗi trước đó. |
| Phân tích tín hiệu | Kiểm tra từng kênh sau trộn stereo. Giữ ba cửa sổ khoảng 20 ms, giải phóng cửa sổ cũ nhất khi đạt. Dừng ngay nếu nhận ra cắt đỉnh, năng lượng rất cao, xung đơn mạnh hoặc lệch một chiều lớn. Dừng sau khoảng 1 giây liên tục nếu năng lượng cao, lệch một chiều nhẹ hơn, nhiễu biến thiên nhanh hoặc âm đơn mạnh. | Các quy tắc có thể bỏ sót hoặc báo nhầm. Với quy tắc 1 giây, phần lớn giây đó đã được phát. Đoạn bất thường có thể bắt đầu giữa hai cửa sổ. Không suy ra ý đồ phá hoại từ dạng sóng. |
| Sau đồng bộ và đổi tần số | Kiểm tra lại từng đầu ra. Lọc thành phần một chiều với tần số cắt danh định 18 Hz, tăng dần trong khoảng 400 ms. Giới hạn đỉnh mẫu và kiểm tra năng lượng theo kênh mạnh hơn. | Giới hạn đặt trước lượng tử hóa, trình trộn, hiệu ứng, codec và phần cứng. Không phải phép đo đỉnh tái tạo liên mẫu. |
| Âm lượng | Mỗi phiên mở ở tối đa 15% của thanh SyncBeat. Đọc và nhận thông báo mức Windows. Chặn mất trạng thái, mute, mức 0, vượt 40% hoặc tăng từ 5 điểm phần trăm so với mức thấp nhất quan sát trong phiên. Không tự tăng mức Windows. | Mức phần trăm là giá trị điều khiển. Nút riêng, EQ hay bộ khuếch đại ngoài có thể không báo về Windows. |
| Mất giám sát | Trước khi mở khóa, chờ mọi đầu ra nhận dữ liệu đều trong 250 ms, tối đa 5 giây, tất cả im lặng. Sau đó kiểm tra lại sau các khoảng nghỉ 35 ms. Quyền phát hết hạn sau 250 ms tính từ lúc bắt đầu kiểm tra. Theo dõi callback từng đầu ra, lỗi luồng, cờ thời gian lỗi và gián đoạn sau gói đầu, nguồn không tiến triển. | 250 ms là thời hạn nội bộ. Đây không phải giới hạn thời gian âm thanh còn vang ở tai. Callback phần mềm không chứng minh thiết bị có nhận được sóng Bluetooth. |
| Ngay trước khi trả bộ đệm | Lỗi đầu tiên khóa phiên chung. Kiểm tra lúc bắt đầu, trong khi tạo mẫu và lúc bàn giao. Khi kiểm tra cuối thất bại, xóa cả phần đã viết trong bộ đệm đó. Tắt tiếng riêng chỉ ảnh hưởng đầu ra tương ứng. | Không thu hồi khối đã giao hoặc ngăn được sự kiện đến ngay sau kiểm tra cuối. Các thiết bị có bộ đệm khác nhau. |
| Hết phiên | Giới hạn phiên nhạc 45 phút, thử nhịp 10 giây. Đo mic có giới hạn riêng theo số đầu ra. Sau lỗi khóa, phải chủ động mở phiên mới. | Không cộng dồn liều tiếp xúc âm thanh giữa các phiên. Mic chỉ dùng đo chênh lệch thời gian. |

## Ngưỡng kỹ thuật và đồng bộ

- Nhạc có đỉnh mẫu tối đa 0,0625, tương đương khoảng −24,08 dBFS. Xung thử và đo tối đa 0,00625, khoảng −44,08 dBFS. Mức thực có thể thấp hơn. Không có cơ chế tự bù lớn khi nguồn nhỏ.
- Cứ khoảng 100 ms, chọn RMS lớn hơn giữa hai kênh. Dừng khi tổng bình phương của 10 giá trị gần nhất vượt 10 × 0,031², kể cả các đợt lớn ngắt quãng. Có kiểm tra bổ sung với 20 cửa sổ liên tiếp từ 0,031. Đây là ngưỡng ngắt sau khi tích lũy, không đảm bảo từng đoạn ngắn luôn dưới 0,031.
- Với tín hiệu đầu vào, ví dụ quy tắc quá tải gồm bám gần toàn thang trong khoảng 2 ms, quá 16% số mẫu gần toàn thang trong một cửa sổ hoặc công suất trung bình chuẩn hóa vượt 0,56. Kiểm tra nhiễu, đơn tần, lệch một chiều trên 0,12 và công suất trên 0,30 yêu cầu 50 cửa sổ liên tiếp, khoảng 1 giây. Xem đầy đủ ở src/ingress.rs. Các giá trị do tác giả chọn để ưu tiên ngắt sớm, chưa hiệu chuẩn bằng tập dữ liệu thiết bị thật.
- Khi chia sẻ trực tiếp, bước kiểm tra giữ thêm khoảng 40–60 ms ngoài đệm mặc định 60 ms. Việc tính mức bù dùng dự toán 60 ms cho bước kiểm tra. Đường chính có thể đến trước bản sao dù đã chỉnh về 0 ms. Không thể phát sớm dữ liệu chưa có. Khi phát tệp, bộ giải mã có thể đọc trước.
- Thử nhịp và đo mic sử dụng tín hiệu nội bộ qua giới hạn đầu ra riêng. Không chuyển âm mic sang tai nghe. Chỉ thử khi đã tháo toàn bộ tai nghe. Không mở tệp thử lỗi hoặc cố gây quá tải trên thiết bị thật.

## Những tình huống rủi ro cao còn lại

1. **Nguồn ngoài SyncBeat.** Windows, phần mềm khác, điện thoại đang nối đa điểm và âm báo nội bộ của tai nghe có thể tự phát âm thanh. Dừng SyncBeat không ngắt các nguồn đó. Dùng máy tin cậy, đóng ứng dụng khác và bật giới hạn âm lượng có sẵn của thiết bị.
2. **Máy hoặc trình phát bị kiểm soát.** Một chương trình có thể phát riêng hoặc thay đổi cài đặt hệ thống. Người có quyền sửa ứng dụng, driver, firmware hay nhật ký cũng có thể vô hiệu hóa kiểm tra. Không chạy trên máy nghi bị xâm nhập. Dùng nguồn phần mềm đáng tin cậy, cập nhật Windows và firmware qua nhà sản xuất. Tệp băm chỉ kiểm tra tính toàn vẹn khi nguồn đối chiếu đáng tin.
3. **Nhiễu vô tuyến hoặc lỗi phần cứng.** Ứng dụng có thể thấy lỗi driver hoặc mất luồng. Không nhận biết đầy đủ nhiễu, mất gói sau mã hóa, âm méo do tai nghe tự phục hồi gói, công suất điện hoặc nhiệt. Nếu có tiếng bất thường, dừng, ngắt kết nối và kiểm tra riêng từng thiết bị.
4. **Thính giác.** Cùng một mức dBFS có thể tạo mức âm tại tai khác nhau theo độ nhạy, bộ khuếch đại, thiết lập và độ kín. Nguy cơ phụ thuộc cả cường độ và thời gian. Không suy ra dB SPL, dBA hay thời lượng an toàn từ mức 15%, 40%, đỉnh mẫu hoặc đồng hồ 45 phút.
5. **Tai nghe trong chế độ Rạp.** Rạp phát to hơn các chế độ khác và không có thời hạn phiên. Windows thường đặt tên loa Bluetooth là Headphones, nên SyncBeat không phân biệt chắc chắn được loa với tai nghe và phải dựa vào xác nhận của người dùng. Kiểm tra tên từng thiết bị trước khi xác nhận.

## Theo dõi và xử lý sự cố

Nút **Nhật ký** mở thư mục %LOCALAPPDATA%\SyncBeat. Sau phiên, sessions.csv lưu mỗi đầu ra một dòng gồm thời điểm kết thúc Unix, chế độ, thời gian, thứ tự đầu ra, số khối 100 ms đã xử lý, mức Windows lần cuối, đỉnh và RMS cực đại, số mẫu bị giới hạn, hụt đệm, số lần căn lại và kết quả. Khi tệp đạt 512 KiB, lần ghi tiếp theo chuyển bản cũ sang previous.csv. Các chỉ số phản ánh quá trình xử lý, có thể bao gồm dữ liệu đã bị bỏ trước khi phát. Rạp được ghi với chế độ cinema và chỉ có số liệu của hai loa bên. Nghe thử trong Rạp không được ghi.

| Kết quả | Cần kiểm tra |
|---|---|
| invalid, format, source_failed | Dừng dùng tệp hoặc ứng dụng đang gây lỗi. Kiểm tra định dạng, quyền đọc và khả năng thu theo ứng dụng. |
| impulse, noise, tone, overload, dc | Ngắt nguồn và kiểm tra nội dung ngoại tuyến. Không tăng âm lượng hoặc nới ngưỡng để vượt cảnh báo. |
| high_rms, rolling_energy | Kiểm tra nguồn và mức SyncBeat khi tai nghe đã tháo. |
| session_change, volume | Kiểm tra ứng dụng mới, phiên âm thanh, mức Windows, nút phần cứng và thiết bị đang kết nối. |
| watchdog, discontinuity, lost | Kiểm tra tải máy, driver, trạng thái luồng và kết nối. Không quy kết phá hoại từ một mã lỗi. |
| timer, stopped, complete, blocked_or_error | Hết phiên, người dùng dừng, hoàn tất hoặc lỗi không có mã chi tiết. |

Nhật ký không chứa PID, tên tệp, thiết bị, mẫu âm thanh hay bản ghi mic. levels.json có ID đầu ra, cấu hình cục bộ, tên và vị trí của các loa dùng trong Rạp. Không gửi nhật ký ra ngoài. Không bảo đảm ghi được khi mất điện, ứng dụng sập hoặc ổ đĩa lỗi. Nhật ký có thể bị sửa bởi tài khoản có quyền ghi.

## Bằng chứng và điều kiện trước khi dùng rộng rãi

- 50 bài kiểm thử tự động trên máy phát triển, gồm 13 bài trong tests/gates.rs và 14 bài cho Rạp trong tests/cinema.rs. Kiểm tra kênh lỗi riêng, khóa phiên sau lỗi, thay thế tệp, đổi PID, ngắt khi có lỗi lúc đang tạo bộ đệm, mất giám sát, năng lượng ngắt quãng và âm nhỏ hợp lệ. Nhánh kiểm tra thay đường dẫn chạy trên Linux, nhánh khóa ghi đã chạy trên Windows. Bài tests/device.rs mở phiên thật trên một đầu ra Windows, tắt tiếng ở nút của SyncBeat, và phải gọi riêng.
- Một bài riêng mô phỏng một giờ với bốn đầu ra 16, 44,1, 48 và 96 kHz, độ lệch đồng hồ từ −450 đến +350 ppm. Kiểm tra đồng bộ nội bộ, giới hạn và im lặng từ phút 45. Bài này đưa dữ liệu trực tiếp vào Timeline. Các chốt trước Timeline có bài riêng. Không suy ra độ lệch âm học Bluetooth từ số liệu mô phỏng.
- Giải mã ngoại tuyến sáu tệp ngắn AAC, FLAC, M4A, MP3, Ogg Vorbis, WAV. Thử 30 bố cục với GPUI TestAppContext, kiểm tra vị trí nút dưới cùng, 15 lần dừng bằng chuột, 15 lần bằng Esc và việc chọn, đổi chỗ loa trong Rạp với thiết bị giả lập. Bộ thử dùng hệ thống chữ mô phỏng. Chưa xác nhận độ rộng chữ thực, DPI và GPU Windows. Không phát âm qua phần cứng. Bản Windows 0.6.0 được biên dịch, cài, mở và gỡ thử trên một máy Windows 11. Các lượt phát được chạy trước khi đổi số phiên bản, với cùng mã âm thanh, xem Kiem-thu.txt. COM và WASAPI mới chạy với một loa Realtek. Chưa thử Bluetooth hoặc mic thực.
- **Điều kiện còn thiếu** — Trên Windows 11 thật, thử đầu ra ảo trước, xác nhận không có bản sao từ ứng dụng lạ. Kiểm tra đổi phiên, thay PID, tăng mức, phát thông báo, khóa màn hình, ngủ và thức, rớt kết nối, thay chế độ thoại, mất dịch vụ âm thanh và đóng đột ngột. Đo độ trễ ngắt tại đầu ra thực. Đánh giá tỷ lệ chặn nhầm và bỏ sót trên kho âm thanh hợp lệ. Kiểm tra độc lập mã và các phụ thuộc, ký bản phát hành.
- Sau đó dùng thiết bị đo âm học hiệu chuẩn với bộ ghép tai, không dùng người đeo làm đối tượng thử. Bắt đầu ở mức nhỏ bằng dữ liệu hợp lệ. Đo mỗi mẫu tai nghe, từng kênh và tổ hợp nhiều thiết bị, kiểm tra đỉnh và mức tương đương theo thời gian, so với thông số nhà sản xuất. Kiểm tra công suất và nhiệt cần phương tiện đo thích hợp của phòng thử nghiệm hoặc nhà sản xuất. Không đưa tín hiệu lỗi ra tai nghe. Nếu không có kết quả đo, giữ tình trạng chưa xác minh.

## Tài liệu đối chiếu

- [Microsoft — Thu âm theo tiến trình và tiến trình con, yêu cầu Windows build 20348 trở lên](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/)
- [Microsoft — Giới hạn của danh sách phiên âm thanh](https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nf-audiopolicy-iaudiosessionmanager2-getsessionenumerator)
- [WHO và ITU — Safe listening devices and systems, độ nhạy thiết bị và đánh giá phơi nhiễm](https://www.itu.int/en/ITU-D/Digital-Inclusion/Documents/Safe_listening_standard.pdf)
- [WHO — Nghe an toàn, mức âm và thời gian tiếp xúc](https://www.who.int/news-room/questions-and-answers/item/deafness-and-hearing-loss-safe-listening)
