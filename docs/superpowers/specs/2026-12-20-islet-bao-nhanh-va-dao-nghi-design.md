# Islet: báo nhanh trên đảo và tuỳ chỉnh đảo lúc rảnh

Ngày 20/12/2026. Trạng thái: **đã được chủ dự án duyệt (20/12/2026)**. Áp dụng cho Rustyfiles + Islet và Islet Next (cùng lõi `crates/rf-islet`).

## Mục đích

Chủ dự án muốn đảo báo khi âm lượng, độ sáng, pin thay đổi, thay cho bảng của Windows; và muốn tự chọn đảo hiện gì lúc rảnh, kể cả một dòng chữ riêng như chữ ký.

(Cách hiểu của người viết, đã nêu và không bị sửa: để đảo thay dần các bảng của Windows và mang dấu ấn riêng.)

## Phạm vi đợt 1

1. Báo nhanh: âm lượng, độ sáng, pin.
2. Phím âm lượng do đảo nhận, nên bảng của Windows không hiện.
3. Lăn chuột trên đảo để chỉnh âm lượng, Ctrl + lăn để chỉnh độ sáng.
4. Đảo lúc rảnh: 7 mục bật/tắt và đổi thứ tự được.

**Không làm trong đợt này:** tốc độ mạng, CPU, RAM; báo Caps Lock và đổi Việt/Anh; chữ đổi theo giờ; tự xoay vòng các mục; nhiều dòng đếm ngược; báo từ thanh trượt của Dock (thanh trượt đã tự hiện giá trị).

**Coi là hỏng dù chạy được:** bấm phím âm lượng mà không thấy gì và không nghe đổi gì; chỉnh hai nấc cho một lần bấm; cập nhật xong đảo tự đổi giao diện; thẻ đang mở bị đóng vì một báo nhanh.

## Cách làm đã cân nhắc

| Cách ẩn bảng âm lượng của Windows | Được | Mất |
| --- | --- | --- |
| **1. Đảo nhận phím trước Windows (chủ dự án chọn)** | Bảng không hiện ngay từ đầu, không phụ thuộc cửa sổ nội bộ của Windows | Bảng vẫn hiện khi ứng dụng quyền quản trị ở phía trước, và có thể khi chỉnh từ nút tai nghe |
| 2. Tìm và giấu bảng mỗi lần hiện | Bắt được cả trường hợp tai nghe | Dễ nháy, dễ giấu nhầm, dễ hỏng sau cập nhật |

Không dùng registry: không biết khoá chính thức nào cho việc này trên Windows 11.

## Hành vi

### Báo nhanh

```
(  🔊 ▓▓▓▓▓▓▓░░░  68%  )     phím âm lượng hoặc lăn chuột
(  🔇 Đã tắt tiếng      )     phím tắt tiếng
(  ☀ ▓▓▓▓░░░░░░  40%  )     độ sáng
(  🎧 Buds Pro     80%  )     thiết bị Bluetooth vừa kết nối
(  ⚡ Đang sạc      55%  )     cắm hoặc rút sạc (máy có pin)
```

- Hiện 1,5 giây; có thay đổi mới cùng loại thì tính lại từ đầu, khác loại thì thay luôn.
- Chỉ vẽ trên viên thuốc lúc đảo thu gọn. Đè tạm lên nhạc, hẹn giờ hay tải xuống rồi trả lại. Bong bóng hai bên giữ nguyên.
- Thẻ đang mở (nhạc, đồng hồ, ghi chú, gửi tệp...) không bị đóng và không bị che. Âm lượng vẫn đổi.
- Thông báo cần người dùng xử lý (hẹn giờ, báo thức, pin yếu) được ưu tiên hơn báo nhanh.
- Âm lượng chỉ báo khi do người dùng gây ra qua phím hoặc lăn chuột. Ứng dụng tự đổi âm thì im lặng.
- Lần đọc đầu tiên khi đảo khởi động không phải là thay đổi, không báo.
- Pin: cắm/rút sạc và thiết bị Bluetooth kết nối kèm phần trăm. Thiết bị không báo pin giữ thông báo kết nối hiện có. Mỗi lần kết nối chỉ báo một lần, không hiện cả thông báo cũ lẫn mới. Báo pin yếu 15% giữ nguyên.

