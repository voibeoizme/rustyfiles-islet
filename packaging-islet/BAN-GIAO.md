# Bàn giao: Rustyfiles + Islet

Tài liệu này để bất kỳ ai (người hay công cụ AI khác như Cursor, Codex, Copilot...) mở repo là làm tiếp được.
Cập nhật: 06/12/2026, Islet 0.12.2, nền rustyfiles 1.1.2. Bản mới nhất trên GitHub Releases: `islet-v0.12.2`.

## 1. Đây là gì

- Repo `voibeoizme/rustyfiles-islet` (đang để **công khai** trên GitHub), nhánh `main`. Là bản fork của [rustyfiles](https://github.com/gelenmedya/rustyfiles) (Özer Güzel, MIT), không tự cập nhật từ bản gốc (đã tắt: `installer::UPDATES_FROM_UPSTREAM = false`). Bản mới của rustyfiles gốc được gộp tay: `git fetch https://github.com/gelenmedya/rustyfiles.git refs/tags/vX.Y.Z:refs/tags/upstream-vX.Y.Z` rồi `git merge upstream-vX.Y.Z`; khi xung đột thì giữ việc đã xoá các workflow CI/release/sign của bản gốc, và giữ `AGENTS.md` của fork ở đầu.
- Dùng cá nhân, không thương mại. Bộ cài và bản zip được đăng lên GitHub Releases của repo (chủ repo đồng ý 06/12/2026).
- Islet là một "đảo" kiểu Dynamic Island ở mép trên màn hình, gộp vào Rustyfiles: trang cài đặt ở **Settings › Islet** (ngay dưới Dock), còn đảo chạy thành tiến trình riêng `rustyfiles.exe --islet`.
- Hướng sản phẩm: chỉ chạy trên máy, không cloud, không tài khoản. Chỉ phần gửi file qua mạng LAN dùng mạng. Nguồn ngoài (lời bài hát, thời tiết) phải miễn phí.

## 2. Công nghệ

- Rust (bản MSVC trên Windows), giao diện GPUI qua `gpui-kit 0.9`, API Windows qua crate `windows 0.62`.
- Chỉ chạy trên Windows. Trên Linux chỉ kiểm tra biên dịch được (xem mục 5).

## 3. Bản đồ code

| Chỗ | Làm gì |
| --- | --- |
| `crates/rf-app/src/islet/` | Toàn bộ Islet trong app |
| `islet/mod.rs` | `VERSION` của Islet, khởi động đảo |
| `islet/settings.rs`, `page.rs` | Cài đặt `[islet]` và trang Settings › Islet |
| `islet/island.rs` | Trạng thái và hành vi của đảo (View, Tab, Act, thông báo, chuyển cảnh) |
| `islet/views.rs` | Vẽ mọi thứ trên đảo (viên đảo, thẻ, Trang chủ, hàng tab) |
| `islet/shape.rs` | Kích thước, hiệu ứng co giãn (thuần, có test) |
| `islet/control.rs` | Lệnh gửi tới đảo qua pipe `rustyfiles-islet` (từ app chính, menu chuột phải): `stop`, `reload`, `share`, `tools`, `tool-done`. **Mỗi tin nhắn một dòng**: pipe tách theo dòng, các phần trong tin nhắn ngăn bằng tab |
| `islet/picker.rs` | Khung chọn vùng quay màn hình, mở trên mọi màn hình |
| `islet/clock.rs`, `clips.rs`, `notes.rs`, `lyrics.rs`, `downloads.rs`, `share.rs`, `phone.rs` | Hẹn giờ/báo thức, clipboard, ghi chú, lời bài hát, tải xuống, gửi file, nhận từ điện thoại |
| `islet/tools_window.rs` | Trang **Công cụ** văn phòng: từ 0.11.10 là một trang của cửa sổ Rustyfiles (`Location::Tools`, mục ở chân thanh bên trên Cài đặt), không còn là cửa sổ riêng. Đảo mở nó bằng `rustyfiles.exe --tools=<số công cụ> <file...>`; xong việc thì báo đảo qua pipe (`control::tool_done`) |
| `islet/shot_window.rs` | Cửa sổ vẽ lên ảnh chụp màn hình và lên trang PDF |
| `crates/rf-tools/` | Công cụ văn phòng (PDF, ảnh, gộp Excel, Office qua COM). Tách riêng để sau này đi cùng Islet độc lập |
| `crates/rf-isletlan/` | Giao thức gửi file LAN của Islet (UDP 47293, TLS TCP 47294) |
| `crates/rf-send/` | Gộp "Gửi file" (Ferry của Rustyfiles + Islet) |
| `crates/rf-win/` | Mọi lời gọi Windows: `office.rs`, `ocr.rs`, `record.rs`, `annotate.rs`, `weather.rs`, `toasts/`... |
| `crates/rf-app/src/dock/` | Dock của Rustyfiles (kính `IslandGlass` mà đảo cũng dùng) |
| `crates/rf-app/locales/vi.json` | Bản dịch tiếng Việt |
| `packaging-islet/` | CHANGELOG, hướng dẫn chạy, file .bat, công cụ dịch |

## 4. Luật làm việc (chủ repo đã chốt)

1. **Liền mạch là quan trọng nhất.** Mọi thứ phải có khoảng thở, không sát mép. Lề đảo 20 px, khoảng cách giữa các thẻ 16 px (`shape::HOME_PAD`, `HOME_GAP`). Hàng tab và nút trên cùng giữ nguyên cỡ ở mọi tab (`shape::HEAD_*`); đảo đổi rộng thì hàng này giãn ra hai bên.
2. Đảo dùng kính `IslandGlass` của Dock.
3. Chữ dài không vừa thì chạy chữ (marquee), không cắt.
4. Gộp popup vào chính đảo, hạn chế mở cửa sổ riêng.
5. Không làm giao diện/skin/theme cho đảo.
6. Phiên bản Islet 3 số, số thứ 2 và 3 tối đa 10 rồi quay vòng (0.10.10 → 0.11.0... 1.0.10 → 1.1.0). Mỗi thay đổi lên một số.
7. Mỗi bản thêm một mục tiếng Việt lên đầu `packaging-islet/CHANGELOG.md` (ngày, những gì đổi, viết cho người dùng đọc).
8. Không bật GitHub Actions build (tốn phút). Build trên máy (mục 5).
9. Chưa chép thư mục `data\` giữa các bản (mỗi bản portable có `data\` riêng).

## 5. Build và kiểm tra

**Trên PC của chủ repo (Windows):** bấm đúp `Build Islet.bat` (có chạy test) hoặc `Build Islet (nhanh, bo test).bat` ở gốc repo. Chúng gọi `packaging-islet\build.ps1`: `git pull` nhánh đang mở, chạy test, build release, đóng gói vào `dist\Rustyfiles-Islet-<phiên bản>.zip` (thư mục `dist` ở gốc repo, không đưa lên git) kèm thư mục đã giải nén (mở `Mo Rustyfiles.bat`). Có công cụ `vpk` thì script làm thêm **bộ cài** `dist\Rustyfiles-Islet-<phiên bản>-Setup.exe` (Velopack, như bản gốc làm: cài cho người dùng hiện tại vào `%LocalAppData%\rustyfiles`, có shortcut, có gỡ cài đặt, không cần quyền admin; tên gói `rustyfiles` như bản gốc, nên trên máy có Rustyfiles gốc thì nó cài đè lên; cập nhật tự động vẫn tắt). Cài `vpk` một lần: `dotnet tool install -g vpk --version 1.2.161` (cùng bản với crate `velopack`). **Đăng lên GitHub Releases:** `build.ps1 -Release` (cần `gh` đã đăng nhập; chỉ đăng commit đã push và không còn thay đổi chưa commit) tạo release `islet-v<phiên bản>` với bộ cài và bản zip, ghi chú lấy từ mục CHANGELOG của bản đó; cùng phiên bản thì thay file. Repo đang **công khai**, nên ai cũng tải được; chủ repo đã đồng ý đăng công khai (06/12/2026). Sau mỗi lần build, đăng release. Bản chi tiết của tài liệu này: `packaging-islet/BAN-GIAO-CHI-TIET.md`.

Làm tay, từ gốc repo:

```
cargo test -p rf-app
cargo build --release -p rf-app -p rf-dialog -p rf-shellguard
```

Gói portable gồm: thư mục `current\` (rustyfiles.exe, directlook.exe, rustyfiles-shellguard.exe, rustyfiles_dialog.dll, LICENSE), file rỗng `.portable`, cùng `CHANGELOG.md`, `GHI-CHU.md`, `Mo Rustyfiles.bat` từ `packaging-islet/` (xem `.github/workflows/build.yml`, bước Pack). Cần Visual Studio Build Tools có Windows SDK (fxc.exe cho shader).

**Trên Linux (chỉ kiểm tra biên dịch):**

```
cargo check --target x86_64-pc-windows-gnu -p rf-app --tests
cargo test -p rf-tools
```

Lưu ý: thoát Rustyfiles bản gốc trước khi chạy bản này (trùng tên tiến trình và pipe).

## 6. Dịch tiếng Việt

- Chuỗi trong code viết tiếng Anh: `t!("Merge PDF")`.
- `locales/vi.json` dùng khoá là mã FNV-1a 32 bit (hex) của chuỗi tiếng Anh.
- Cách thêm: ghi cặp "tiếng Anh": "tiếng Việt" vào `packaging-islet/tools/vi_islet.json`, rồi từ `crates/rf-app` chạy:

```
python3 ../../packaging-islet/tools/vi_add.py src/islet/views.rs,src/islet/tools_window.rs locales/vi.json ../../packaging-islet/tools/vi_islet.json
```

Script in ra các chuỗi còn thiếu bản dịch (bỏ qua các chuỗi chỉ là định dạng như `{n}`).

## 7. Thêm một tính năng trên đảo (mẫu)

1. Thêm cài đặt (nếu cần) ở `islet/settings.rs` và mục trên `page.rs`.
2. Thêm trạng thái/hành vi ở `island.rs`. Nếu cần hình dạng mới, thêm hằng ở `shape.rs` và nhánh ở `Island::size_with`.
3. Vẽ ở `views.rs`. Dùng `me.k` (cỡ đảo trong cài đặt) cho mọi kích thước: `px(16. * k)`.
4. Việc chặn lâu (file, mạng, COM) chạy trên luồng riêng, không chạy trên luồng giao diện. Mở cửa sổ mới qua `cx.defer` (mở trong lúc đang update entity sẽ làm GPUI panic).
5. Lời gọi Windows đặt trong `rf-win`, logic thuần đặt chỗ test được.
6. Dịch, tăng `VERSION`, ghi CHANGELOG, commit, push.

## 8. Lưu ý khi làm tiếp (bài học 05–06/12/2026)

1. **Không dời cửa sổ hay mở cửa sổ ngay trong lúc đang cập nhật một entity GPUI.** Dời qua `cx.foreground_executor().spawn(...)`, mở qua `cx.defer(...)`. Dời cửa sổ sang màn khác khi đang cập nhật làm đảo văng ("RefCell already borrowed", sửa ở 0.12.1).
2. **Tin nhắn giữa hai tiến trình (pipe) là một dòng.** `rf_win::single_instance` tách theo dòng; nhiều file thì ngăn bằng tab (lỗi "không khả dụng" ở 0.12.2).
3. **Kiểm tra bằng `cargo build -p rf-app`, không chỉ `cargo test`.** Đánh dấu `#[cfg(test)]` một hàm vẫn được code thật dùng thì test vẫn qua mà build hỏng (đã gặp với `Timer::add`).
4. **Sửa file bằng script Python trong heredoc của bash dễ làm hỏng `\t`, `\r`, `\n`.** Ưu tiên công cụ sửa trực tiếp; sửa xong thì build lại.
5. **Code của Rustyfiles gốc** (`workspace.rs`, `folder_view.rs`, `lib.rs`, `dock/thin.rs`, `rf-core`): fork đã sửa ở đây (trang Công cụ, chân thanh bên, Dock luôn mỏng). Gộp bản gốc mới sẽ có xung đột ở các file này; giữ phần của fork.
6. **Test của bản gốc có lý do.** Ví dụ Dock mỏng giữ icon tại chỗ để icon đang trỏ không trượt khi Dock to ra; vì vậy chỉ dồn icon khi bật "Luôn giữ Dock mỏng".
7. **Tiến trình:** đảo là `rustyfiles.exe --islet`, app chính và đảo nói chuyện qua pipe; dữ liệu bản cài ở `%APPDATA%\rustyfiles` (có `crash.log`, `rustyfiles.log`), bản portable ở `data\`.
8. **Quy trình mỗi lần build:** tăng `VERSION`, ghi CHANGELOG, commit, push, rồi `build.ps1 -NoPull -Release` (test, build, zip, bộ cài, đăng release `islet-v<ver>`).

## 9. Đang dở và việc tiếp theo

- **Chưa thử trên máy thật (chỉ biên dịch và test):** quay màn hình (0.10.9), cuộn lăn của thẻ Đồng hồ (0.11.6), Dock luôn mỏng (0.11.5), kéo đảo sang màn 2 sau bản sửa (0.12.1), trang Công cụ nhận file từ đảo (0.12.2), đảo báo khi Công cụ xong (0.12.0).
- **Islet Next (app độc lập):** đã có lộ trình 6 bước (tách phần dịch và kính `IslandGlass` ra crate riêng → crate `rf-islet` với giao diện `Host` → `islet.exe` có cài đặt, công cụ, chụp màn hình riêng → hai app cùng tồn tại → bộ cài `islet-next` → thử), ước 5–8 phiên. Chủ repo **gác lại** (06/12/2026), còn một câu hỏi: máy có cả hai thì Rustyfiles bỏ đảo của mình hay tự tắt khi có Islet Next.
- Trên log có lỗi lặp "hit-testing window controls ... RefCell already borrowed" (06/12 02:50 UTC), chưa rõ cửa sổ nào; xem lại nếu còn thấy.
- **Gộp giờ, điều khiển, thông báo của Dock lên đảo:** mới là kế hoạch, chưa duyệt. Chủ repo hoãn lại (05/12/2026) để kiểm tra và dọn dẹp trước. Tài liệu: https://claude.ai/artifact/Nbj2xxCkuZXb234YhhLYuL (4 bước, 4 câu hỏi chờ chủ repo).
- Gửi file: chưa có "quên thiết bị tin cậy" và đo tốc độ khi đảo đang giữ phần nhận.
- Quay màn hình chưa được xác nhận trên màn hình thật. 0.10.9 làm lại theo cách của Islet 1.0.8 (chụp khi có bộ đệm trống, NV12 trên mọi nhân, khung cách đều, đồng hồ 1 ms khi quay).
- Sau này: tách Islet thành app độc lập (không cần Rustyfiles). Phần đã tách sẵn: `rf-tools`, `rf-isletlan`, `rf-send`.
- App Android đồng hành (gửi file LAN) là dự án riêng, cùng giao thức `rf-isletlan`.
- Repo đang ở rustyfiles gốc **1.1.2** (gộp ở 0.10.6, thêm crate `rf-convert` của bản gốc). Bản gốc mới hơn thì gộp theo cách ở mục 1 khi chủ repo muốn.
- 0.10.5 đưa lại tab **Pin thiết bị** trên đảo to (từ bản Codex của chủ repo); hàng tab giờ có 5 tab, `shape::HUB_W` = 574.
