# Rustyfiles + Islet: nhật ký thay đổi

Bản cá nhân, dựa trên [rustyfiles](https://github.com/gelenmedya/rustyfiles) của Özer Güzel (giấy phép MIT, xem `current/LICENSE`).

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
