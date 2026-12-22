# Tài liệu bàn giao: Rustyfiles + Islet

> Bản lưu lịch sử 0.12.2. Dùng [BAN-GIAO.md](BAN-GIAO.md) cho hiện trạng, quy định và lệnh build hiện hành. Mặc định dùng Fast.

Cập nhật: 06/12/2026, Islet 0.12.2 trên rustyfiles 1.1.2. Bản tóm tắt ngắn hơn là `packaging-islet/BAN-GIAO.md`; file này là bản chi tiết (nguyên tắc giao diện, việc đã bỏ, việc còn mở).

Tài liệu này để bất kỳ ai (người hoặc một công cụ AI khác: Cursor, Copilot, Codex, Claude khác…) tiếp tục phát triển mà không cần đọc lại lịch sử trò chuyện.

---

## 1. Dự án là gì

- **Rustyfiles**: trình quản lý file cho Windows viết bằng Rust (giao diện GPUI), mã nguồn mở MIT của Özer Güzel (`gelenmedya/rustyfiles`). Có Dock, control centre, DirectLook (xem nhanh), HyperDownload, v.v.
- **Islet**: một app "đảo động" (dynamic island) trên Windows, bản gốc 1.0.8 viết bằng C#/WPF (bộ cài ở `C:\Users\phamk\Downloads\Islet-1.0.8`).
- **Dự án này**: bản cá nhân, chép toàn bộ tính năng của Islet vào Rustyfiles, viết lại bằng Rust. Đảo chạy thành tiến trình riêng `rustyfiles.exe --islet`.
- **Mục tiêu sau cùng**: tách Islet thành app độc lập (cài được mà không cần Rustyfiles). Xem mục 9.

## 2. Repo, thư mục, máy

| Thứ | Ở đâu |
|---|---|
| Repo (riêng tư) | https://github.com/voibeoizme/rustyfiles-islet, nhánh `main` |
| Bản clone trên PC | `C:\Users\phamk\Downloads\rustyfiles-islet` |
| Bản đóng gói | `C:\Users\phamk\Downloads\rustyfiles-islet\dist` (không đưa lên git) |
| Islet gốc 1.0.8 (tham khảo) | `C:\Users\phamk\Downloads\Islet-1.0.8` (bộ cài, CHANGELOG, GHI-CHU) |
| Máy build | PC "VOIBEODESKTOP", Windows 11, Rust stable MSVC, VS 2022 Build Tools (MSVC 14.44, Windows SDK 10.0.26100) |

## 3. Build

### Cách nhanh nhất
Ở gốc repo `C:\Users\phamk\Downloads\rustyfiles-islet`:
- Bấm đúp **`Build Islet.bat`**: git pull, chạy test, build release, đóng gói zip (khoảng 10–15 phút).
- Bấm đúp **`Build Islet (nhanh, bo test).bat`**: bỏ test (khoảng 6–10 phút).

