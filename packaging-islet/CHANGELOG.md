# Rustyfiles + Islet: nhật ký thay đổi

Bản cá nhân, dựa trên [rustyfiles](https://github.com/gelenmedya/rustyfiles) của Özer Güzel (giấy phép MIT, xem `current/LICENSE`).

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