### Phím âm lượng

- Đảo nhận ba phím: tăng, giảm, tắt tiếng. Không đụng phím phát nhạc.
- Bước 2%, giữ phím thì lặp; tăng âm thì tự bỏ tắt tiếng. Dùng lại `plan_volume` và `step_of` trong `rf-win/src/shellhost/appcmd.rs`.
- Đảo **để phím cho Windows** khi: công tắc tắt; đảo đang ẩn (toàn màn hình, nhường chỗ); không có thiết bị phát; có giữ Ctrl, Alt, Shift hoặc Win.
- Đã giữ lại lần nhấn thì giữ lại cả lần nhả, kể cả khi điều kiện đổi giữa chừng. Windows không được thấy nửa phím.
- Hook bàn phím chạy ở luồng riêng, chỉ so mã phím rồi gửi tin; không đọc hay ghi lại phím nào khác. Việc chỉnh âm làm ở luồng khác. Không cài được hook, hoặc Islet tắt hay bị lỗi, thì phím trở về Windows.
- Ứng dụng tự xử lý phím âm lượng sẽ không còn nhận phím khi công tắc bật. Ghi điều này trong mô tả công tắc.

### Lăn chuột

- Trên viên thuốc lúc thu gọn: lên là tăng, mỗi nấc 2%. Touchpad cộng dồn tới đủ một nấc.
- Ctrl + lăn: độ sáng của màn hình có đảo, mỗi nấc 5%. Laptop dùng màn hình trong; màn hình rời dùng DDC/CI.
- Màn hình trả lời chậm: thanh đổi ngay theo giá trị muốn đặt, lệnh gửi sau và chỉ gửi giá trị mới nhất. Việc này không chạy trên luồng giao diện.
- Màn hình không hỗ trợ: báo "Màn hình này không chỉnh được độ sáng", không làm gì thêm.
- Thẻ lớn giữ cách cuộn hiện có.
- Trên laptop, độ sáng đổi bằng phím cũng được báo qua thông báo của Windows (`GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS`). Bảng của Windows có thể vẫn hiện.

### Đảo lúc rảnh

| Mục | Ban đầu | Hiện gì |
| --- | --- | --- |
| Thời tiết | bật | như hiện nay |
| Giờ | bật | như hiện nay |
| Ngày | bật | như hiện nay |
| Âm lịch | tắt | `12/11 ÂL`, tháng nhuận thêm `N` |
| Pin | tắt | pin máy; máy không có pin thì thiết bị Bluetooth thấp nhất; không có thì ẩn |
| Đếm ngược | tắt | `Tết còn 48 ngày`, đúng ngày `Tết hôm nay`, qua ngày thì ẩn |
| Dòng chữ riêng | tắt | tối đa 40 ký tự, một dòng |

- Thứ tự từ trái sang phải theo danh sách.
- Không mục nào có gì để hiện thì hiện giờ.
- Đảo rộng vừa nội dung, tối đa 560 px ở cỡ 100%. Dài hơn thì dòng chữ riêng chạy chữ; mục khác không bị cắt.
- Hẹn giờ và bấm giờ đang chạy vẫn đứng cuối như hiện nay.
- Âm lịch tính theo múi giờ Việt Nam (UTC+7), tính trên máy, không gọi mạng.

## Cài đặt

Thêm vào bảng `[islet]`. Cả `rf-app/src/islet/page.rs` và `islet-next/src/settings_win.rs` đều có đủ.

| Khoá | Kiểu | Mặc định |
| --- | --- | --- |
| `flash_volume` | bật/tắt: nhận phím, báo âm lượng | bật |
| `flash_brightness` | bật/tắt | bật |
| `flash_battery` | bật/tắt | bật |
| `scroll_adjust` | bật/tắt lăn chuột | bật |
| `rest_items` | danh sách mã theo thứ tự, mỗi mục có cờ bật | thời tiết, giờ, ngày bật; còn lại tắt |
| `rest_text` | chữ | rỗng |
| `countdown_name`, `countdown_date` | chữ, `YYYY-MM-DD` | rỗng |