Cả hai gọi `packaging-islet\build.ps1`:
```powershell
powershell -ExecutionPolicy Bypass -File packaging-islet\build.ps1 [-SkipTests] [-NoPull] [-Repo <path>] [-OutDir <path>]
```
Script làm: `git pull --ff-only` → `cargo test -p rf-app` → `cargo build --release -p rf-app -p rf-dialog -p rf-shellguard` → đọc VERSION từ `crates/rf-app/src/islet/mod.rs` → tạo `<repo>\dist\Rustyfiles-Islet-<VERSION>\` (thư mục `current\` gồm `rustyfiles.exe`, `directlook.exe`, `rustyfiles-shellguard.exe`, `rustyfiles_dialog.dll`, `LICENSE`; file `.portable`; `CHANGELOG.md`, `GHI-CHU.md`, `Mo Rustyfiles.bat` lấy từ `packaging-islet\`) → nén thành `.zip` và chép changelog ra `dist`.

**Cùng số phiên bản thì bản cũ trong `dist` bị xoá và ghi đè.**

### Build tay (cho người phát triển)
```powershell
cd C:\Users\phamk\Downloads\rustyfiles-islet
cargo run --release -p rf-app --bin rustyfiles          # chạy app
cargo run --release -p rf-app --bin rustyfiles -- --islet   # chỉ chạy đảo
cargo test -p rf-app                                     # bộ test chính (~1330 test, 12 test bỏ qua là benchmark/chạy tay, bình thường)
```
Thử mà không đụng cài đặt thật:
```powershell
$env:RUSTYFILES_CONFIG_DIR = "$env:TEMP\rf-test"; $env:RUSTYFILES_MULTI_INSTANCE = "1"
cargo run -p rf-app --bin rustyfiles
```

### GitHub Actions
Không dùng nữa (từ 18/12/2026). Repo không còn workflow nào; luôn build trên PC bằng `packaging-islet/build.ps1`.

## 4. Cấu trúc mã nguồn

### Các crate (`crates/`)
| Crate | Vai trò |
|---|---|
| `rf-app` | App chính: cửa sổ, Settings, Dock, control centre, **và toàn bộ đảo Islet** (`src/islet/`) |
| `rf-win` | Mọi thứ của Windows: kính HyperGlass (`glass/`), Dock, trạng thái hệ thống (`sysstatus/`: media, âm thanh, pin, Bluetooth, độ sáng DDC/CI), thông báo (`toasts/`), dán nhanh, Office COM (`office`), PDF (`look/pdf.rs`), v.v. |
| `rf-isletlan` | Giao thức gửi file LAN của Islet (tương thích Islet PC và Islet Android) |
| `rf-nearby` | Giao thức gửi file của Rustyfiles (trước gọi là Ferry): mDNS, QUIC + TLS 1.3, ghép đôi mã 6 số, máy tin cậy |
| `rf-send` | "Gửi file" hợp nhất: một danh sách thiết bị trên cả 2 giao thức + điện thoại qua QR. Thuần logic |
| `rf-tools` | Công cụ văn phòng: PDF (lopdf), PDF → ảnh (Windows.Data.Pdf), bảng tính (calamine, rust_xlsxwriter), Word/Excel/PowerPoint qua Office |
| `rf-core`, `rf-archive`, `rf-jxl`, `rf-player`, `rustdecoder`, `rf-dialog`, `rf-shellguard`, `rf-mac` | Phần của Rustyfiles gốc |

### Đảo Islet: `crates/rf-app/src/islet/`
| File | Nội dung |
|---|---|
| `mod.rs` | `VERSION` (số phiên bản Islet), khởi động tiến trình đảo |
| `island.rs` | Trái tim: struct `Island`, các `View` (Rest, Clock, Player, Big, Notice, Share, Offer, Paste, Phone…), chuyển cảnh (`go`, `next_view`), sự kiện, khởi động cửa sổ, kính |
| `views.rs` | Toàn bộ phần vẽ: viên đảo, viên nhạc, thẻ, tab Trang chủ, bong bóng, vòng sáng, chạy chữ |
| `shape.rs` | Kích thước các hình (PILL, MUSIC_PILL, CLOCK_CARD, PLAYER, BIG…), hoạt ảnh, chạy chữ, vị trí kéo |
| `acts.rs` | Quy tắc "1 đảo chính + tối đa 2 bong bóng" (nhạc, hẹn giờ, bấm giờ, tải, quay…) |
| `bubble.rs` | Cửa sổ bong bóng |
| `clock.rs` | Hẹn giờ, bấm giờ, báo thức |
| `lyrics.rs` | Lời bài hát (LRCLIB, NetEase) |
| `clips.rs`, `notes.rs`, `folders.rs` | Lịch sử clipboard, ghi chú, thư mục |
| `note_window.rs`, `shot_window.rs`, `tools_window.rs`, `picker.rs` | Các cửa sổ riêng: ghi chú, chú thích ảnh chụp, công cụ, chọn thiết bị |
| `share.rs`, `phone.rs`, `room.rs`, `links.rs` | Gửi/nhận file, điện thoại qua QR |
| `downloads.rs` | Tiến trình HyperDownload trên đảo |
| `settings.rs`, `page.rs` | Cài đặt Islet (bảng `[islet]` trong `settings.toml`) và trang Settings > Islet |
| `control.rs` | Bật/tắt tiến trình đảo từ app chính, tự khởi động lại khi văng |

## 5. Quy ước bắt buộc

1. **Số phiên bản**: sửa `VERSION` trong `crates/rf-app/src/islet/mod.rs`. Dạng 0.x.y.
2. **Changelog**: thêm mục mới trên cùng `packaging-islet/CHANGELOG.md`, **viết tiếng Việt**, cho người dùng đọc (mô tả hành vi, không mô tả code).
3. **Commit**: tiêu đề dạng `Islet 0.12.2: <việc đã làm>` (tiếng Anh).
4. **Chữ trên giao diện**: luôn bọc bằng `t!("…")`. Khoá gốc là **chuỗi tiếng Thổ Nhĩ Kỳ** (theo Rustyfiles gốc), tiếng Anh nằm trong `crates/rf-app/src/i18n_en.rs`. Chuỗi mới của Islet thường dùng tiếng Anh làm khoá. Bản dịch nằm ở `crates/rf-app/locales/<mã>.json` (khoá là mã băm FNV-1a). Thêm chữ mới thì chạy `python scripts/i18n_source.py` rồi **thêm bản tiếng Việt vào `locales/vi.json`** (thiếu thì giao diện hiện tiếng Anh). Kiểm tra bằng `scripts/i18n_check.py`.
5. **Không đọc entity `Island` trong lúc nó đang được cập nhật** (GPUI panic "already being updated"). Mở cửa sổ mới từ trong `Island` thì dùng `cx.defer(...)`. Cửa sổ con nhận dữ liệu khi tạo, không đọc `Island` trong `render`. Đây là lỗi văng đảo ở 0.9.0.
6. **Cửa sổ mở từ đảo** phải gọi `rf_win::window::bring_to_front(hwnd)` (đảo không nhận tiêu điểm, Windows sẽ chặn đưa cửa sổ lên trên).
7. **Mỗi bản phải qua `cargo test -p rf-app`** trước khi đóng gói.
8. **Code mới không gắn chặt vào `rf-app`** khi không cần (để sau tách Islet ra app riêng). Tính năng dùng chung thì viết thành crate riêng (như `rf-send`, `rf-tools`).

## 6. Nguyên tắc giao diện (người dùng đã chốt)

- **Liền mạch là quan trọng nhất.** Hàng tab và hàng nút tròn trên cùng của đảo to phải **giống hệt nhau về kích thước, khoảng cách** ở mọi tab. Đảo có thể đổi cỡ theo tab, nhưng hàng trên không co giãn. Khi đảo giãn ngang, cụm tab bám mép trái, cụm nút trượt theo mép phải.
- **Không bao giờ sát mép**: một khoảng đệm viền chung (khoảng 16–20 px × hệ số cỡ) quanh mọi nội dung, một khoảng cách chung giữa các thẻ/hàng. Không đủ chỗ thì làm đảo to ra, không cắt nội dung.
- Bám theo Islet gốc (ảnh chụp và CHANGELOG ở `Islet-1.0.8`), trừ những gì đã bỏ.
- Bong bóng luôn tròn, có icon theo việc ở giữa và vòng sáng chạy theo thời gian/tiến độ.
- Bấm vào đảo luôn mở đúng việc đang ở đảo chính, không nhớ tab cũ.
- Đảo phồng nhẹ (~3%) khi rê chuột, lún nhẹ khi nhấn. Tôn trọng "tắt hoạt ảnh" của Windows.
- Hoạt ảnh vẽ theo tần số màn hình (`request_animation_frame`), không dùng hẹn giờ 33 ms.
- Viên đảo khi nghỉ: thời tiết · ngày · giờ (giờ 24h, ngày dd/MM/yyyy).
- Đang nghe nhạc: bấm lần 1 ra thẻ điều khiển nhạc đầy đủ, bấm lần 2 ra đảo to. Thanh tiến độ kéo được. Không có thẻ chỉ có nút phát/dừng.
- Ưu tiên gộp mọi thứ vào chính đảo, hạn chế mở cửa sổ hay popup riêng.
- Nguồn ngoài (lời bài hát LRCLIB + NetEase, thời tiết) phải miễn phí.

## 7. Đã quyết định bỏ

Theme/skin đảo (kể cả nền ảnh), các hiệu ứng thẻ nhạc (chỉ giữ cột sóng nhún theo nhịp), tab Pin cũ (tab "Pin thiết bị" hiện nay là bản người dùng tự thêm lại trong 0.10.5, giữ nguyên), Phiên AI / AI Hub, tài khoản/đám mây, LibreOffice (Word → PDF dùng Office có sẵn), chữ "Ferry" trên giao diện (gộp thành "Gửi file"; máy tin cậy tự nhận file).

## 8. Đã có (tóm tắt, chi tiết trong CHANGELOG)

Khung đảo + kính HyperGlass, nhạc + lời bài hát + chọn loa, đồng hồ/hẹn giờ/bấm giờ (có vòng)/báo thức (báo lại), thời tiết (thành phố hoặc vị trí, dự báo 7 ngày trên tab Trang chủ), pin + thông báo Wi-Fi/Bluetooth, clipboard + dán nhanh + thư mục, ghi chú (cửa sổ riêng, định dạng, việc cần làm, nhắc nhở, ảnh), gửi file hợp nhất (LAN Islet, Rustyfiles, điện thoại QR, gửi thư mục dạng zip), tiến trình HyperDownload, chụp màn hình có chú thích + OCR, quay màn hình, bong bóng giọt nước, thẻ đồng hồ nhỏ, đảo trượt vào khi sát mép, nhớ vị trí, Esc, nhường chỗ cửa sổ, ẩn khi chụp/quay, icon khay, theo nền đơn màu của Dock, tab Trang chủ, công cụ văn phòng 3 đợt. Ngoài đảo: chuột phải thùng rác trên Dock (Mở / Dọn sạch), bấm đúp thanh độ sáng để về mặc định.

**Từ 0.10.7 đến 0.12.2 (05–06/12/2026):** nút nhạc đảo to giống thẻ nhạc; đảo thu lại theo cách của Islet 1.0.8 (`cubic-bezier(0.22, 1.05, 0.32, 1)`, nội dung cũ biến mất ngay, nội dung mới hiện dần); quay màn hình làm lại (bộ đệm xoay vòng, NV12 trên mọi nhân, khung cách đều, đồng hồ 1 ms); X của thẻ mã QR quay về trang trước hoặc thẻ gửi file; chữ chạy không bị cắt chân; cửa sổ ghi chú theo theme app; đảo kéo được sang màn khác và nhớ màn đó, khung chọn vùng quay phủ mọi màn; bấm ra ngoài đảo là thu; Dock "Luôn giữ Dock mỏng" (icon dồn lại); thẻ Đồng hồ kiểu điện thoại (Hẹn giờ · Bấm giờ · Báo thức, cuộn lăn, mốc hay dùng, tối đa 12 báo thức); nút đặt cờ trên thẻ bấm giờ nhỏ; thẻ gửi file thoáng hơn và có "Mở bộ công cụ văn phòng"; Công cụ thành trang của Rustyfiles (chân thanh bên, trên Cài đặt), HyperDownload là mục cố định ở chân thanh bên; đảo vẫn báo khi Công cụ xong; bộ cài Velopack và đăng GitHub Releases; hướng dẫn `HUONG-DAN-ISLET.html` trong gói portable (bản xem: https://claude.ai/artifact/QMAtPLqnnZ6SfL4wtao86G).

## 9. Việc còn mở

1. **Kiểm tra lại giao diện đảo to trên máy** (khoảng đệm, hàng tab liền mạch, chữ tiếng Việt cho tab Trang chủ). 0.10.3–0.10.5 đã sửa (0.10.5 lấy cách sửa hàng Biên độ/Độ ẩm/Gió từ bản Codex của chủ repo). Lưu ý: tab **Pin thiết bị đã được đưa trở lại** ở 0.10.5 (theo bản Codex), dù trước đó từng quyết bỏ.
1b. **Đã lên rustyfiles gốc 1.1.2** ở 0.10.6. Bản gốc mới hơn thì gộp theo cách ở `BAN-GIAO.md` khi chủ repo muốn.
2. **Gộp phần phải của Dock vào đảo** (CHƯA DUYỆT, chỉ là kế hoạch; chủ repo hoãn lại để kiểm tra, dọn dẹp trước): giờ/lịch, control centre (`dock/cc_model.rs`, `dock/control_centre.rs`), thông báo (`rf_win::toasts`, `dock/notif_view.rs`) lên đảo; Dock chỉ giữ icon khay. Kế hoạch 4 bước: (1) tách phần dùng chung ra crate, (2) điều khiển + lịch trên đảo, (3) thông báo trên đảo, (4) công tắc làm gọn Dock, tự hiện lại khi đảo tắt/ẩn. Người dùng còn cần trả lời: giữ chuông dự phòng trên Dock? thanh âm lượng khi bấm phím cứng? thông báo hiện nội dung hay chỉ tên app? làm lúc nào?
3. **Giữ dữ liệu khi lên bản mới**: mỗi bản portable có thư mục `data\` riêng nên cài đặt bị về mặc định. Người dùng để sau, khi gần hoàn thiện.
4. **Tách Islet thành app độc lập (Islet Next)**: crate `rf-islet` + `islet.exe`. Các chỗ đảo đang dùng của `rf-app`: settings, prompt, dock (kính), t!, look, background, theme, ferry, hyperdownload, snip, workspace, và trang Công cụ (nay nằm trong Rustyfiles: Islet Next cần lại cửa sổ Công cụ riêng). Lộ trình 6 bước và câu hỏi còn treo: xem `BAN-GIAO.md` mục 9. Chủ repo gác lại (06/12/2026).
5. **Chưa thử trên máy thật** các thay đổi 0.10.9–0.12.2 liệt kê ở `BAN-GIAO.md` mục 9. Lưu ý khi làm tiếp (GPUI, pipe, kiểm tra build): `BAN-GIAO.md` mục 8.

## 10. Dữ liệu và log khi gỡ lỗi

Trong mỗi bản portable `rustyfiles-islet\dist\Rustyfiles-Islet-<ver>\data\`:
- `settings.toml`: cài đặt (bảng `[islet]`, thành phố thời tiết `dock_weather_city`)
- `crash.log`: panic (văng), có dòng lỗi
- `rustyfiles.log`, `shell-guard.log`
- `islet-notes.json`, `islet-clips.json`, `islet-state.json` (vị trí đảo)

## 11. Gợi ý khi giao cho công cụ khác

- Cho công cụ đọc file này, `packaging-islet/CHANGELOG.md` và `crates/rf-app/src/islet/` trước.
- Yêu cầu tuân thủ mục 5 và mục 6.
- Sau mỗi thay đổi: `cargo test -p rf-app`, sửa VERSION + CHANGELOG, commit, rồi chạy `Build Islet.bat` để có bản thử.
