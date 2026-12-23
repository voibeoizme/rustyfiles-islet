# Rustyfiles + Islet: nhật ký thay đổi

Bản cá nhân, dựa trên [rustyfiles](https://github.com/gelenmedya/rustyfiles) của Özer Güzel (giấy phép MIT, xem `current/LICENSE`).

## Release cục bộ 0.14.2 (23/12/2026, tối ưu hiệu năng), chưa phát hành

- Dock dùng lại bố cục khi phóng biểu tượng và kiểm tra cửa sổ che thanh trên luồng nền. Lớp kính của Dock và đảo lọc bớt cửa sổ ẩn, giảm thời gian chờ khi đổi hình dạng.
- Islet và Islet Next dừng vẽ hiệu ứng rê chuột khi đã đứng yên, ngừng lấy nhịp nhạc khi nội dung khác đang hiển thị, giảm số lần đọc đồng hồ và kiểm tra Bluetooth khi chạy nền. Mở thẻ Pin vẫn cập nhật ngay.

## Bản thử Fast 0.14.2 (23/12/2026, Auto Hide và Now Playing), chưa phát hành

- Dock nhận ngay thay đổi tự ẩn, độ trễ và hiệu ứng trượt. Đổi cạnh sẽ dừng trượt theo hướng cũ và tính lại thời gian giữ chuột ở mép mới.
- Sửa Dock tự ẩn ở cạnh trái không hiện khi đưa chuột sát mép màn hình. Vùng kích hoạt nay giống cạnh phải.
- Islet và Islet Next ẩn Now Playing sau 10 giây tạm dừng liên tục. Đảo trở về trạng thái nghỉ nếu không có hoạt động khác và hiện lại bài hát khi phát tiếp.

## Bản thử Fast 0.14.2 (23/12/2026), chưa phát hành

- Sửa lỗi ChatGPT đã ghim nhưng mở lên xuất hiện thêm biểu tượng thứ hai khi nhiều mục trong cùng gói Windows dùng chung tệp chạy.
- Thông báo chuyển đổi và tải tệp tách tên, trạng thái và hàng nút. Thẻ giữ nguyên khi đang rê chuột lên để chọn thao tác.
- Islet và Islet Next có thể chỉnh sửa trước khi sao chép, khảm điểm ảnh và tắt tự động lưu. Khi chỉnh trước, nhấn Enter hoặc Ctrl+C để xác nhận, Ctrl+Z để hoàn tác, Esc để hủy. Từ thẻ kết quả có thể lấy chữ hoặc lưu và gửi.
- Chọn giao diện riêng cho Dock và Islet hoặc đặt từng phần theo RustyFiles. Có thể chọn tự động theo nền, theo Windows, sáng, tối hoặc đen OLED. Islet Next có thể theo giao diện riêng của ứng dụng. Giữ lựa chọn sáng tối cũ khi nâng cấp.

## Bản thử Fast 0.14.2 (22/12/2026), chưa phát hành

- Khi Dock gộp thành một thanh, Start, lịch, âm lượng, Wi-Fi và khay hệ thống dùng cùng tông sáng hoặc tối với thanh trên từng màn hình. Khi tách ra, mỗi cụm lại tự chọn tông theo nền nếu đã bật tự động điều chỉnh.
- Trên đảo nhạc, tên nghệ sĩ dùng hết khoảng trống sau tên bài hát. Chỉ rút gọn khi không đủ chỗ trước cột sóng nhạc.

## Islet 0.14.2 (22/12/2026), trên rustyfiles 1.3.2

- Sửa lỗi Dock dưới luôn to từ 0.14.1. Khi bật thu nhỏ, cụm giữa co bằng hai bên khi phóng to ứng dụng và trở lại cỡ lớn khi khôi phục cửa sổ. Với “Luôn luôn một thanh”, Dock giữ cỡ nhỏ cả khi rê chuột hoặc mở menu. Dock trái và phải giữ nguyên.
- Dock ưu tiên mã ứng dụng Windows trước đường dẫn chương trình khi ghép cửa sổ vào biểu tượng ghim. Kiểm tra lại sau khi mở hoặc đóng cửa sổ để cập nhật thông tin đến muộn và tránh sót cửa sổ khi Windows bỏ lỡ sự kiện.
- Bỏ viền trắng thêm ở bố cục hai và ba đảo. Cả ba bố cục dùng cùng biểu tượng pin nhỏ, phần trăm đứng yên. Tên thiết bị Bluetooth dài được rút gọn.
- Islet và Islet Next dùng chuyển động của Dock RustyFiles khi mở, thu nhỏ, rê chuột và nhấn. Ở tốc độ mặc định, đảo mở trong 220 ms và đóng trong 160 ms.
- Khi thu nhỏ, khoảng cách giữa các đảo mở dần ngay trong chuyển động. Rê chuột vào đảo nào thì chỉ đảo đó nổi lên.
- Thanh âm lượng và độ sáng trên đảo dài theo khoảng trống giữa biểu tượng và số phần trăm.

## Islet 0.14.1 (22/12/2026), trên rustyfiles 1.3.2

- Hợp nhất [Rustyfiles 1.3.2](https://github.com/gelenmedya/rustyfiles/releases/tag/v1.3.2), gồm các bản vá bảo mật, tuỳ chọn chụp bằng HyperSnip, chủ đề ZIP có phông chữ riêng và hiệu ứng Dock mới.
- **Dock** giữ cụm ứng dụng ở kích thước đầy đủ khi đặt bên trái, bên phải, dùng ba đảo riêng hoặc luôn dùng một thanh. Dock dưới vẫn có thể thu mỏng khi tự chuyển sang một thanh lúc phóng to cửa sổ hoặc hiện tiêu đề cửa sổ.
- **Chụp màn hình** từ Islet vẫn mở trình chú thích của đảo kể cả khi Rustyfiles dùng HyperSnip. Phím dự phòng Win+Shift+S của Rustyfiles có vị trí đăng ký riêng với các phím chụp, quay và dừng USB.
- **Thông báo Islet và Dock** chỉ hiển thị ở một nơi. Khi Islet hoặc Islet Next chạy, HyperIsland tạm dừng và Dock chuyển thông báo đổi ngôn ngữ, tháo USB và chỉnh âm lượng sang đảo. Tắt Islet trong Rustyfiles sẽ bật lại HyperIsland trên Dock. Khi dùng Explorer, có thể tắt Báo nhanh để trả phím âm lượng cho Windows.
- **Clipboard** khi dùng shell Rustyfiles và đã bật bảng Win+V, phím này mở thẻ Clipboard của Islet nếu đảo đang lưu lịch sử. Dock tạm dừng ghi riêng và giữ lịch sử trước đó trong bộ nhớ cho đến khi tắt bảng hoặc thoát Dock. Không chuyển nội dung clipboard giữa các tiến trình.
- **Chụp màn hình và chuyển đổi** dùng chung cách gọi trình chụp, xử lý màu ảnh Windows và xuất trang PDF theo DPI. Islet giữ cửa sổ chú thích và các tuỳ chọn bố cục PDF riêng.
- **Màu nền đảo** khi Windows dùng nền đen đơn sắc, nếu lớp kính báo nền sáng hơn thực tế, đảo thu gọn yêu cầu lấy lại nền và tạm dùng màu tối trung tính trong lúc chờ.
- **Bố cục đảo lúc rảnh** cho chọn 1, 2 hoặc 3 đảo. Có thể tách thời tiết và pin khỏi đồng hồ. Mục bị tắt hoặc chưa có dữ liệu không chiếm chỗ.
- **Kích thước đảo** có thanh kéo từ 80% đến 115%, mỗi nấc 5%. Nhấp đúp vào thanh để về mặc định 85%.
- **Đếm ngược** cho nhập tên và ngày trong cùng cửa sổ ở cả hai ứng dụng. Ngày sai được báo tại chỗ và giữ nguyên tên sự kiện.

## Islet 0.14.0 (20/12/2026), trên rustyfiles 1.3.0

- **Báo nhanh** trên đảo thu gọn trong 1,5 giây khi chỉnh âm lượng, độ sáng, cắm hoặc rút sạc và kết nối thiết bị Bluetooth có báo pin. Thẻ đang mở và thông báo cần xử lý vẫn giữ nguyên.
- **Phím âm lượng** tăng, giảm mỗi lần 2% hoặc tắt tiếng. Khi Islet nhận phím, ứng dụng khác không nhận được và bảng âm lượng Windows thường không hiện. Tắt Báo nhanh để trả phím. Khi đảo ẩn, không có thiết bị phát hoặc giữ Ctrl, Alt, Shift hay Win, Islet cũng nhường phím.
- **Lăn chuột** trên đảo thu gọn để chỉnh âm lượng. Giữ Ctrl và lăn để chỉnh độ sáng màn hình có đảo, mỗi nấc 5% nếu màn hình hỗ trợ.
- **Đảo lúc rảnh** cho bật, tắt và sắp xếp thời tiết, giờ, ngày, âm lịch Việt Nam, pin, đếm ngược và dòng chữ riêng tối đa 40 ký tự. Cài đặt cũ giữ nguyên cách hiển thị.

## Islet 0.13.10 (18/12/2026), trên rustyfiles 1.3.0

- Nâng nền lên [rustyfiles 1.3.0](https://github.com/gelenmedya/rustyfiles/releases/tag/v1.3.0), gồm cả [1.2.1](https://github.com/gelenmedya/rustyfiles/releases/tag/v1.2.1) và [1.2.2](https://github.com/gelenmedya/rustyfiles/releases/tag/v1.2.2):
  - Các bản vá bảo mật khi giải nén, xem trước, tạo ảnh thu nhỏ, gửi tệp và trong trợ lý quản trị.
  - Cửa hàng tiện ích và giao diện, HyperMouse, Ctrl+G để nhảy nhanh tới thư mục, tab xếp dọc bên trái, duyệt SFTP trong tab.
  - Dock: kiểu một thanh, ứng dụng nằm bên trái, HyperIsland (thử nghiệm), trộn âm lượng theo ứng dụng, sửa lỗi Dock tự thoát lúc khởi động và phím Windows mở nhầm Start của Windows.
  - Lớp vẽ giao diện mới, dùng chung cho cả Rustyfiles + Islet và Islet Next.
- Menu chuột phải của logo Windows dùng cửa sổ riêng của bản gốc, thay cho cách vá trước đây. Vẫn ghi **(HyperTask)** khi đã cài và đã bật công tắc HyperTask.
- Những phần bản gốc đã có giờ dùng nguyên bản gốc: công tắc HyperTask (mặc định tắt, cần bật lại trong Cài đặt Dock), menu Thùng rác trên Dock (có thêm mục ẩn biểu tượng).
- Dock cạnh trái dùng được với các tính năng Dock mới.
- Ba nhãn của HyperIsland (pin yếu, đang dùng pin, rút thiết bị an toàn) có tiếng Anh và tiếng Việt, bản gốc còn để tiếng Thổ Nhĩ Kỳ.
- **Sửa lỗi không bấm được Sticky Notes, menu chuột phải và nút của Explorer khi Islet chạy:** hai cửa sổ bong bóng của đảo, dù đang ẩn, vẫn chắn chuột của các ứng dụng giao diện mới trên Windows 11.
- Bỏ tuỳ chọn **Luôn giữ Dock mỏng**. Thay bằng **Kiểu Dock → Luôn luôn một thanh** của bản gốc.

## Islet 0.13.9 (11/12/2026), trên rustyfiles 1.2.0

- Phím tắt chụp và quay màn hình giờ được ghi bằng cách bấm tổ hợp phím, không phải gõ chữ.
- Đã cài HyperTask thì dòng Task Manager trong menu chuột phải của Dock và logo Windows ghi **(HyperTask)** và mở HyperTask. Công tắc này trong Cài đặt Dock giờ bật sẵn.
- Menu chuột phải của logo Windows có lại hiệu ứng kính làm nhoè phía sau.

## Islet 0.13.8 (11/12/2026), trên rustyfiles 1.2.0

Bản hợp nhất, gồm cả bản sửa 0.13.7.

- Nâng nền lên [rustyfiles 1.2.0](https://github.com/gelenmedya/rustyfiles/releases/tag/v1.2.0): chuyển đổi tệp (ảnh, video, âm thanh, tài liệu, bảng tính) ngay từ menu chuột phải, DirectLook bôi chọn và sao chép được chữ, tìm tệp trùng, Dock thu hẹp và đổi cỡ riêng hai đảo bên, danh sách bộ gõ trên Dock, kéo tệp ra khỏi Thùng rác, hình nền động.
- HyperTask giờ theo cách làm của bản gốc: mọi tiện ích có cửa sổ riêng đều có nút **Mở**.
- Chép chữ từ ảnh chụp dùng bộ đọc chữ của bản gốc, vẫn ưu tiên tiếng Việt khi Windows có gói tiếng Việt.
- Dock cạnh trái dùng được với các tính năng Dock mới.

## Islet 0.13.7 (11/12/2026), trên rustyfiles 1.1.6

- Sửa viền kính lớn còn lại trên màn hình khi bấm chuột phải vào logo Windows trên Dock: khung viền giờ ôm đúng menu.

## Islet 0.13.6 (11/12/2026), trên rustyfiles 1.1.6

- Thêm HyperTask vào Tiện ích bổ sung, có nút **Mở** và tuỳ chọn dùng từ Dock.
- Chuột phải vào logo Windows trên Dock chỉ hiện menu công cụ hệ thống.
- Có thể đặt phím tắt toàn hệ thống để chụp hoặc bắt đầu và dừng quay màn hình khi Islet chạy.
- Rustyfiles có thể được chọn làm ứng dụng mặc định cho tệp PDF trong Cài đặt Windows. Tệp mở thẳng trong trình xem PDF của Công cụ.

## Islet 0.13.5 (10/12/2026), trên rustyfiles 1.1.6

- Thay công tắc Dock cạnh phải bằng mục **Vị trí Dock** với ba lựa chọn **Trái**, **Giữa** (cạnh dưới) và **Phải**.

## Islet 0.13.4 (10/12/2026), trên rustyfiles 1.1.6

- Các ô trong Công cụ văn phòng có cùng chiều rộng và chiều cao ở mọi nhóm.
- Islet Next có màu đen OLED, nhập bảng màu sáng/tối từ tệp `theme.toml` của Rustyfiles và chọn chất liệu cửa sổ Mica, Mica Alt, Acrylic, HyperGlass hoặc nền đặc. Cấu hình giao diện được lưu riêng cho bản độc lập.
- Đảo thu gọn hiển thị giờ giữa thời tiết và ngày. Thanh bên Rustyfiles đặt Thùng rác ngay trên Cài đặt. Sửa lỗi chữ mô tả trong Cài đặt tiếp tục bị bôi xanh sau khi thả chuột.

## Islet 0.13.3 (10/12/2026), trên rustyfiles 1.1.6

- Nâng nền Rustyfiles lên [1.1.6](https://github.com/gelenmedya/rustyfiles/releases/tag/v1.1.6), có chế độ Ảnh, ghim và đặt tên tab, sắp xếp theo nhiều cột cùng các bản sửa lỗi bảo mật của upstream.
- Giữ Islet tích hợp trong Rustyfiles và Islet Next độc lập, cùng dùng lõi Islet.

## Islet 0.13.2 (07/12/2026), trên rustyfiles 1.1.4

- **Icon mới cho Islet Next:** thay biểu tượng `islet.` đa độ phân giải cho `islet.exe`, cửa sổ, khay hệ thống, bộ cài đặt và shortcut.
- **Sửa thời tiết & nhãn hiển thị:** đổi toàn bộ nhãn điều kiện thời tiết từ tiếng Thổ Nhĩ Kỳ sang tiếng Anh/Việt chuẩn; khi nhập tên thành phố trong Cài đặt của Islet Next sẽ tự tắt lấy vị trí từ Windows để dùng ngay thành phố đã chọn.
- **Tự thu đảo khi mở Cài đặt:** bấm mở Cài đặt hoặc đổi thành phố thời tiết từ đảo thì đảo thu về ngay, không còn đè lên cửa sổ Cài đặt.
- **Thêm Islet vào Thiết lập nhanh (Quick setup):** trang chủ Rustyfiles khi mới cài giờ có sẵn nút bật **Islet** ngay cạnh Dock để mọi người dễ biết và dùng thử đảo.

## Islet 0.13.1 (07/12/2026), trên rustyfiles 1.1.4

- **Sửa lỗi cửa sổ Công cụ bị màn hình trắng trên Islet Next:** khởi tạo theme nền trong suốt cho lớp `gpui_component` (`Theme::background = transparent`) và bọc cửa sổ Công cụ độc lập trong khung Mica + thanh tiêu đề Windows 11, giúp hiển thị đầy đủ chữ, danh sách bên trái và thẻ công cụ trên nền tối/sáng.
- **Thiết kế lại cửa sổ Cài đặt của Islet Next:** dùng thanh tiêu đề Mica liền mạch theo chuẩn Windows 11, đồng bộ dark mode viền cửa sổ, sửa lỗi tràn chữ ở thanh bên, rút gọn tên mục rõ ràng, thẻ cài đặt nổi gọn và nhóm các nút lựa chọn thành thanh segmented control đồng bộ.

## Islet 0.13.0 (07/12/2026), trên rustyfiles 1.1.4

- **Ra mắt Islet Next (`islet.exe`):** phiên bản đảo độc lập dành cho máy không muốn cài hoặc dùng Rustyfiles, tách lõi dùng chung (`rf-islet`) để cả hai bản chạy song song và dùng chung toàn bộ tính năng đảo.
- **Đầy đủ tính năng trên bản độc lập:** nhạc + lời bài hát + chọn thiết bị âm thanh, đồng hồ / hẹn giờ / bấm giờ / báo thức, thời tiết 7 ngày, pin Bluetooth, lịch sử clipboard & Dán nhanh, ghi chú, chụp ảnh màn hình kèm vẽ chú thích / lấy chữ (`--snip`), quay màn hình MP4, cửa sổ **Công cụ văn phòng** độc lập, chia sẻ file LAN + QR, và cửa sổ **Cài đặt** riêng (sáng/tối, nền đặc, tiếng Việt/Anh, khởi động cùng Windows).
- **Tự nhường chỗ khi cài chung cả hai bản:** nếu **Islet Next** đang chạy, Rustyfiles tự động dừng/ẩn đảo tích hợp để không bao giờ hiện đè hai đảo; khi tắt Islet Next, Rustyfiles tự bật lại đảo nếu công tắc trong Cài đặt đang mở.
- **Phát hành chung 4 file trong cùng mỗi bản release:** `Rustyfiles-Islet-0.13.0-Setup.exe`, `Rustyfiles-Islet-0.13.0.zip`, `Islet-Next-0.13.0-Setup.exe`, và `Islet-Next-0.13.0.zip`.

## Islet 0.12.4 (07/12/2026), trên rustyfiles 1.1.4

Đảo không đổi (chỉ chuyển mục **Islet** sang **Cài đặt › Dock và vỏ hệ thống** theo bố cục Cài đặt mới). Phần Rustyfiles lên bản **1.1.4** (gồm cả **1.1.3**) của bản gốc:
- **Cài đặt chia 12 nhóm và trang con** kiểu Windows 11, tìm kiếm nhảy thẳng tới trang con, mô tả dài thu gọn và bấm để mở rộng, mỗi trang có phần cài đặt liên quan.
- **Trang chủ có Thiết lập nhanh** và gợi ý nhỏ khi hữu ích; bản cài mới mở thư mục bằng rustyfiles ngay từ lần đầu; bản portable chạy độc lập song song với bản cài đặt.
- **Tăng tốc ảnh thu nhỏ và Dung lượng đĩa:** lưu bộ đệm ảnh thu nhỏ xuống đĩa, tạo ảnh thu nhỏ video bằng tiến trình riêng ở độ ưu tiên nền, hỗ trợ ảnh Ultra HDR và ảnh/video trên điện thoại; công tắc **Tính năng cần quyền quản trị viên** giúp Dung lượng đĩa đọc bảng file NTFS nhanh hơn nhiều.
- **Tương tác file, cột và chuyển đổi:** `Ctrl+Shift+click` chọn thêm dãy thứ hai; đổi tên hàng loạt tự đánh số kiểu Explorer; chuyển đổi qua lại Text / Markdown / HTML, chuyển ảnh Camera RAW, chuyển file nén sang `zip` / `7z` / `tar.zst` ngay trong menu chuột phải; menu Thùng rác ở thanh bên; chọn mục cùng loại; đóng các tab trùng lặp; âm thanh khi sao chép/di chuyển dài xong.
- **Dock, DirectLook và HyperSearch:** Dock tự ẩn trượt mượt lên xuống kèm tuỳ chọn thời gian chờ, hiển thị % pin trên Dock, lịch Dock hỗ trợ lịch iCal công khai, nút Start chỉ hiện ở màn chính; DirectLook bấm được liên kết web trong chế độ chữ và vừa khung hơn; HyperSearch giữ tiêu điểm ổn định hơn và xoá được lịch sử gần đây.
- Cùng nhiều sửa lỗi khác cho chế độ Cột, Alt+Tab, thay đổi hình nền khi làm Windows shell và độ ổn định chung.

## Islet 0.12.3 (07/12/2026), trên rustyfiles 1.1.2

- **Sửa lỗi giữ Ctrl chọn nhiều file lại tự bung thẻ Dán nhanh và nuốt cú bấm:** trước đây mỗi cú bấm nhanh có thể để sót hẹn giờ cũ của Dán nhanh khiến cú bấm tiếp theo bị nhận nhầm là đang giữ chuột. Ngoài ra, cử chỉ `Ctrl + chuột trái` của Dán nhanh giờ chỉ kích hoạt khi con trỏ nằm trên ô nhập chữ (vạch dọc), không còn can thiệp khi chọn nhiều file; giữ chuột giữa nửa giây vẫn dùng được ở mọi nơi.

## Islet 0.12.2 (06/12/2026), trên rustyfiles 1.1.2

- **Sửa lỗi thả file lên đảo rồi bấm công cụ lại hiện "không khả dụng"** khi Rustyfiles đang mở: trang Công cụ giờ mở đúng công cụ đã chọn với sẵn file đó. Trước đây đường dẫn file bị gửi sang cửa sổ Rustyfiles như một thư mục cần mở, còn trang Công cụ mở ra trống.

## Islet 0.12.1 (06/12/2026), trên rustyfiles 1.1.2

- **Sửa lỗi kéo đảo sang màn hình thứ hai làm đảo giật rồi văng** (đảo mở lại ở giữa màn chính). Đảo giờ dời cửa sổ sau mỗi lần cập nhật chứ không dời ngay giữa chừng, và chỉ đọc danh sách màn hình khi chuột đã ra khỏi màn đang đứng.
- Có **hướng dẫn dùng Islet** (`HUONG-DAN-ISLET.html`) đi kèm bản portable, có hình minh hoạ.

## Islet 0.12.0 (06/12/2026), trên rustyfiles 1.1.2

- **Đảo vẫn báo khi Công cụ làm xong**, dù Công cụ giờ chạy trong cửa sổ Rustyfiles: để file chạy rồi chuyển sang tab hay app khác làm việc, xong là đảo hiện thông báo (có Mở, Hiện, Gửi), lỗi thì đảo báo lỗi.
- Mục "Islet tools…" trong menu chuột phải của Rustyfiles mở thẳng trang Công cụ, không cần đảo đang chạy.

## Islet 0.11.10 (06/12/2026), trên rustyfiles 1.1.2

- **Công cụ văn phòng thành một trang của Rustyfiles**, không còn là cửa sổ riêng. Ở chân thanh bên, ngay trên Cài đặt, có mục **Công cụ**. Trang mở như một tab: danh sách công cụ bên trái, công cụ đang chọn bên phải, cùng giao diện và theme với cửa sổ chính.
- Từ đảo (nút công cụ trên hàng đầu, các nút công cụ khi thả file, "Mở bộ công cụ văn phòng"): Rustyfiles đang mở thì hiện trang Công cụ trong cửa sổ đó, chưa mở thì mở cửa sổ ở trang Công cụ, kèm các file vừa thả và đúng công cụ đã chọn. Đảo thu lại ngay.
- **HyperDownload thành mục cố định ở chân thanh bên** (khi đã cài add-on), ngay trên Công cụ, luôn thấy mà không phải cuộn xuống cuối danh sách. Nếu đã ghim HyperDownload lên đầu (menu chuột phải) thì nó vẫn ở trên đầu.
- Chân thanh bên luôn có HyperDownload (nếu có) và Công cụ, kể cả khi nút Cài đặt đã chuyển lên thanh lệnh.

## Islet 0.11.9 (06/12/2026), trên rustyfiles 1.1.2

- **Cửa sổ Công cụ văn phòng theo theme của app**, như cửa sổ ghi chú: thanh tiêu đề riêng theo màu theme (biểu tượng cặp và tên trang đang mở), nền Mica hoặc nền trơn theo cài đặt, danh sách công cụ nằm trên nền đó (không còn đường kẻ ngăn), trang công cụ nằm trên một thẻ bo góc. Công cụ đang chọn tô màu chọn của app. Đổi theme thì cửa sổ đổi theo.
- **Mở Công cụ là đảo thu lại ngay**, không còn đứng nguyên rồi đè lên cửa sổ Công cụ.

## Islet 0.11.8 (06/12/2026), trên rustyfiles 1.1.2

Thẻ gửi file (khi thả file lên đảo):
- **Thoáng hơn:** lề 20 px bốn phía, các dòng cao 36 px và cách nhau 10 px, không còn dính sát nhau.
- **Thêm dòng "Mở bộ công cụ văn phòng"**, mở cửa sổ Công cụ với các file vừa thả. Ba nút công cụ phía trên chỉ là những công cụ hợp nhất với file đó.
- Bấm "Điện thoại, qua mã QR" rồi bấm X trên thẻ mã QR thì **quay lại thẻ gửi file**, vẫn còn các file để gửi cho máy khác hoặc dùng công cụ, chứ không thu đảo về viên.

## Islet 0.11.7 (05/12/2026), trên rustyfiles 1.1.2

- Thẻ bấm giờ nhỏ (khi bấm giờ chạy và đảo thu lại) có thêm nút **Đặt cờ** cạnh nút Tạm dừng. Đã đặt cờ thì dưới thời gian hiện "Bấm giờ · Vòng 3". Thẻ rộng ra một chút cho vừa ba nút.

## Islet 0.11.6 (05/12/2026), trên rustyfiles 1.1.2

**Thẻ Đồng hồ làm lại kiểu đồng hồ điện thoại:**
- Bỏ giờ và ngày to ở đầu thẻ (đã có trên viên đảo). Thay bằng cụm chuyển **Hẹn giờ · Bấm giờ · Báo thức**. Mở thẻ khi đang hẹn giờ thì vào thẳng Hẹn giờ, đang bấm giờ thì vào Bấm giờ.
- **Cuộn lăn chọn giờ:** các cột số quay vòng, số ở giữa to và sáng, các số trên dưới nhỏ và mờ dần. Lăn chuột một nấc là một số, kéo lên xuống thì cột chạy theo tay rồi tự khớp vào số gần nhất, mượt theo tần số màn hình.
- **Hẹn giờ:** bên trái chọn giờ:phút:giây rồi bấm Bắt đầu. Đang hẹn thì hiện thời gian còn lại, kèm nút Tạm dừng/Tiếp tục và Huỷ. Bên phải là **các mốc hay dùng**: tự nhớ những lần bạn hẹn, mốc dùng nhiều nhất lên đầu (tối đa 6; lúc đầu là 1, 5, 10, 25 phút). Bấm một mốc là chạy ngay.
- **Báo thức:** bên trái chọn giờ:phút rồi bấm Thêm. Bên phải là danh sách báo thức, mỗi cái có công tắc bật tắt, nút sửa (đưa giờ lên cuộn lăn, bấm Lưu hoặc Huỷ) và nút xoá. Giờ có tối đa 12 báo thức (trước là 4), danh sách cuộn được.
- **Bấm giờ:** bên trái là đồng hồ 00:00:00.00 (đến phần trăm giây) và 3 vòng gần nhất. Bên phải là cụm Đặt cờ, Bắt đầu/Tạm dừng, Đặt lại.

## Islet 0.11.5 (05/12/2026), trên rustyfiles 1.1.2

- **Dock: "Luôn giữ Dock mỏng"** (Cài đặt › Dock, ngay dưới "Làm Dock mỏng khi có cửa sổ được phóng to", mặc định tắt). Bật lên thì đảo giữa của Dock luôn mỏng như lúc có cửa sổ phóng to, không to ra khi đưa chuột lại gần hay khi mở menu. Ở chế độ này các icon xếp sát lại với khoảng cách như lúc Dock to, cả hàng và khung kính thu hẹp vào giữa, không còn những khoảng trống rộng giữa các icon nhỏ.

## Islet 0.11.4 (05/12/2026), trên rustyfiles 1.1.2

- **Bấm ra ngoài là đảo thu lại**, như Islet 1.0.8. Mở thẻ nhạc xem nhanh xong, bấm vào bất kỳ chỗ nào ngoài đảo là đảo về viên nhỏ, không phải mở to rồi bấm thêm mới thu được. Bấm cạnh danh sách loa thì chỉ đóng danh sách. Những thẻ đang chờ bạn vẫn giữ nguyên: lời mời nhận file, mã QR điện thoại (đóng bằng nút X), ghi chú đang viết trên đảo.

## Islet 0.11.3 (05/12/2026), trên rustyfiles 1.1.2

- **Nhiều màn hình:** kéo viên đảo sang màn hình khác là đảo chuyển sang màn đó, và nhớ chỗ đó cho lần mở sau (khi cài đặt Màn hình đang là Màn hình chính; rút màn đó ra thì đảo về màn chính).
- **Quay màn hình trên màn khác:** "Một phần" giờ phủ mờ mọi màn hình, kéo chọn vùng trên màn nào cũng được, bấm một cái là lấy nguyên màn đó. "Toàn màn hình" quay màn đang có đảo.
- Thẻ "Quay màn hình": lề đều 20 px bốn phía, hai nút Huỷ và Bắt đầu không còn sát mép dưới.

## Islet 0.11.2 (05/12/2026), trên rustyfiles 1.1.2

- **Cửa sổ ghi chú theo theme của app.** Giờ nó giống các cửa sổ của Rustyfiles: thanh tiêu đề riêng theo màu theme (biểu tượng ghi chú, tên ghi chú đổi ngay khi gõ tiêu đề), nền Mica hoặc nền trơn theo cài đặt chất liệu cửa sổ, nội dung nằm trên một thẻ bo góc như khung chính của trình quản lý file. Đổi theme (Sáng, Tối, Đen, theo Windows, hay theme tự tạo) thì cửa sổ ghi chú đổi theo.

## Islet 0.11.1 (05/12/2026), trên rustyfiles 1.1.2

- **Đảo thu vào mượt như Islet 1.0.8**, làm đúng theo cách của Islet:
  - Nội dung đang hiện biến mất ngay khi bắt đầu thu, chỉ còn lớp kính đổi hình, nên không còn cảnh chữ và ảnh bị viền đảo cắt dần.
  - Nội dung mới (viên đảo, thẻ nhỏ hơn) hiện dần ngay từ đầu, không chờ.
  - Đảo co lại theo đúng đường cong "lò xo" của Islet: nhanh, êm, gần như không nảy, và không đứng yên một nhịp như bản 0.10.8.
  - Hiệu ứng mở ra giữ nguyên.

## Islet 0.11.0 (05/12/2026), trên rustyfiles 1.1.2

- Chữ chạy (tên bài trên viên nhạc, thẻ nhạc, đảo to) nằm đúng giữa theo chiều cao, thẳng hàng với tên ca sĩ bên cạnh. Trước đây khi tên bài dài phải chạy chữ, chữ bị tụt thấp hơn và bị cắt mất phần chân (rõ nhất ở emoji như chấm tròn đỏ, và ở dấu tiếng Việt).

## Islet 0.10.10 (05/12/2026), trên rustyfiles 1.1.2

- Thẻ mã QR nhận/gửi file với điện thoại: bấm X giờ quay về đúng trang của đảo trước khi mở thẻ (ví dụ tab Ghi chú vẫn là tab Ghi chú), hoặc về Trang chủ của đảo nếu thẻ mở ra từ lúc thả file. Đảo không còn thu về viên nhỏ ngay. Nếu có file đang chờ bạn nhận thì đảo hiện lời mời đó trước.

## Islet 0.10.9 (05/12/2026), trên rustyfiles 1.1.2

- **Quay màn hình mượt và nhẹ máy hơn hẳn**, làm theo cách của Islet 1.0.8:
  - Chỉ chụp màn hình khi bộ mã hoá sẵn sàng nhận khung mới, dùng lại vài bộ đệm có sẵn thay vì mỗi khung cấp phát mới hàng chục MB. Máy không còn tốn công chụp những khung rồi cũng bị bỏ.
  - Tự chuyển màu sang định dạng mà bộ mã hoá H.264 dùng (NV12) bằng tất cả các nhân CPU. Trước đây Windows làm việc này trên một nhân và không kịp khi quay vùng lớn ở 60 khung/giây, nên video bị giật và máy chậm hẳn đi.
  - Các khung trong video cách đều nhau đúng 1/30 hoặc 1/60 giây. Trong lúc quay, đồng hồ hệ thống chạy ở 1 ms để chụp đúng nhịp, quay xong thì trả lại như cũ.

## Islet 0.10.8 (05/12/2026), trên rustyfiles 1.1.2

- **Đảo thu vào đẹp như lúc mở ra.** Trước đây đảo co lại rất gắt ngay từ đầu và nội dung bị viền đảo cắt dần trước mắt. Giờ thu vào là mở ra chơi ngược lại: nội dung mờ đi trước trong khi đảo đứng yên một nhịp ngắn, rồi đảo co lại bằng cùng kiểu "lò xo" như lúc mở (nảy rất nhẹ rồi dừng), và nội dung của viên đảo chỉ hiện khi đảo đã gần về cỡ. Áp dụng cho mọi lần thu: bấm ra ngoài, Esc, hết thông báo, đảo to về thẻ nhạc...

## Islet 0.10.7 (05/12/2026), trên rustyfiles 1.1.2

- Thẻ nhạc trên đảo to (tab Trang chủ) dùng đúng bộ nút của thẻ nhạc mở lần đầu: lùi 10 giây và tới 10 giây là icon mũi tên vòng thay cho chữ "-10s"/"+10s", nút phát/dừng cùng cỡ với các nút khác thay cho vòng tròn trắng to.

## Islet 0.10.6 (05/12/2026), trên rustyfiles 1.1.2

Đảo không đổi. Phần Rustyfiles lên bản 1.1.2 của bản gốc:
- **Chuyển đổi ảnh** ngay trong menu chuột phải: đổi ảnh sang định dạng khác, file mới nằm cạnh file gốc. Giữ Shift khi bấm định dạng để chọn chất lượng và cạnh dài nhất.
- **Tháo ổ cứng gắn ngoài** được, kể cả ổ cứng di động; khi không tháo được thì báo chương trình nào đang giữ ổ.
- Menu chuột phải: dòng Sao chép đường dẫn có nút sao chép kèm dấu ngoặc kép (Ctrl+Alt+C); có thể đưa In vào menu đầu tiên.
- Ctrl+PageDown và Ctrl+PageUp chuyển tab như trình duyệt.
- Nhóm theo ngày có thêm Trong tương lai, Tuần trước, Tháng trước, Năm trước.
- Ảnh thu nhỏ cho file SVG; ảnh JPEG và RAW của máy ảnh lấy ảnh xem trước có sẵn trong file nên hiện nhanh hơn.
- Kéo thả gần mép trên hoặc dưới thì danh sách tự cuộn.
- Cửa sổ Mở/Lưu mở ở thư mục dùng lần trước cho từng ứng dụng.
- DirectLook không còn tự đóng khi xem trang web (hiện dạng chữ kèm liên kết), phát được âm thanh trên loa 24 hoặc 32 bit.
- Thêm cỡ chữ Rất lớn; dấu phần trăm viết theo đúng ngôn ngữ.
- Dock mảnh chỉ phồng ra khi chuột dừng trên nó, không phồng khi chuột chỉ lướt qua.
- Cùng nhiều sửa nhỏ khác.

## Islet 0.10.5 (05/12/2026), trên rustyfiles 1.1.1

- **Lên rustyfiles 1.1.1** (bản cập nhật mới của rustyfiles gốc): sắp xếp tên file theo đúng thứ tự chữ cái của ngôn ngữ, menu chuột phải kiểu cũ của Windows có thêm mục gửi file, Status Center và bảng Bố cục dùng đúng phông chữ đã chọn, kéo thả file ổn định hơn, tháo ổ USB không còn bị từ chối, bấm vào thư mục trên thanh địa chỉ giữ nguyên chỗ đang xem, cửa sổ Mở/Lưu tự đóng khi cửa sổ gọi nó đã tắt, cùng nhiều sửa nhỏ khác.
- **Thẻ thời tiết:** hàng Biên độ, Độ ẩm, Gió nhỏ gọn hơn và nằm hẳn trong thẻ, không còn sát hay bị cắt ở đáy.
- **Tab Pin thiết bị trở lại** trên đảo to: pin máy này và các thiết bị Bluetooth (tai nghe, chuột...), mỗi thiết bị một dòng có %. Thẻ Đồng hồ giờ chỉ còn giờ, ngày, hẹn giờ, bấm giờ và báo thức.
- Đảo to (các tab ngoài Trang chủ) rộng hơn một chút để hàng tab đủ chỗ cho 5 tab.
## Islet 0.10.4 (05/12/2026), trên rustyfiles 1.1.0

- Thẻ thời tiết: bỏ 3 khung quanh Biên độ, Độ ẩm, Gió. Giờ chỉ còn hàng chữ (nhãn nhỏ, số to hơn), ngăn với dự báo 7 ngày bằng một vạch mảnh.
- Thẻ Trang chủ cao thêm 14 px, nên hàng chữ đó nằm cách đáy thẻ đúng bằng lề 20 px như các phía khác.

## Islet 0.10.3 (05/12/2026), trên rustyfiles 1.1.0

Đảo to liền mạch hơn:
- Hàng tab và nút tròn trên cùng giờ là một hàng chung, cùng cỡ ở mọi tab (Trang chủ, Clipboard, Ghi chú, Đồng hồ). Đổi tab không còn chuyện nút to ra rồi bé lại.
- Khi đảo đổi rộng, cụm tab bám mép trái, cụm nút tròn trượt theo mép phải, nên hàng trên cùng giãn ra hai bên và thu lại theo đảo. Phần nội dung bên dưới mờ dần sang tab mới.
- Trang chủ rộng và cao hơn (740 thay cho 680), lề viền 20 px và khoảng cách giữa các thẻ 16 px đều nhau. Thẻ thời tiết đủ chỗ, 3 ô Biên độ, Độ ẩm, Gió không còn bị cắt.
- Thẻ Clipboard, Ghi chú, Đồng hồ rộng hơn (540) để hàng trên cùng vừa đúng cỡ.

## Islet 0.10.2 (05/12/2026), trên rustyfiles 1.1.0

Công cụ văn phòng, đợt 7c (Word và Excel, dùng Office có sẵn trên máy):
- Nhóm "Word và Excel" mới trong cửa sổ Công cụ.
- Word, Excel, PowerPoint sang PDF: chọn nhiều file lẫn lộn, mỗi file ra một PDF cạnh file gốc. Bảng tính xuất mọi sheet, bản trình chiếu xuất mọi slide.
- PDF sang Word: Word dựng lại chữ, bảng và hình thành file .docx sửa được.
- Gộp tài liệu Word: hai file trở lên thành một, chọn mỗi file sang trang mới hoặc nối liền.
- Gộp bảng tính (Excel, CSV, ODS): nối hàng vào một sheet, ghép cột theo tiêu đề dù thứ tự cột khác nhau, có cột "Từ file" cho biết hàng đến từ file nào; hoặc mỗi file một sheet. Phần này không cần mở Excel.
- Office được mở ẩn, chỉ đọc, tắt macro, không hiện hộp thoại. Nếu ông đang mở Word/Excel/PowerPoint làm việc, Islet chỉ đóng file nó mở, không tắt chương trình của ông.
- File có mật khẩu sẽ báo lỗi thay vì treo chờ hỏi mật khẩu.
- Máy không có Office thì các công cụ cần Office mờ đi và ghi rõ cần cài gì.
- Chuột phải "Công cụ Islet…" và kéo thả lên đảo giờ nhận cả file Word, Excel, PowerPoint.

## Islet 0.10.1 (05/12/2026), trên rustyfiles 1.1.0

Công cụ văn phòng, đợt 7b (ảnh, lấy chữ, vẽ và ký lên PDF):
- Nhóm Ảnh mới trong cửa sổ Công cụ: Đổi định dạng ảnh (JPG, PNG, WebP, BMP, TIFF), Nén và đổi cỡ ảnh (giữ nguyên, 75%, 50%, tối đa 1920 hoặc 1280 px; 3 mức chất lượng), Lấy chữ trong ảnh.
- Đọc được ảnh HEIC, HEIF, AVIF (ảnh iPhone) qua bộ giải mã của Windows, và tự xoay ảnh điện thoại cho đúng chiều.
- Lấy chữ dùng bộ nhận chữ có sẵn của Windows, chạy trên máy. Chữ được lưu ra file .txt cạnh ảnh và chép luôn vào clipboard. Nếu Windows chưa có tiếng Việt, cửa sổ ghi rõ cách thêm.
- Thẻ "Đã chụp màn hình" trên đảo có thêm nút "Lấy chữ": bấm là chữ trong ảnh vào clipboard.
- Vẽ và ký lên PDF: bấm vào một trang để mở cửa sổ vẽ (bút, bút dạ, mũi tên, khung, chữ, 6 màu), bấm Xong rồi Chạy. Nét vẽ được đặt chồng lên trang, đúng cả với trang bị xoay. File mới tên "(đã ký)".

## Islet 0.10.0 (05/12/2026), trên rustyfiles 1.1.0

Công cụ văn phòng, đợt 7a (PDF):
- Cửa sổ Công cụ mới, mở từ nút cái cặp trên tab Trang chủ. Bên trái là danh sách công cụ theo nhóm PDF và Chuyển đổi, cùng ngăn Việc. Bên phải là lưới công cụ và ô thả file, hoặc trang của công cụ đang mở.
- Các công cụ: Xem PDF, Sắp xếp trang (đổi thứ tự, xoay, bỏ trang), Gộp PDF, Tách PDF (mỗi trang 1 file hoặc theo khoảng như 1-3, 5, 8-), Nén PDF (3 mức), Ảnh sang PDF (A4 hoặc theo cỡ ảnh, chiều giấy, lề), PDF sang ảnh (PNG/JPG, 96 đến 300 dpi).
- Việc chạy nền, có thanh tiến độ và nút dừng trong ngăn Việc. Xong thì đảo hiện thẻ "Đã xong" với Mở, Xem, Gửi.
- File kết quả nằm cạnh file gốc, tên thêm "(đã gộp)", "(đã nén)"..., không bao giờ ghi đè file gốc.
- Kéo file thả lên đảo: ngoài danh sách máy để gửi, có thêm hàng công cụ hợp với file đó.
- Chuột phải trong Rustyfiles có mục "Công cụ Islet…" cho PDF và ảnh.
- PDF có mật khẩu mở để xem được, nhưng chưa gộp, tách, nén được (sẽ báo rõ).
- Phần công cụ nằm trong gói riêng rf-tools, để sau này đi cùng Islet độc lập.

## Islet 0.9.4 (05/12/2026), trên rustyfiles 1.1.0

Tab Trang chủ giống Islet (không có Phiên AI):
- Đảo to và thẻ đồng hồ mở ở tab Trang chủ. Thanh tab bên trái gồm Trang chủ, Clipboard, Ghi chú, Đồng hồ; tab đang mở hiện cả chữ. Bên phải là các nút tròn: nhận file từ điện thoại (QR), chụp màn hình, quay màn hình, cài đặt Islet. Tab Nhạc cũ gộp vào Trang chủ.
- Thẻ nhạc: ảnh bìa, tên bài chạy chữ khi dài, thanh tiến độ kéo được, các nút -10s, bài trước, nút Phát to, bài sau, +10s. Khi chưa có nhạc vẫn hiện "Chưa có nhạc", bấm Phát sẽ phát tiếp bài trước đó.
- Thẻ bên phải có 2 tab Thời tiết và Lời nhạc. Thời tiết gồm thành phố (nút Đổi mở Cài đặt › Dock), nút làm mới, tình trạng, cảm giác như, nhiệt độ to, dự báo 7 ngày (Nay, CN, T2...) và 3 ô Biên độ, Độ ẩm, Gió. Dữ liệu vẫn từ Open-Meteo miễn phí.
- Lối tắt app dưới thẻ nhạc, tối đa 6 app, thêm ở Settings › Islet › Trang chủ (chọn file .exe, .lnk hoặc .url).
- Settings › Islet có mục mới "Trang chủ" với công tắc Thời tiết ở Trang chủ và Lối tắt app.

## Islet 0.9.3 (05/12/2026), trên rustyfiles 1.1.0

Bước 1 của "Gửi file" hợp nhất:
- Bỏ chữ "Ferry" khỏi giao diện. Trang Settings › Ferry giờ là Settings › Gửi file, menu chuột phải là "Gửi file…", thẻ tiến độ ghi "Đang gửi file" và "Đang nhận file".
- Một công tắc "Gửi file" bật cả nhận file từ Rustyfiles lẫn từ Islet (PC khác, Android, điện thoại qua QR).
- Một tên máy chung cho mọi cách gửi, đặt ở Settings › Gửi file. Mục tên máy và công tắc nhận file đã bỏ khỏi trang Islet.
- Máy đã ghép đôi (tin cậy) gửi tới là tự nhận, không hỏi (mặc định bật).

Bước 2:
- Khi đảo bật, đảo lo toàn bộ việc gửi file. Kéo file vào đảo thấy một danh sách chung: máy có Rustyfiles (Windows, Mac), máy có Islet, điện thoại Islet, và điện thoại qua mã QR. Một máy có cả hai chỉ hiện một lần. Máy đã ghép đôi có biểu tượng khiên và đứng đầu.
- Máy Rustyfiles chưa ghép đôi có nút "Ghép đôi" ngay trong danh sách trên đảo.
- File từ máy Rustyfiles gửi tới cũng hiện trên đảo như file từ Islet: hỏi Nhận hoặc Từ chối, máy tin cậy thì nhận luôn, có tiến độ và nút Mở, Hiện.
- Menu chuột phải "Gửi file…" trong Rustyfiles đưa file sang đảo để chọn máy.
- Gói mới rf-send giữ phần danh sách chung, để sau này dùng lại cho Islet độc lập.

## Islet 0.9.2 (05/12/2026), trên rustyfiles 1.1.0

- Đảo khi rảnh hiện thời tiết, ngày và giờ theo thứ tự như Islet: "☁ 23°  05/12/2026  07:40".
- Giờ 24h và ngày dạng ngày/tháng/năm, mặc định bật (Settings › Islet › Giờ 24h). Có công tắc riêng để ẩn ngày.
- Chưa đặt thành phố ở trang Dock thì đảo tự lấy thời tiết theo vị trí của máy.
- Thẻ đồng hồ nhỏ như Islet: đang hẹn giờ hoặc bấm giờ, bấm vào đảo lần đầu mở thẻ nhỏ (giờ chữ to, nút tạm dừng hoặc tiếp tục, nút X để dừng hẳn). Bấm lần nữa mới ra thẻ đồng hồ to.
- Bong bóng chảy vào đảo như giọt nước khi kéo đảo, thả ra thì chảy ra lại.
- Kéo được đảo sát mép màn hình. Đảo sát mép mà mở to thì tự trượt vào cho khỏi bị khuất, thu lại thì về đúng chỗ cũ.
- Bật đảo không còn nháy một khung cửa sổ to trước khi ra đảo bé. Đảo giờ được tạo ẩn, chỉ hiện khi đã thành đảo và kính đã chạy (chậm nhất 0,6 giây), nên không còn lóe khung viền hay nền màu đặc lúc đầu.

## Islet 0.9.1 (05/12/2026), trên rustyfiles 1.1.0

- Sửa lỗi bấm mở cửa sổ ghi chú thì đảo bị đơ rồi văng. Cửa sổ giờ mở sau khi đảo cập nhật xong, không đọc đảo giữa chừng nữa.
- Đảo tự bật lại nếu lỡ văng (khi công tắc trong Settings vẫn bật), tối đa 3 lần trong 2 phút. Không cần tắt bật lại trong Settings.
- Cửa sổ chú thích ảnh chụp: rộng tối thiểu theo thanh công cụ nên ảnh nhỏ vẫn đủ nút. Kéo hẹp lại thì Copy, Save chỉ còn biểu tượng, hẹp nữa thì 6 màu gộp thành 1 ô (bấm để đổi màu kế tiếp). Gửi luôn hiện.
- Cửa sổ chú thích và cửa sổ ghi chú luôn bật lên trên cùng mọi app khi mở, không còn nằm dưới app khác.

## Islet 0.9.0 (05/12/2026), trên rustyfiles 1.1.0

Giai đoạn 6: chụp và quay màn hình từ đảo. Gộp luôn các sửa của 0.8.1 (bên dưới), chưa phát hành riêng. Công cụ văn phòng (PDF, ảnh, Word/Excel) để giai đoạn 7.

**Chụp màn hình**
- Nút máy ảnh ở đầu thẻ đồng hồ (bấm chuột phải vào đảo, hoặc bấm khi không phát nhạc). Dùng công cụ chụp của Rustyfiles: chọn vùng, cửa sổ hoặc cả màn hình.
- Ảnh được copy sẵn và lưu vào Ảnh › Screenshots. Đảo hiện thẻ có hình thu nhỏ, kèm nút Vẽ, Gửi, Xem.
- Cửa sổ vẽ chú thích: bút, bút dạ quang, mũi tên, khung, chữ; 6 màu; hoàn tác; Chép, Lưu (ghi đè ảnh chụp), Gửi (qua LAN tới điện thoại/PC có Islet).

**Quay màn hình**
- Nút máy quay ở đầu thẻ đồng hồ mở thẻ chuẩn bị: quay một vùng hay cả màn hình, 30 hoặc 60 khung hình/giây, âm thanh máy, micro, hiện con trỏ, tô sáng con trỏ (vòng vàng, đỏ khi bấm chuột).
- Chọn vùng: màn hình tối đi, kéo để chọn; bấm một cái là cả màn hình; Esc hoặc chuột phải để huỷ.
- Đếm ngược 3 giây trên đảo, rồi viên đảo thành chấm đỏ nhấp nháy và thời gian quay. Nếu nhạc/đồng hồ đang chạy thì chúng thu vào bong bóng; quay luôn đứng đầu.
- Bấm viên đảo khi đang quay: thẻ với Tạm dừng/Tiếp tục, tắt/bật micro, Dừng. Tạm dừng không để lại khoảng trống trong video.
- Video MP4 (H.264 + AAC) lưu vào Video › Islet. Quay xong đảo hiện thẻ "Đã lưu video" với Mở, Gửi, Xem. Lỗi thì báo đỏ kèm lý do.
- Trong lúc đếm ngược và quay, đảo và bong bóng tự ẩn khỏi video.

**Khác**
- Rê chuột vào viên đảo thì đảo phồng nhẹ (khoảng 3%), nhấn giữ thì hơi lún xuống.
- Thẻ đồng hồ khi có đủ 4 tab và nút chụp/quay thì tab không mở chỉ hiện biểu tượng cho gọn.

## Islet 0.8.1 (05/12/2026, gộp vào 0.9.0)

Sửa theo góp ý sau khi dùng thử 0.8.0, và thêm tiến trình tải xuống.

**Mới: tiến trình tải xuống (HyperDownload)**
- Khi add-on HyperDownload đang tải (từ Rustyfiles hay từ trình duyệt), đảo hiện viên tải: tên file (dài thì chạy chữ), thanh tiến độ, phần trăm và dung lượng đã tải trên tổng, ví dụ "45% · 120.0 MB / 260.0 MB". Tải nhiều file thì gộp lại ("3 file").
- Tải là một việc như nhạc và đồng hồ: nếu nhạc hoặc đồng hồ đang chạy thì việc tải thu vào bong bóng bên cạnh (mũi tên tải, vòng sáng chạy theo %). Bấm bong bóng thì nó lên đảo chính.
- Bấm viên tải: thẻ từng file với %, dung lượng, tốc độ, thời gian còn lại, nút tạm dừng/tiếp tục và huỷ.
- Tải xong: thẻ "Đã tải xong" với nút Mở và Hiện trong thư mục, tự ẩn sau vài giây. Lỗi: thẻ đỏ "Tải không được".
- Đảo chỉ hỏi add-on khi nó đang chạy, không tự mở add-on. Bật/tắt ở Cài đặt › Islet › Chia sẻ file › Tiến trình tải xuống.

**Sửa**
- Icon trong bong bóng hẹn giờ/bấm giờ nằm đúng giữa vòng sáng (vòng và icon giờ căn theo cùng một khung; mặt đồng hồ hẹn giờ được nhích lên cho cân).
- Bấm vào đảo luôn mở đúng việc đang chạy trên đảo chính: bấm giờ/hẹn giờ/chỉ hiện giờ thì ra tab Đồng hồ, nhạc thì ra trình phát nhạc. Không còn mở lại tab dùng lần cuối.
- Viên nhạc: chữ nhỏ hơn một cỡ, lề trong rộng hơn (ảnh bìa và cột sóng không sát mép), thêm tên ca sĩ/kênh bằng chữ mờ sau tên bài như Islet.
- Chạy chữ mượt hơn: đảo vẽ theo đúng tần số màn hình (60/120/144 Hz) thay vì 30 khung/giây; mỗi vòng chữ dừng ở đầu rồi tăng tốc và giảm tốc nhẹ nhàng; độ rộng chữ được nhớ, không đo lại mỗi khung. Cột sóng nhạc giữ nhịp như cũ ở mọi tần số màn hình.

## Islet 0.8.0 (05/12/2026), trên rustyfiles 1.1.0

Gộp 0.6.2, 0.7.0 và 0.8.0 vào một bản.

- **Độ sáng màn hình về mặc định:** trong bảng điều khiển của Dock, bấm đúp vào thanh độ sáng (hoặc icon mặt trời / số màn hình bên trái) thì màn hình về độ sáng mặc định. Màn hình rời được yêu cầu khôi phục độ sáng gốc của nhà máy (giống mục Reset trong menu của màn hình; lệnh này khôi phục cả độ tương phản). Màn hình không hỗ trợ lệnh đó, và màn hình laptop, sẽ về mức lúc Rustyfiles đọc lần đầu khi mở bảng điều khiển.
- **Báo thức** trên thẻ đồng hồ (chuột phải vào đảo, hoặc tab Đồng hồ trên đảo to): bấm nút đồng hồ có dấu + để thêm (tối đa 4), chỉnh giờ bằng nút − / + (giờ tăng 1, phút tăng 5) hoặc lăn chuột lên số (mỗi nấc 1 giờ hoặc 1 phút), rồi bấm ✓. Bấm vào một báo thức để bật/tắt nó, chuột phải để sửa hoặc xoá. Báo thức kêu mỗi ngày đúng giờ, được giữ lại khi tắt app.
- **Khi hẹn giờ hết hoặc báo thức kêu**, đảo hiện thông báo có nút **Báo lại +5m** (chạy hẹn giờ 5 phút) và **X** để tắt. Bấm vào đảo cũng tắt như trước.
- **Bấm giờ có ghi vòng:** khi đang bấm giờ, nút cờ ghi lại một vòng; cạnh thời gian hiện vòng mới nhất và thời gian của vòng đó (ví dụ "Vòng 3 · 0:12.4"). Nút đặt lại xoá luôn các vòng.
- **Thông báo Wi-Fi và Bluetooth:** khi máy vào hoặc rời một mạng Wi-Fi, hay một thiết bị Bluetooth (tai nghe, chuột...) kết nối hoặc ngắt, đảo hiện thông báo ngắn khoảng 3 giây với tên mạng/thiết bị. Thay đổi chập chờn (rớt rồi vào lại ngay) không báo. Bật/tắt bằng mục "Thông báo" trong Cài đặt › Islet. Chỉ báo khi đảo đang nghỉ, không chen vào lúc bạn đang mở thẻ.
- **Cửa sổ ghi chú đầy đủ hơn:**
  - **Định dạng chữ:** các nút **in đậm**, *in nghiêng*, gạch ngang, tiêu đề và danh sách. Chọn chữ rồi bấm nút (bấm lần nữa để bỏ). Nút con mắt chuyển sang xem trước, hiện chữ đã định dạng.
  - **Thư mục:** chọn "Chung" hoặc một thư mục cho ghi chú. Bấm "+ Thư mục mới", gõ tên rồi Enter để tạo. Chuột phải vào một thư mục để xoá nó (ghi chú bên trong chuyển về "Chung", không mất).
  - **Nhắc nhở:** Tắt, Một lần hoặc Hằng ngày, chỉnh giờ bằng − / +. Đến giờ đảo kêu một tiếng và hiện tên ghi chú, có nút **Báo lại +10m** và **X** (xong). Bấm vào đảo cũng là xong. Nhắc hằng ngày tự chuyển sang hôm sau.
  - **Ảnh:** "+ Thêm ảnh" để chọn file, "Dán ảnh" để dán ảnh đang có trong clipboard, hoặc kéo thả file ảnh vào cửa sổ (tối đa 12 ảnh). Bấm vào ảnh để mở, X để bỏ.
- **Thư mục trên đảo:** khi đã có thư mục, tab Ghi chú và tab Clipboard có thêm hàng chọn thư mục (Tất cả hoặc từng thư mục) để lọc. Ở tab Clipboard, nút thư mục trên mỗi dòng đưa mục đó lần lượt vào từng thư mục (mục cho vào thư mục sẽ được ghim, giữ lại khi tắt app). Danh sách ghi chú hiện tên thư mục, biểu tượng chuông nếu có nhắc nhở và biểu tượng ảnh nếu có ảnh.
- **Gửi và nhận với điện thoại bằng mã QR** (điện thoại không cần cài gì, chỉ cần cùng Wi-Fi, không qua internet):
  - **Nhận:** trên đảo to / thẻ đồng hồ có nút điện thoại ở góc phải hàng tab. Bấm vào, đảo hiện mã QR. Quét bằng camera điện thoại sẽ mở một trang để gửi ảnh, video, file (vào thư mục Downloads) hoặc gửi chữ/đường link (vào clipboard máy tính). Đảo đếm số file đã nhận, có nút Hiện để mở thư mục.
  - **Gửi:** kéo file vào đảo, chọn "Điện thoại, bằng mã QR". Quét mã, điện thoại thấy danh sách file và chạm để tải về.
  - Mã QR giữ nguyên tới khi bấm X. Mỗi lần mở là một địa chỉ mới có mã bí mật, máy khác trong mạng không đoán được.
- **Gửi được cả thư mục:** kéo thư mục vào đảo thì thư mục được nén thành file zip rồi gửi (cho máy có Islet lẫn điện thoại qua QR). File zip tạm tự xoá sau khi gửi xong.
- **Xem trước file nhận được:** khi nhận xong, nếu là ảnh thì đảo hiện ảnh nhỏ, kèm tên file, nút **Mở** (mở bằng app mặc định) và **Hiện** (mở thư mục trong Rustyfiles).
- **Tên máy này** (Cài đặt › Islet › Chia sẻ file): đặt tên mà điện thoại và máy khác thấy, để trống thì dùng tên máy tính.
- **Nhường chỗ cho cửa sổ khác** (Cài đặt › Islet): bật lên thì khi một cửa sổ chạm vào chỗ của đảo (ví dụ cửa sổ phóng to), đảo thu gọn lên mép màn hình. Đưa chuột lên sát mép trên một chút là đảo hiện lại, rời chuột đi thì nó lại thu.
- **Ẩn đảo khi chụp/quay màn hình:** tắt mục "Hiện đảo trong ảnh chụp và video quay màn hình" thì đảo và bong bóng không xuất hiện trong ảnh chụp, video quay và khi chia sẻ màn hình (Teams, Zoom, Meet...). Bạn vẫn thấy đảo bình thường trên màn hình.
- **Đảo nhớ vị trí:** kéo đảo sang một bên rồi thì lần sau mở lại đảo vẫn đứng ở chỗ đó.
- **Esc để thu đảo:** khi đảo đang mở thẻ (sau khi bấm vào), nhấn Esc là đảo thu về viên. Đang viết ghi chú thì Esc lưu và đóng ghi chú trước. Đảo thu lại thì bàn phím trả về cửa sổ bạn đang dùng.
- **Cột nhạc nhún theo nhịp:** cột nhạc trên đảo và màu hiệu ứng nhún theo âm lượng thật của bài đang phát. Bỏ mục chọn hiệu ứng nhạc trong cài đặt.

- **Icon ở khay hệ thống (góc phải thanh taskbar):** khi đảo đang chạy sẽ có icon "Rustyfiles Islet". Bấm vào icon để mở Rustyfiles. Chuột phải có các mục **Mở Rustyfiles**, **Cài đặt Islet** và **Thoát**. Thoát sẽ tắt hết: cửa sổ Rustyfiles, Dock và đảo. Nếu bạn đã bật chế độ chạy nền của Rustyfiles (khi đó Rustyfiles có icon riêng ở khay) thì icon của đảo tự ẩn đi, để khay chỉ còn một icon.
- **Đảo đổi nền theo Dock:** bật "Solid background" (nền đơn màu) trong Settings > Dock thì đảo và các bong bóng cũng chuyển sang nền đơn màu ngay, tắt thì về lại kính. Chế độ hiệu năng của Dock cũng vậy.
- **Dock: chuột phải vào thùng rác** giờ có menu gồm **Mở** (mở thùng rác trong Rustyfiles) và **Dọn sạch Thùng rác** (Windows hỏi xác nhận trước khi xoá). Xoá xong thì icon thùng rác tự đổi sang hình trống.
- Bỏ giờ hiện tại trên viên nhạc (thêm ở 0.6.1), viên nhạc trở lại như cũ: ảnh bìa, tên bài, cột nhạc.
- **Bong bóng tròn đều, có vòng sáng:** bong bóng nào cũng là hình tròn cố định. Ở giữa là icon theo việc (hẹn giờ, bấm giờ) hoặc ảnh bìa (nhạc). Quanh viền có vòng sáng chạy theo thời gian: hẹn giờ thì vòng ngắn dần theo thời gian còn lại, bấm giờ thì vòng chạy hết một vòng mỗi phút, nhạc thì vòng chạy theo tiến độ bài hát. Không còn hiện số giây trong bong bóng.
- **Viên đảo vừa khít nội dung:** khi có hẹn giờ, bấm giờ hoặc thời tiết, viên đảo chỉ rộng vừa đủ cho giờ và phần đang đếm, không còn khoảng trống thừa hai bên.
- **Sửa:** đang hẹn giờ (đồng hồ ở đảo chính, nhạc ở bong bóng) mà bấm mở đảo thì trước đây mất tab Nhạc. Giờ cứ có nhạc là đảo mở ra có đủ tab Nhạc / Đồng hồ / Clipboard / Ghi chú, với kích thước đảo to.
- **Ghi chú trong cửa sổ riêng:** trên tab Ghi chú có nút mở ra cửa sổ (icon ↗): ở đầu danh sách để viết ghi chú mới, ở mỗi ghi chú, và lúc đang viết trên đảo. Cửa sổ di chuyển, đổi cỡ và thu nhỏ được như cửa sổ thường, đảo thì thu lại bình thường. Mỗi ghi chú chỉ mở một cửa sổ, mở lại thì cửa sổ cũ hiện lên.
  - Cửa sổ có **tiêu đề riêng**, ô nội dung, và **Việc cần làm** (bấm vòng tròn để tích hoặc bỏ tích, X để xoá, gõ rồi Enter hoặc + để thêm).
  - **Lưu** ghi lại rồi đóng, **Huỷ** đóng mà không ghi. Bấm nút X của cửa sổ thì vẫn lưu, để không mất chữ.
  - Trong danh sách trên đảo, ghi chú có việc cần làm hiện số việc đã xong, ví dụ "☑ 1/3". Ghi chú cũ vẫn đọc bình thường.

## Islet 0.6.1 (04/12/2026), trên rustyfiles 1.1.0

- **Đảo to giờ có đủ chức năng khi đang phát nhạc:** bấm vào đảo lần 2 (khi có nhạc) mở đảo to với 4 tab **Nhạc / Đồng hồ / Clipboard / Ghi chú**. Đảo mở sẵn ở tab Nhạc (ảnh bìa, nút điều khiển, lời bài hát, thanh tiến độ kéo được). Các tab còn lại giống thẻ đồng hồ, dùng được hết trong lúc nhạc vẫn chạy.
- Đang viết ghi chú trên đảo to thì bấm vào đảo không làm đảo thu lại.
- Nhạc tắt khi đang mở tab Đồng hồ, Clipboard hoặc Ghi chú trên đảo to thì đảo chuyển sang thẻ đồng hồ và giữ nguyên tab đó, không đóng mất.
- **Nhiều việc cùng lúc có bong bóng (giọt nước) bên cạnh:** khi hẹn giờ/bấm giờ đang chạy cùng lúc với nhạc, một việc ở đảo chính, việc kia thành bong bóng tròn cạnh đảo (bên phải; việc thứ ba bên trái, tối đa 2 bong bóng). Bong bóng nhạc là ảnh bìa, bong bóng đồng hồ hiện thời gian còn lại hoặc đã bấm. Bấm vào bong bóng thì nó lên đảo chính và việc kia lùi xuống làm bong bóng. Mặc định hẹn giờ đang chạy được ở đảo chính, nhạc không còn che mất nó nữa. Bong bóng dùng cùng kính với đảo.
- **Viên nhạc giờ có thêm giờ hiện tại** ở bên phải (viên rộng hơn một chút), nên lúc nghe nhạc vẫn xem được giờ.

## Islet 0.6.0 (04/12/2026), trên rustyfiles 1.1.0

Giai đoạn 5: clipboard, dán nhanh và ghi chú.

- **Thẻ đồng hồ giờ có 3 tab:** Đồng hồ, Clipboard, Ghi chú. Mở bằng chuột phải vào đảo (hoặc bấm vào đảo khi không có nhạc). Thẻ to hơn một chút để chứa danh sách.
- **Tab Clipboard:** lịch sử những gì bạn copy (chữ, ảnh, file), mới nhất ở trên. Bấm một dòng là copy lại mục đó. Nút ghim giữ mục đó luôn ở đầu (tối đa 20 mục ghim), nút X để xoá, nút "Xoá" xoá các mục chưa ghim. Giữ 40 mục gần nhất, trong đó tối đa 8 ảnh.
  - Riêng tư: lịch sử chỉ nằm trong bộ nhớ, tắt đảo là mất. Chỉ các mục chữ hoặc file đã ghim được lưu vào `islet-clips.json` (cạnh file cài đặt). Ảnh không bao giờ được lưu. Mục copy từ trình quản lý mật khẩu (như Bitwarden, 1Password, KeePass) bị bỏ qua, giống lịch sử clipboard của Windows.
- **"Đã chép" trên đảo:** mỗi lần copy, viên đảo hiện dấu ✓ "Đã chép" khoảng 1,5 giây, không bao giờ hiện nội dung đã copy. Tắt bằng công tắc "Thông báo" trong Settings > Islet.
- **Dán nhanh:** giữ **chuột giữa** (hoặc **Ctrl + chuột trái**) khoảng nửa giây trong một chương trình khác. Đảo mở danh sách gồm các đoạn chữ đã ghim và 10 đoạn chữ gần nhất. Bấm một dòng là dán vào đúng chỗ bạn vừa giữ chuột (nếu ở đó là ô nhập chữ; nếu không thì chỉ copy). Bấm nhanh chuột giữa vẫn hoạt động bình thường (mở tab mới...). Không áp dụng cho cửa sổ chạy quyền Administrator, giống Islet.
- **Tab Ghi chú:** ghi chú nhanh viết ngay trên đảo. Bấm "Ghi chú mới" hoặc một ghi chú có sẵn để viết (đảo nhận bàn phím trong lúc viết và không tự thu lại). Nút ← để lưu và quay lại danh sách, nút thùng rác để xoá. Ghi chú để trống tự bị xoá. Lưu trong `islet-notes.json` cạnh file cài đặt.
- Các công tắc "Lịch sử clipboard", "Dán nhanh" và "Thông báo" trong Settings > Islet đã có tác dụng.
- **Sửa:** khi mở bản Rustyfiles mới mà đảo của bản cũ vẫn đang chạy, bản mới tự tắt đảo cũ và mở đảo của nó (lỗi kéo file không phản ứng ở 0.5.0).

## Islet 0.5.0 (04/12/2026), trên rustyfiles 1.1.0

Giai đoạn 4: gửi và nhận file qua mạng nội bộ (LAN), dùng đúng giao thức của Islet, nên gửi qua lại được với Islet trên PC khác và app Islet trên Android.

- **Gửi file:** kéo file (một hoặc nhiều, tối đa 100) thả vào đảo. Đảo mở ra danh sách thiết bị đang mở Islet trong cùng Wi-Fi (biểu tượng điện thoại hoặc máy tính); bấm một thiết bị là gửi, đảo hiện tiến độ theo %, rồi báo "Đã gửi", "đã từ chối" hoặc "Không gửi được". Nút X để huỷ giữa chừng. Thư mục chưa gửi được (giống Islet), hãy chọn các file bên trong.
- **Nhận file:** khi có máy gửi tới, đảo kêu một tiếng và hiện tên máy, tên file, dung lượng cùng hai nút **Nhận** / **Từ chối** (chờ tối đa 2 phút). Nhận thì file được lưu vào **Downloads** (trùng tên thì thêm (1), (2)...), đảo hiện tiến độ rồi báo đã nhận, có nút **Xem** mở Rustyfiles và chọn sẵn file. File nhận được đánh dấu là đến từ máy khác (Windows sẽ hỏi trước khi chạy file .exe), như Islet.
- **Nhận đoạn chữ** (điện thoại gửi chữ qua Islet): đảo hiện vài chữ đầu, bấm **Chép** là đoạn chữ vào clipboard.
- Công tắc "Nhận file qua mạng" trong Settings > Islet đã có tác dụng: tắt là máy này ẩn khỏi danh sách của các máy khác và không nhận gì (vẫn gửi đi được).
- Kết nối được mã hoá (TLS) và chỉ dùng mạng nội bộ, không qua Internet. **Lần đầu** Windows có thể hỏi tường lửa cho rustyfiles: hãy cho phép ở **mạng riêng tư (Private)**, nếu không các máy khác sẽ không thấy máy này.
- Tên máy hiện cho các máy khác là tên máy tính Windows.

## Islet 0.4.0 (04/12/2026), trên rustyfiles 1.1.0

Giai đoạn 3: đồng hồ, thời tiết, pin. Gồm luôn các sửa của 0.3.1.

- **Sửa (0.3.1):** bỏ vòng xanh quanh ảnh bìa (đó là hiệu ứng Neon, giờ hiệu ứng tô màu thanh tiến độ thay vì viền ảnh); nút bài sau trong đảo lớn không còn sát mép.
- **Viên đảo lúc nghỉ:** ngoài giờ còn hiện thời tiết (biểu tượng + nhiệt độ) và hẹn giờ/bấm giờ đang chạy; viên đảo tự dài ra khi có thêm thông tin.
- **Thẻ đồng hồ** (bấm vào đảo khi không có nhạc, hoặc **chuột phải** vào đảo bất cứ lúc nào):
  - Giờ, ngày và thời tiết.
  - Hẹn giờ: các nút +1, +5, +10, +25 phút (bấm nhiều lần để cộng dồn), tạm dừng/chạy tiếp, xoá. Hết giờ thì đảo hiện "Hết giờ" và kêu chuông 2 giây một lần trong 1 phút, bấm vào đảo để tắt.
  - Bấm giờ: chạy/dừng, đặt lại, hiển thị đến 1/10 giây.
  - Pin: pin máy này (đang sạc hay không) và pin các thiết bị Bluetooth đang kết nối có báo pin (tai nghe, chuột...).
- **Pin yếu:** khi pin máy hoặc thiết bị Bluetooth xuống còn 15% mà không sạc, đảo báo một lần (tự ẩn sau 8 giây); sạc lên trên 15% thì lần sau mới báo lại.
- **Thời tiết** dùng thành phố đặt ở Settings > Dock > Thời tiết (hoặc vị trí máy nếu bật ở đó), cập nhật 30 phút một lần. Chưa đặt thành phố thì không hiện.
- Các công tắc "Thời tiết khi đảo rảnh", "Pin thiết bị Bluetooth", "Thẻ pin yếu" trong Settings > Islet đã có tác dụng.

## Islet 0.3.0 (04/12/2026), trên rustyfiles 1.1.0

Giai đoạn 2: nhạc. Nguồn nhạc là phiên phát nhạc của Windows, nên Spotify, YouTube trên trình duyệt, Apple Music, ... đều hiện.

- **Viên đảo khi có nhạc:** dài ra, hiện ảnh bìa nhỏ, tên bài (dài quá thì chạy chữ liên tục sau 1 giây đứng yên) và 4 cột sóng nhạc nhảy theo khi đang phát, đứng yên khi tạm dừng.
- **Bấm lần 1, thẻ trình phát:** ảnh bìa, tên bài, ca sĩ, tên ứng dụng; thanh tiến độ bấm hoặc kéo để tua, thời gian đã phát và còn lại; các nút lùi 10 giây, bài trước, phát/dừng, bài sau, tới 10 giây; nút loa bên phải mở danh sách thiết bị phát (bấm một thiết bị là chuyển âm thanh sang đó).
- **Bấm lần 2, đảo lớn:** lời bài hát chạy theo nhạc (dòng đang hát to và đậm, dòng trước và hai dòng sau mờ), cùng nút điều khiển và thanh tiến độ. Lời lấy miễn phí từ LRCLIB, không có thì thử NetEase; chỉ gửi tên bài, ca sĩ và độ dài bài.
- **Bấm lần 3** (hoặc rời chuột khỏi đảo khoảng 5 giây): thu về viên đảo.
- **Hiệu ứng thẻ nhạc:** vòng sáng quanh ảnh bìa. Neon (sáng đều), Breathe (sáng mờ chậm), Pulse (nhịp nhanh) đã có; EQ là cột sóng nhạc; Không có thì tắt hẳn. Các hiệu ứng còn lại tạm hiện như Neon. Màu theo skin (màu nhấn của Windows) hoặc theo ảnh bìa.
- Các công tắc Nhạc trong Settings > Islet đã có tác dụng: tắt "Nhạc" là đảo không theo dõi nhạc nữa; tắt "Lời bài hát" là không tải lời.
- Không có nhạc thì đảo vẫn như 0.2.x (giờ và thẻ đồng hồ).

## Islet 0.2.1 (04/12/2026), trên rustyfiles 1.1.0

Sửa lỗi của 0.2.0.

- Chữ trong thẻ lớn không còn tự xuống dòng khi vẫn còn chỗ; dòng quá dài thì hiện "..." thay vì tràn ra ngoài.
- Animation mượt hơn:
  - Kính đi theo đảo ngay trong cùng khung hình (trước đây chậm một nhịp nên mép kính bị giật).
  - Hình dạng và độ bo góc của kính gửi cho bộ máy kính một lần mỗi khung hình thay vì hai lần.
  - Vùng nhận chuột của cửa sổ chỉ đổi 2 lần mỗi lần mở/thu (trước đây đổi ở mọi khung hình, Windows phải vẽ lại cả cửa sổ).
  - Chữ trong đảo được dàn sẵn ở kích thước cuối, đảo chỉ "mở dần" ra nên chữ không nhảy dòng giữa chừng.

## Islet 0.2.0 (04/12/2026), trên rustyfiles 1.1.0

Giai đoạn 1: khung đảo.

- Bật Settings > Islet > "Hiện đảo" là đảo hiện ở giữa mép trên màn hình; tắt là đảo biến mất. Đảo chạy thành tiến trình riêng (`rustyfiles.exe --islet`), vẫn chạy khi đóng cửa sổ Rustyfiles, tắt theo khi bấm Thoát ở icon khay.
- Kính của đảo chính là kính HyperGlass của Dock (cùng bộ máy, cùng các thanh trượt Frost/Tint/Refraction/Saturation), chỉ khác độ bo góc.
- Lúc nghỉ đảo là viên thuốc hiện giờ. Bấm vào thì đảo nở ra thành thẻ lớn (giờ to, ngày, có độ nảy nhẹ); bấm lần nữa hoặc rời chuột khỏi thẻ khoảng 2,5 giây thì thu lại.
- Kéo đảo sang trái/phải dọc mép trên; thả gần giữa thì tự bắt về giữa.
- Có chương trình toàn màn hình (game, video) trên màn hình đó thì đảo ẩn đi.
- Các cài đặt đã có tác dụng: kích thước, màn hình (chính hoặc màn hình có con trỏ, chọn lúc đảo bật), tốc độ hoạt ảnh, đảo sáng. Tắt hoạt ảnh của Windows/Rustyfiles thì đảo đổi kích thước tức thì.
- Chưa có: nhạc, pin, gửi file, clipboard (các giai đoạn sau). Vị trí sau khi kéo chưa được nhớ khi bật lại.

## Islet 0.1.0 (04/12/2026), trên rustyfiles 1.1.0

Giai đoạn 0: nền.

- Tách khỏi app gốc: không tự cập nhật từ rustyfiles gốc nữa (nếu không, bản cập nhật sẽ thay mất Islet). Mục Giới thiệu ghi "+ Islet 0.1.0".
- Settings có mục mới **Islet** ngay dưới Dock (gắn nhãn Thử nghiệm), chứa các cài đặt của Islet 1.0.8:
  - Đảo: bật đảo, kích thước, màn hình, tốc độ hoạt ảnh, đảo sáng, nhường chỗ cho cửa sổ khác, hiện đảo khi chụp/quay, thông báo.
  - Nhạc: đang phát nhạc, lời bài hát, hiệu ứng thẻ nhạc, màu hiệu ứng.
  - Đồng hồ và thời tiết: thời tiết khi đảo rảnh.
  - Pin và Bluetooth: pin thiết bị Bluetooth, thẻ pin yếu 15%.
  - Clipboard: lịch sử clipboard, dán nhanh.
  - Chia sẻ file: nhận file trong mạng.
  - Chụp và quay màn hình: chụp màn hình, quay màn hình, vùng quay, số khung hình, con trỏ, làm nổi con trỏ, micro, âm thanh hệ thống.
- Cài đặt được lưu ngay (bảng `[islet]` trong `data\settings.toml`). Chúng có tác dụng khi từng phần xong; mỗi nhóm ghi rõ giai đoạn.
- Không mang sang: AI Hub, tài khoản/đám mây, ngôn ngữ và giao diện riêng của Islet (dùng của Rustyfiles).