- Tệp cũ không có `rest_items`: lấy từ `rest_weather` và `rest_date`, nên đảo trông y như trước. Hai khoá cũ được giữ để đọc; công tắc cũ trong Cài đặt được thay bằng danh sách mới.
- Mã lạ bị bỏ qua, mã trùng lấy cái đầu, mã thiếu thêm vào cuối ở trạng thái tắt.
- Ngày đếm ngược sai thì không lưu và báo lỗi trong hộp nhập.
- Chuỗi mới có tiếng Anh và tiếng Việt, kiểm tra trùng mã băm theo mục 6 của `BAN-GIAO.md`.

## Các phần

| Phần | Nơi | Nhiệm vụ |
| --- | --- | --- |
| Phím âm lượng | `rf-win/src/volkeys.rs` (mới) | Hook, quyết định thuần có test, gửi tin |
| Báo nhanh | `rf-islet/src/flash.rs` (mới) | Loại, thời hạn, thay thế, ưu tiên; thuần có test |
| Mục lúc rảnh | `rf-islet/src/rest.rs` (mới) | Danh sách, chuyển từ cài đặt cũ, chữ của từng mục; thuần có test |
| Âm lịch | `rf-islet/src/lunar.rs` (mới) | Dương sang âm, UTC+7 |
| Nối vào đảo | `island.rs`, `views.rs`, `shape.rs` | Sự kiện, vẽ, kích thước |

Theo dõi âm lượng hiện chỉ chạy khi bật nhạc; phải tách ra để báo nhanh chạy cả khi tắt nhạc.

## Thứ tự làm

1. **Phím âm lượng trước.** Thử bằng phím thật trên máy chủ dự án: bảng Windows không hiện, một lần bấm một nấc, toàn màn hình trả phím về Windows. Không đạt thì dừng và báo, chưa làm tiếp.
2. Báo nhanh âm lượng và pin.
3. Lăn chuột và độ sáng.
4. Đảo lúc rảnh, âm lịch.
5. Cài đặt ở hai ứng dụng, bản dịch.

## Kiểm thử

- Test tự động: giữ/nhả phím và các điều kiện trả phím; thời hạn và ưu tiên báo nhanh; chuyển cài đặt cũ; danh sách hỏng; đếm ngược quanh nửa đêm; âm lịch với các mốc đã biết, gồm Tết 06/02/2027, ngày 20/12/2026 = 12/11, và một năm nhuận.
- Mốc đối chiếu âm lịch: Tết 29/01/2025, 17/02/2026, 26/01/2028 và 20/12/2026 = ngày 12 tháng 11 (các nguồn đều khớp). **Tết 2027 chưa chắc:** lịch có sẵn trong Node cho là 07/02, còn nhiều nguồn ghi 06/02. Người làm phải đối chiếu bảng công bố của Đài thiên văn Hồng Kông, ghi nguồn vào chú thích; thuật toán và bảng khác nhau thì theo bảng. Ngoài ra thử thêm một ngày thuộc tháng nhuận (tháng 6 nhuận năm 2025).
- Trên cửa sổ thật: hai màn hình của chủ dự án, đang phát nhạc, đảo thu gọn và đang mở, ứng dụng toàn màn hình, ứng dụng quyền quản trị, Sticky Notes vẫn bấm được khi báo nhanh đang hiện.
- Máy chủ dự án không có pin nên cắm/rút sạc chỉ kiểm bằng test; ghi rõ là chưa thử thật.

## Người viết tự quyết, có thể sửa

- Báo nhanh 1,5 giây; bước độ sáng 5%; tối đa 560 px và 40 ký tự.
- Chỉ một đếm ngược.
- Phím có kèm Ctrl, Alt, Shift, Win thì để cho ứng dụng khác.
- Báo nhanh không hiện từ thanh trượt của Dock.

## Phiên bản

0.13.10 đã đóng gói và cài, nên thay đổi này là **0.14.0** theo quy tắc đánh số của dự án.
