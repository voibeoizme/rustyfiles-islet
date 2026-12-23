# Bàn giao: Rustyfiles + Islet & Islet Next

Tài liệu này để bất kỳ ai (người hay công cụ AI khác như Cursor, Codex, Copilot...) mở repo là nắm được kiến trúc, quy trình build/phát hành và các cạm bẫy kỹ thuật để làm tiếp ngay.
**[Islet 0.14.2](https://github.com/voibeoizme/rustyfiles-islet/releases/tag/islet-v0.14.2) trên Rustyfiles 1.3.2, Windows x64** đã phát hành ngày 23/12/2026 từ nhánh `main`. Chỉ build khi chủ dự án yêu cầu rõ. **Mặc định dùng Fast**. Chỉ dùng Release khi chủ dự án yêu cầu bản Release hoặc phát hành chính thức.

**Cập nhật bàn giao sau mỗi thay đổi.** Trước khi kết thúc công việc, cập nhật chính file này bằng tiếng Việt. Ghi phần đã sửa, đường dẫn hoặc lệnh liên quan, kiểm tra đã chạy và phần còn chờ. Sau khi build hoặc phát hành, ghi commit nguồn, nơi lưu gói và trạng thái phát hành. Sửa thông tin cũ nếu đã thay đổi. Giữ phần hiện trạng ở đầu file, chi tiết lịch sử ở `CHANGELOG.md`.

**Release 0.14.2 trên GitHub (23/12/2026).** Mã nguồn `019de9e5` trên main, gồm tối ưu hiệu năng, Auto Hide và Now Playing. Hai Setup.exe và hai ZIP của Rustyfiles + Islet và Islet Next trong `dist/islet-0.14.2-release-019de9e5`. Đã kiểm tra PE và phiên bản Velopack của hai bộ cài, CRC cả bốn gói, SHA-256 các EXE/DLL của ứng dụng bên trong khớp `target/release`, hai ZIP có .portable và CHANGELOG đã cập nhật tiêu đề Release cục bộ. Đã đẩy main và dùng `gh release create islet-v0.14.2` với đúng 4 gói Release có sẵn. GitHub báo Latest, tag trỏ tới `019de9e5`, kích thước và SHA-256 cả 4 tệp khớp bản cục bộ. Chưa cài thử, chưa ký số. CHANGELOG bên trong ZIP giữ nguyên tiêu đề cục bộ lúc đóng gói. Thư mục `dist/islet-0.14.2-local` là bản cũ.

- `packaging-islet/build.ps1 -NoPull -ReleaseBuild -SkipTests -OutDir dist/islet-0.14.2-release-019de9e5` dùng kết quả kiểm thử cùng mã nguồn bên dưới. Nhật ký `target/build-release-019de9e5.log`. Cargo mất 18 phút 08 giây, cả đóng gói 18 phút 46 giây với `CARGO_BUILD_JOBS=3`, `CARGO_INCREMENTAL=0`, ThinLTO và 4 codegen units. Máy Ryzen 7 5700X (8 nhân, 16 luồng), RAM 16 GB, có lúc còn khoảng 3 GiB trống. Có thể thử 6 tác vụ và đo thời gian ở lần sau, chưa thay mặc định.

**Hiệu năng Dock và đảo (23/12/2026), đã phát hành trong 0.14.2.** Bản Fast `01097cf7` bên dưới chưa có thay đổi này. Đo trước khi sửa trên ba tiến trình đang chạy, tệp EXE cài trên máy có SHA-256 khác `target/fast/rustyfiles.exe`. Trong 25 giây, tổng CPU khoảng 0,31% trên máy 16 luồng logic. Hai luồng `rf-glass` và luồng `rf-bluetooth` của đảo dùng nhiều thời gian CPU nhất. Chưa có phép đo CPU/GPU hoặc thời gian khung hình toàn ứng dụng sau sửa.

- `rf-glass/src/{crossproc,engine}.rs` lọc cửa sổ ẩn và thu nhỏ trước khi đọc thuộc tính. Chế độ Session lấy ngay khung nền có sẵn khi hình dạng đổi và nền còn dùng được. Sau khi vẽ, lệnh mới vẫn đánh thức bộ vẽ. Giữ cơ chế loại trừ cửa sổ giữa các tiến trình và đường dự phòng Desktop Duplication.
- `rf-app/src/dock/{middle,host}.rs` dùng lại vị trí gốc của biểu tượng đến khi danh sách, độ rộng hoặc chế độ tiêu đề thay đổi. Chế độ chỉ ẩn khi bị che dùng một lượt quét nền cho mọi màn hình, bỏ kết quả nếu vùng đã đổi. Giữ ngưỡng mép và độ trễ tự hiện.
- `rf-islet/src/{acts,island,views}.rs` dùng sự kiện chuột và chỉ vẽ tiếp khi hiệu ứng đang chạy, kiểm tra dự phòng khi mất sự kiện rời đảo. Bỏ vẽ nội dung khi ẩn, chỉ lấy nhịp khi thấy nhạc, dùng lại số đo tiêu đề, danh sách mục và giảm cấp phát trong mỗi khung. Giảm định dạng giờ thừa. `rf-win/src/dock/fullscreen.rs` trả trạng thái toàn màn hình cùng thông tin cửa sổ trước, đảo kiểm tra trên luồng nền và bỏ kết quả khi đổi màn hình.
- `rf-win/src/sysstatus/bluetooth.rs` cho phép đổi nhịp trên cùng luồng. Khi xem pin thiết bị, đọc ngay rồi mỗi 3 giây. Khi chạy nền, nhận sự kiện Windows và kiểm tra nhanh trong 20 giây sau sự kiện, sau đó mỗi 120 giây. Pin Bluetooth thay đổi mà Windows không gửi sự kiện có thể cập nhật chậm hơn khi đóng thẻ.
- Đo riêng bằng chương trình cục bộ trong `target`. `scan_compare.rs` so sánh 1.000 cặp lượt lọc Win32, danh sách HWND giống nhau, trung vị 432 → 85 µs, p95 495 → 99 µs. `perf_matrix.rs` dùng hàm trích từ mã, mô phỏng 257.040 khung Dock với 4.284 lượt tính bố cục, kết quả bằng cách cũ. Rê chuột đứng yên 10 giây ở 60 Hz với hiệu ứng mặc định, riêng hover cần 23 khung kể cả lúc vào thay vì 600. Đây là mô phỏng, không đo FPS thực tế.
- `target/perf_autohide.rs` kiểm tra 497.280 tổ hợp che thanh trên tối đa 3 màn hình, 2.462.040 tọa độ chuột và 3.000 chu kỳ ẩn/hiện, đều qua. Trong mẫu 30 giây khác của phiên cài sẵn, chỉ 14/426 luồng tăng thời gian CPU theo bộ đếm Windows, tổng bộ nhớ thường trú khoảng 323 MiB (`target/perf-running.log`).
- Kiểm thử trên mã cuối bằng `cargo test --locked -j 1 -p rf-app -p rf-win -p rf-islet -p islet-next -p rf-glass --lib --bins --tests --no-fail-fast`. Đã qua 5.268 kiểm thử trong 5 bộ chính, bỏ qua 76 theo cấu hình. Xem `target/perf-verified.log` và kết quả chạy lại toàn bộ rf-app với `-- --test-threads=1` trong `target/perf-app-serial.log` (2.087 qua, 19 bỏ qua). Ca ngôn ngữ chập chờn ở transfer_view đã qua riêng và tuần tự. Nếu chạy từ Codex qua vcvars và Windows PowerShell lỗi nạp Compress-Archive, dùng `$env:PSModulePath="$env:WINDIR\system32\WindowsPowerShell\v1.0\Modules"` riêng cho tiến trình thử để dùng mô-đun hệ thống. `git diff --check` sạch.
- Chưa thử giao diện thật. Khi thử, kiểm tra đổi cạnh, tự ẩn khi bị che, kéo ghim và bật tiêu đề, rê qua khe đảo tách, đổi thẻ lúc phát nhạc, tạm dừng 10 giây, mở thẻ Pin, kết nối tai nghe, vào và thoát toàn màn hình, kéo đảo qua màn hình khác DPI. So sánh cùng màn hình, tần số quét và nền với bản Fast trước.

**Build Fast gần nhất (23/12/2026, 11:16).** Mã nguồn `01097cf7`, Islet 0.14.2 trên Rustyfiles 1.3.2. Hai ZIP và hai Setup.exe của Rustyfiles + Islet và Islet Next trong `dist/fast` đã thay bản `c9e56088` cùng số phiên bản. Dùng `packaging-islet/build.ps1 -NoPull -SkipTests` vì các kiểm thử bên dưới đã qua trên cùng mã nguồn. Nhật ký `target/build-fast-01097cf7.log`. Đã kiểm tra CRC hai ZIP, SHA-256 của 6 tệp EXE/DLL so với `target/fast`, nội dung CHANGELOG và tiêu đề PE hai bộ cài. Chưa cài thử, chưa phát hành. Script lấy số phiên bản từ `crates/rf-islet/src/lib.rs`, chưa có bộ đếm riêng cho Fast.

**Rà soát Auto Hide, đã phát hành trong 0.14.2.** Dock hỗ trợ trái, phải, dưới. Mép trên chỉ kích hoạt ở hai góc thuộc vùng của Dock dọc. Trong `crates/rf-app/src/dock/host.rs`, `autohide_pointer` giới hạn cả vùng hiện 2 pixel và vùng giữ mở trong màn hình sở hữu Dock, hủy đếm khi mất tọa độ chuột. Đổi cạnh xóa thời gian chờ cũ và dừng trượt theo hướng cũ. Tắt hiệu ứng hoặc tắt tự ẩn trong lúc đang trượt cũng trả cửa sổ về đúng vị trí. `dock/control.rs` báo ngay cho Dock khi đổi 5 tùy chọn tự ẩn thay vì chờ quét tệp mỗi 5 giây.

- Đã mô phỏng 2.462.040 trường hợp tọa độ với 4 bố trí màn hình và 5 độ rộng, 3.000 vòng ẩn/hiện có ngắt chờ, mở bảng, cửa sổ che và toàn màn hình. Thử riêng bằng các hàm trích từ mã hiện tại trong `target/autohide_matrix.rs` và `target/autohide_matrix.log` (tệp cục bộ). Các kiểm thử chính nằm trong `dock/host.rs`, `dock/control.rs` và `rf-win/src/dock/layout.rs`.
- `cargo test --locked -j 1 -p rf-app -p rf-win -p rf-islet -p islet-next --lib --bins --tests --no-fail-fast` qua 5.075 kiểm thử ở bốn bộ chính, 76 bỏ qua, không lỗi. Nhật ký `target/dock-autohide-audit.log`. `git diff --check` sạch.
- Chưa thử giao diện thật trên mã mới. Dock thử nghiệm có thể dùng chung pipe với phiên đang chạy dù đổi thư mục cấu hình. Cần kiểm tra thao tác đổi cạnh khi đang trượt, mở Start, chuyển màn hình và thoát toàn màn hình trên bản Fast mới.

**Dock tự ẩn bên trái, đã phát hành trong 0.14.2.** Trong `crates/rf-win/src/dock/layout.rs`, `edge_point` đổi tọa độ pixel thành `-1 - x` khi phản chiếu sang cạnh trái. Cách cũ dùng `-x` khiến pixel ngoài cùng rơi đúng biên loại trừ của `edge_axes`. Cả hai cạnh dọc dùng chung vùng kích hoạt 2 pixel, độ trễ và chuyển động trong `rf-app/src/dock/host.rs`. Đã chạy `cargo test --locked -p rf-win --lib`, qua 2.864, bỏ qua 57, gồm kiểm thử đối xứng hai mép trên 3 vị trí màn hình. Nhật ký `target/dock-left-autohide.log`. `git diff --check` sạch. Chưa thử trực tiếp trên Dock đang chạy. Khi thử, bật tự ẩn, đưa chuột sát mép trái và giữ qua độ trễ, sau đó đối chiếu cạnh phải và màn hình phụ.

**Now Playing, đã phát hành trong 0.14.2.** Trong `crates/rf-islet/src/acts.rs`, `MusicPause` đếm từ lúc Windows báo ngừng phát. Cập nhật metadata khi đang dừng không gia hạn. Sau 10 giây, vòng kiểm tra 250 ms của `island.rs` ẩn hoạt động nhạc và bong bóng nhạc, đóng thẻ phát về idle hoặc hiện hoạt động còn chạy. Giữ tab đang mở trên đảo lớn. Phát lại đặt lại bộ đếm và hiện nhạc. Nếu Windows xóa phiên, nhạc biến mất ngay như trước. Dùng chung cho Islet và Islet Next. Đã chạy `cargo test --locked -p rf-islet -p islet-next --lib --bins --tests --no-fail-fast`, qua 124/124, gồm hai ca tạm dừng mới, nhật ký `target/now-playing.log`. `git diff --check` sạch. Chưa thử trực tiếp với Spotify hoặc trình duyệt.

**Build Fast trước (23/12/2026), đã được thay thế.** Mã nguồn `c9e56088`, phiên bản 0.14.2, gồm sửa ChatGPT, bộ chọn giao diện, chỉnh ảnh và bố cục thông báo. Bốn gói ZIP và Setup.exe của Rustyfiles + Islet và Islet Next ở `dist/fast` thay thế gói ngày 22/12. Dùng Rustyfiles-Islet-0.14.2-Setup.exe để thử Dock. Chưa phát hành, chưa chạy cài đặt hay thử giao diện. Đã kiểm tra CRC hai ZIP, đối chiếu 6 tệp EXE/DLL với `target/fast` và kiểm tra đầu MZ của hai bộ cài.

Chạy `packaging-islet/build.ps1 -NoPull -SkipTests` sau khi các kiểm thử liên quan đã qua, 3 tác vụ Cargo, incremental, mất 8 phút 29 giây biên dịch và khoảng 9 phút 05 giây cả đóng gói. Nhật ký `target/build-fast-chatgpt.log`.

**Dock ghim ChatGPT (23/12/2026).** Máy này có cửa sổ không đặt mã riêng, tiến trình báo `com.openai.codex`, mục ghim là `OpenAI.Codex_2p2nqsd0c76g0!App`. Manifest có App và Skydive cùng trỏ đến ChatGPT.exe. Trong `crates/rf-win/src/dock/identity.rs`, khi manifest không phân biệt được, hỏi Windows theo PID và đối chiếu họ gói qua `apps.rs`, giữ mã riêng của cửa sổ và web app. `cargo test --locked -p rf-win --lib` qua 2.863, bỏ qua 57. `cargo run --locked -p rf-win --example dock_probe` trên máy này trước có hai dòng ChatGPT, sau còn một dòng pinned running windows=1. Chưa thử bấm Dock thực tế. Chưa phát hành.

**Chụp ảnh và thông báo (23/12/2026), đã phát hành trong 0.14.2.** Trong mục chụp của Islet và Islet Next, `screenshot_edit_first` mặc định tắt và `screenshot_autosave` mặc định bật để giữ hành vi cũ. Khi chỉnh trước, thanh công cụ nằm trên vùng chụp trong cửa sổ không viền đặt theo màn hình có phần giao lớn nhất. Enter hoặc Ctrl+C xác nhận, Ctrl+Z hoàn tác, Esc hủy. Tắt tự lưu vẫn sao chép, cho phép OCR trong bộ nhớ, Lưu hoặc Lưu và gửi từ thẻ. Chỉnh lại sau khi đã tự lưu tạo ảnh mới, bản gốc vẫn còn. Khảm điểm ảnh không đảm bảo che kín dữ liệu nhạy cảm.

- Hai trình chụp `rf-app/src/snip/mod.rs` và `islet-next/src/snip.rs` nhận `--snip-out=-` để chuyển vùng ảnh BGRA qua stdout cho `rf-islet/src/screenshot.rs` mà chưa ghi tệp hay clipboard. Không ghi log vào stdout trong chế độ này. Đường dẫn tệp kiểu cũ và cách gọi HyperSnip từ Dock vẫn giữ nguyên. Xem thêm `rf-islet/src/{island,shot_window,views}.rs` và `rf-win/src/annotate.rs`.
- Thông báo có tệp sau chuyển đổi và tải xuống dùng `FILE_RESULT` trong `rf-islet/src/shape.rs`. Dòng tên và trạng thái giới hạn chiều rộng, biểu tượng giữ kích thước, các nút ở hàng riêng. Thẻ ảnh chụp cũng chia hai hàng. Không tự đóng khi chuột đang ở trên thẻ kết quả.
- Đã chạy `cargo test --locked -j 1 -p rf-app -p rf-win -p rf-islet -p islet-next --lib --bins --tests --no-fail-fast`. Bốn bộ chính có 5.066 kiểm thử qua, 76 bỏ qua, không lỗi. Nhật ký `target/snip-ui.log`. Đã kiểm tra `git diff --check`.
- Chưa thử trực tiếp trên Windows. Cần thử Word sang PDF tên dài ở 80% và 115%, chụp trên hai màn hình khác DPI, kiểm tra hủy không đổi clipboard, khảm rồi dán, OCR, gửi và bốn tổ hợp cài đặt.

**Giao diện sau bản Fast (23/12/2026), đã phát hành trong 0.14.2.** RustyFiles giữ bộ chọn giao diện chính. Dock và Islet có bộ chọn riêng, mỗi nơi có thể chọn Theo RustyFiles. Islet Next độc lập dùng Theo ứng dụng để theo cửa sổ Islet Next. Đồng bộ trên đảo áp dụng tông sáng, tối hoặc đen OLED, không nhập toàn bộ màu và phông chữ của theme ngoài.

- `rf-islet/src/settings.rs` định nghĩa `SurfaceTheme`. `dock_theme` và `islet.theme` vắng mặt thì đọc các cờ cũ `dock_adaptive_tone`, `dock_bar_app_theme` và `islet.light`. Cấu hình đã chọn rõ có ưu tiên cao hơn. Chỉ phân giải giá trị đồng bộ trong bản chạy, giữ lựa chọn gốc khi ghi file.
- Xem `rf-app/src/dock_page.rs`, `dock/{control,host,look}.rs`, `islet/{page,control,host}.rs`, `rf-islet/src/{glass,island}.rs` và `islet-next/src/{config,settings_win}.rs`. Tự động dùng độ sáng sau kính khi có dữ liệu. Hệ thống dùng tông Windows của thanh hệ thống cho Dock và của ứng dụng cho đảo. Đen OLED dùng nền đặc.
- Đã chạy `cargo test --locked -j 1 -p rf-app -p rf-win -p rf-islet -p islet-next --lib --bins --tests --no-fail-fast` trên mã cuối. Bốn bộ chính có 5.061 kiểm thử qua, 76 bỏ qua, không lỗi. Nhật ký `target/themes-final.log`. `git diff --check` sạch.
- Chưa thử cửa sổ thật. Khi thử, đổi màu RustyFiles trong lúc chỉ Dock hoặc chỉ đảo đồng bộ, kiểm tra Start, lịch, bong bóng, chế độ tách, rồi khởi động lại.

**Build Fast trước (22/12/2026), đã bị thay thế.** Commit `20012886`, phiên bản 0.14.2, có cả sửa chiều rộng tên nghệ sĩ và đồng bộ tông sáng/tối giữa Dock với các bảng mở ra.  Chưa phát hành. Bốn gói Release cũ ở `dist/islet-0.14.2-local` từ `bac04842` cùng số phiên bản nhưng thiếu hai thay đổi này.

- Chạy `packaging-islet/build.ps1 -NoPull -SkipTests` với 3 tác vụ Cargo, bật incremental, dùng MSVC x64 và Velopack. Đã có 1.421 kiểm thử Dock và 2 kiểm thử chia chỗ tên nghệ sĩ qua riêng trước đó. Lần đầu tạo `target/fast` (6,21 GiB) mất 28 phút 28 giây biên dịch, tổng 29 phút 04 giây cả đóng gói. Lặp lại riêng lệnh Cargo khi mã không đổi mất 20,87 giây. Chưa đo khi sửa mã.
- Đã kiểm tra CRC hai ZIP, đối chiếu các chương trình và DLL trong ZIP với `target/fast`, kiểm tra định dạng PE của hai bộ cài. Bộ cài chưa ký số. Chưa chạy cài đặt hay thử giao diện. Nhật ký ở `target/build-fast-20012886.log` và `target/fast-warm-20012886.log`. Xem lệnh ở mục 5.

Ở `dock/band_backdrop.rs`, `bar_tone_locks` dùng tông thanh của từng màn hình cho các cụm khi thanh phủ lên chúng. Với MergeBar tự thích ứng, giữ cụm giữa tự đo nền vì đó là nguồn màu của thanh. Khi tông cụm giữa đổi, `dock/host.rs` cập nhật thanh ngay trong lần kiểm tra đó. Khi thử giao diện, dùng hình nền có hai góc sáng và giữa tối, mở Start và lịch, rồi chuyển qua lại giữa một thanh và các cụm tách.

Ở 0.14.2, giữ logic thu nhỏ trong `dock/thin.rs` riêng cho cạnh dưới. Khi bật thu nhỏ, cụm giữa co bằng hai bên lúc phóng to cửa sổ. Chế độ một thanh luôn giữ chiều cao nhỏ kể cả khi rê chuột hoặc mở menu. Dock dọc giữ nguyên chiều rộng của 0.14.1.

Khi hợp nhất `v1.3.2` (`2916fe12`), giữ `thin_wanted` trong Dock, `Slot::ShellSnip` cho phím dự phòng Win+Shift+S và xử lý riêng `--snip-out` cho Islet. Phần đăng ký PDF ở `default_fm.rs` dùng các hằng và hàm của `default_fm_undo.rs`. Rustyfiles đọc thêm phông chữ và tỉ lệ chữ, Islet Next vẫn dùng bảng màu chung. Giữ `rf-startup` cùng các crate của fork trong workspace.

## Bắt đầu phiên mới trên máy Windows khi làm trên main

1. Mở thư mục repo trên PC (`C:\Users\phamk\Downloads\rustyfiles-islet`) rồi chạy `git pull --ff-only`. `main` phải ở commit của mục "Trạng thái" bên dưới hoặc mới hơn.
2. Mở Claude Code trong thư mục đó. `CLAUDE.md` tự nạp `AGENTS.md` và file này; trả lời bằng tiếng Việt.
3. Việc nên làm đầu tiên là **thử kỹ bản 0.13.10 trên máy thật**, vì phần lớn giao diện chưa được thử. Bản zip là portable (có `.portable`, dữ liệu nằm trong `data\`, không đụng cài đặt thật). Các mục cần thử: đảo và mọi cửa sổ của Islet Next trên lớp vẽ mới (gpui-kit 1.0), nhấp phải logo Windows trên Dock, HyperTask trong menu Dock và Tiện ích bổ sung, ghi phím tắt chụp/quay, Dock trái với kiểu một thanh, chọn Rustyfiles PDF làm mặc định rồi mở `.pdf` từ Explorer.
4. Máy Windows build được trực tiếp bằng `packaging-islet\build.ps1` (cần MSVC và Windows SDK có `rc.exe`, dùng `vpk` 1.2.161 để tạo bộ cài, chỉ cần `gh` đã đăng nhập khi phát hành). Xem mục 5.

## Trạng thái để tiếp tục công việc

Cũng ở 0.14.2, `dock/model.rs` ghép mã ứng dụng trước khi ghép theo đường dẫn. `dock/middle.rs` kiểm tra lại sau 1,25 giây và sau mỗi 15 giây không có sự kiện. Trong `rf-islet/src/views.rs`, dùng chung `idle_battery` cho mọi bố cục, tránh cuộn phần trăm hoặc vẽ thêm viền cho đảo tách. Khi chỉnh âm lượng và độ sáng, dùng chiều rộng còn lại cho thanh mức. Khi trở về trạng thái nghỉ, `split_idle` vẽ đúng bố cục từ đầu. `rest::split_frames` mở dần khe giữa các nhóm và áp dụng `pill_hover` riêng theo vùng nhận chuột.

Chuyển động của Islet và Islet Next ở `rf-islet/src/shape.rs` dùng `dock::grow` khi mở, `dock::spring::curve` khi đóng như bảng điều khiển và `dock::magnify::Presence` cho rê chuột, nhấn. Tốc độ 1,4× mặc định tương ứng 220 ms mở và 160 ms đóng. Kiểm tra thêm trường hợp tắt hiệu ứng, đổi hướng khi chưa mở hết và chuyển chuột qua các khe.

Ở 0.14.1, Dock kiểm tra tín hiệu phiên của Islet và Islet Next trong `rf-islet/src/pipe.rs`. Khi có đảo, `dock/hyperisland` dừng các nguồn sự kiện trùng. Win+V của shell dùng lịch sử đang hoạt động trên đảo nếu có, không truyền dữ liệu clipboard qua pipe. Khi thử trên Windows, kiểm tra bật/tắt bằng Cài đặt và Thiết lập nhanh, đóng Islet Next, giữ phím âm lượng, đổi ngôn ngữ, Win+V và bật/tắt lịch sử. Giữ tên pipe của hai ứng dụng riêng.

Làm việc tại `C:\Users\phamk\Downloads\rustyfiles-islet`, trên nhánh `main` của fork. Bản 0.13.9 phát hành từ commit `1c3dd253` (code 0.13.9 `8e7fe126` cộng việc viết lại `.github/workflows/build.yml`); các commit sau đó chỉ sửa tài liệu. Commit `7e792641` hợp nhất tag upstream `v1.1.6` (`855359a5`). Các thay đổi từ 0.13.3 đến 0.13.7 đã được commit trên `main` sau commit hợp nhất đó; 0.13.8 hợp nhất tag upstream `v1.2.0`.

Khi hợp nhất 1.3.0 (tag `v1.3.0`, commit `e8df0b43`):

- **Lớp vẽ đổi** từ `gpui-kit 0.9` và `gpui-pre-windows` sang `gpui-kit 1.0` trên `rf-gpui`. `islet-next` đã bỏ phụ thuộc `gpui-pre-windows`. `open_window` giờ trả về Task, bỏ Task thì cửa sổ không mở. Code của Islet dùng `cx.open_window_sync` hoặc `rf_islet::ui::open_root_window_now`.
- **Menu chuột phải logo Windows** lấy nguyên cửa sổ riêng của upstream (`dock/sys_menu.rs`). Đã bỏ phần vá cũ của fork (`system_menu_only`, `rough_menu_w`, `start_system_menu_on`). Fork chỉ giữ `task_manager_label()` và nhánh `DockEdge::Left`.
- **Phím tắt toàn hệ thống** giữ kiểu `Slot` của fork trong `rf-win/src/hotkey.rs`. Phím dừng USB mới của upstream là `Slot::UsbStop`; `set_second` và `set_second_handler` gọi vào đó.
- **Khởi động** các dịch vụ chính đã chuyển sang `activate_main_services` trong `lib.rs`; `islet::control::start_if_wanted` nằm ở đó. Tiến trình `--islet` phải được loại khỏi `cursor_blur::MAIN_OWNER`.
- **Dock trái:** code mới của upstream vẫn chỉ biết cạnh phải, đã đổi như lần 1.2.0. Lần sau tìm `DockEdge::Right` trong phần upstream thêm vào.
- **Đã bỏ phần fork trùng với 1.3.0, dùng code upstream:** khoá và công tắc HyperTask (`dock_hypertask`, tắt sẵn), mục HyperTask dự phòng trong `addons.rs`, menu Thùng rác trên Dock, tuỳ chọn **Luôn giữ Dock mỏng** (`dock_always_thin`, thay bằng **Kiểu Dock → Luôn luôn một thanh**), bản vá bôi chọn chữ trong Cài đặt (gpui-base 1.0 tự xử lý). Đừng thêm lại khi hợp nhất. Fork chỉ giữ nhãn **(HyperTask)** trong menu.
- **`settings_reset.rs`:** mọi trường cài đặt mới của fork phải có trong `FIELD_NAMES` và một danh sách đặt lại, nếu thiếu thì test báo lỗi.
- **Kiểm thử 0.13.10 (19/12/2026, bản debug trên máy chủ dự án):** 5.739 đạt, 72 bỏ qua, 0 lỗi (`rf-islet`, `islet-next`, `rf-app`, `rf-win`, `rf-core`, `rf-shellguard`). Islet Next mở được đảo và cửa sổ Cài đặt. Chưa thử Rustyfiles trên cửa sổ thật.
- **Test chập chờn của upstream:** `transfer_view::tests::speeds_are_in_the_apps_own_sizes` đôi khi lỗi ("МБ" thay vì "MB") vì một test khác đổi ngôn ngữ cùng lúc. Chạy riêng thì đạt; gặp lỗi này thì chạy lại. Máy ít bộ nhớ (lỗi 1455) thì đặt `CARGO_BUILD_JOBS=1`.
- **Đã xoá toàn bộ `.github/workflows`.** Lần hợp nhất sau nếu upstream đưa lại thì xoá tiếp.

Khi hợp nhất 1.2.0: OCR dùng `rf-win/src/ocr.rs` của upstream, thêm `reads_vietnamese`, `recognize_text` và ưu tiên tiếng Việt. HyperTask theo upstream. Code Dock mới của upstream chỉ biết cạnh phải, đã đổi sang `!= DockEdge::Bottom` (`dock/host.rs`, `shell/live.rs`, `settings.rs`, `rf-win/src/dock/layout.rs`); lần hợp nhất sau cần soát lại chỗ này. Xem lịch sử theo từng phiên bản trong [CHANGELOG.md](CHANGELOG.md).

| Mốc | Thay đổi người dùng có thể thấy |
| --- | --- |
| 0.13.3 | Hợp nhất Rustyfiles 1.1.6. Fork tiếp tục có hai ứng dụng dùng chung lõi đảo: Rustyfiles + Islet và Islet Next cài độc lập. |
| 0.13.4 | Thanh bên xếp từ trên xuống **Công cụ → HyperDownload → Thùng rác → Cài đặt**. Đảo thu gọn xếp **thời tiết → giờ → ngày**. Sửa lỗi di chuột sau khi thả nút vẫn bôi chọn chữ trong Cài đặt. Các ô Công cụ văn phòng dùng chung kích thước, tính chiều cao theo chữ xuống dòng. |
| 0.13.4, giao diện | Islet Next có nền đen OLED, nhập bảng màu sáng/tối từ `theme.toml` của Rustyfiles, chọn Mica, Mica Alt, Acrylic, HyperGlass hoặc nền đặc. Bản độc lập lưu lựa chọn riêng. Điểm vào nằm trong `crates/islet-next/src/settings_win.rs` và `config.rs`. |
| 0.13.5 | **Vị trí Dock** có ba lựa chọn **Trái**, **Giữa** (cạnh dưới) và **Phải**. Thay đổi bao gồm vùng làm việc Windows và vị trí các cửa sổ bật ra ở cạnh Dock. |
| 0.13.6, HyperTask | Bổ sung HyperTask từ upstream sau mốc 1.1.6. Vào **Tiện ích bổ sung** để cài rồi bấm **Mở** trên thẻ HyperTask. Trong cài đặt Dock có lựa chọn dùng HyperTask khi gọi Trình quản lý tác vụ (từ 0.13.10 theo bản gốc: tắt sẵn, khoá `dock_hypertask`; dòng menu ghi **(HyperTask)** khi đã cài). |
| 0.13.6, PDF | Trong Rustyfiles, vào **Cài đặt → Tệp → Kho nén → Mở PDF bằng Rustyfiles → Ứng dụng mặc định**, rồi chọn **Rustyfiles PDF** cho `.pdf` trong Windows. Khi mở tệp, `--open-pdf` chuyển đường dẫn tới trình xem PDF của Công cụ. |
| 0.13.6, chụp và quay | Cài đặt Islet ở cả hai ứng dụng cho phép gán phím tắt toàn hệ thống khi đảo chạy. Từ 0.13.9 phím được ghi bằng cách bấm tổ hợp (`prompt::capture_shortcut` trong `rf-islet/src/ui.rs`), Backspace để tắt. Phím quay dùng để bắt đầu, huỷ đếm ngược hoặc dừng quay theo trạng thái hiện tại. |
| 0.13.6, nút Windows | Nhấp chuột phải mở danh sách công cụ hệ thống riêng. Sau khi dùng bản này, chủ dự án xác nhận nội dung Start đã ẩn nhưng vẫn thấy viền kính lớn trên desktop. |

### Sửa viền kính (0.13.7) — đã thay bằng cửa sổ riêng của upstream ở 0.13.10, vẫn cần thử trên cửa sổ thật

Viền trong ảnh báo lỗi bao quanh cửa sổ Start cũ. Bản 0.13.6 đã ẩn phần nội dung nhưng cửa sổ Windows vẫn chiếm toàn bộ kích thước bảng Start. Bản 0.13.7 sửa trong `crates/rf-app/src/dock/start.rs` và `panel.rs` để đặt kích thước cửa sổ theo menu đang hiện, kể cả khi chuyển từ Start đang mở sang menu chuột phải. Danh sách **Nguồn** và hộp xác nhận cũng có kích thước riêng. Đã biên dịch và qua test tự động, **chưa thử trên cửa sổ thật**.

Khi có bản thử mới, nhấp phải logo Windows lần lượt khi Start đang đóng, đang mở và vừa bắt đầu thu lại. Kiểm tra viền khít menu, nhấp ra desktop đóng được menu và chuột trái vẫn mở Start bình thường. Mở **Nguồn**, chọn một mục có bước xác nhận rồi **huỷ** để kiểm tra kích thước hộp con. Lặp lại với Dock trái/phải và màn hình có tỉ lệ hiển thị khác nếu có.

### Bản đã build và phạm vi kiểm thử

Bốn gói 0.13.9 (hai `-Setup.exe`, hai `.zip`) nằm trong release `islet-v0.13.9`. Chúng build ngày 16/12/2026 bằng GitHub Actions ([run 49746417933](https://github.com/voibeoizme/rustyfiles-islet/actions/runs/49746417933), nhánh `ci/islet-build`, commit `1c3dd253`), mất 37 phút. Bản build cục bộ cũ `dist/islet-0.13.9-local` (11/12) không còn dùng, vì không đối chiếu được với commit và không có kết quả test.

Kết quả test của lần build đó: **1.646 đạt, 12 bỏ qua, 0 lỗi** (`rf-app` 1.571, `rf-islet` 71, `islet-next` 4). Script không chạy bộ unit test riêng của `rf-win`. **Chưa thử trên máy thật:** việc chọn PDF mặc định và mở PDF từ Explorer, cài/mở HyperTask từ giao diện, đăng ký phím tắt và dừng quay ở cả hai ứng dụng, kính của menu chuột phải logo Windows, viền kính ở mục trên. Khi thử thẻ Công cụ, dùng tiếng Việt và cửa sổ hẹp để kiểm tra cả kích thước thẻ lẫn phần chữ cuối dòng.

### Hai câu hỏi đã chốt

- **Giữ desktop Windows khi dùng Dock.** Đã có sẵn tại **Cài đặt → Dock và vỏ hệ thống → Màn hình nền → Dùng màn hình nền riêng của Windows**. Chế độ này cần Explorer làm shell. Khi Rustyfiles thay Explorer làm shell, ứng dụng tự duy trì desktop riêng. Xem `desktop_page.rs` và `dock/parts.rs` trong `crates/rf-app/src`.
- **Độ nét khi chuyển Office sang PDF.** Mới trao đổi hướng cải tiến chất lượng xuất. Phần đã hoàn thành là mở và xem PDF. Nếu tiếp tục phần xuất, nên lấy một tài liệu mẫu có chữ nhỏ, hình và biểu đồ để so đầu ra trước khi chỉnh bộ chuyển đổi.

---

## 1. Tổng quan kiến trúc (1 workspace, 2 ứng dụng song song)

Repo `voibeoizme/rustyfiles-islet` (công khai trên GitHub, nhánh `main`) là fork cá nhân của [rustyfiles](https://github.com/gelenmedya/rustyfiles) (Özer Güzel, MIT). Từ bản **0.13.0**, repo chia sẻ 100% logic và giao diện đảo qua crate `crates/rf-islet` để xuất ra **2 ứng dụng chạy độc lập hoặc song song**:

1. **Rustyfiles + Islet** (`rustyfiles.exe` + tiến trình đảo `rustyfiles.exe --islet`, `directlook.exe`, `rustyfiles-shellguard.exe`, `rustyfiles_dialog.dll`): giữ đầy đủ các tuỳ biến Rustyfiles cá nhân, tích hợp đảo ở **Cài đặt › Dock và vỏ hệ thống › Islet** và nút bật trong **Thiết lập nhanh (Quick setup)**.
2. **Islet Next** (`islet.exe` ở `crates/islet-next`): bản đảo độc lập dành cho người không muốn dùng Rustyfiles. Gồm đầy đủ tính năng đảo: nhạc + lời bài hát (LRCLIB / NetEase) + chọn thiết bị âm thanh, đồng hồ/hẹn giờ/bấm giờ/báo thức, thời tiết 7 ngày (Open-Meteo), pin Bluetooth, lịch sử clipboard & Dán nhanh, ghi chú, chụp màn hình kèm chú thích/OCR (`--snip`), quay màn hình MP4, cửa sổ **Công cụ văn phòng** độc lập, chia sẻ file LAN + QR (`rf-isletlan` + `rf-nearby`), và cửa sổ **Cài đặt** riêng.
3. **Tự nhường chỗ khi chạy chung:** khi `islet.exe` (Islet Next) đang chạy và trả lời trên pipe `"islet-next"`, Rustyfiles tự dừng/không bật `rustyfiles.exe --islet` để không bao giờ hiện đè hai đảo; khi tắt Islet Next, Rustyfiles tự bật lại đảo nếu công tắc Islet trong Rustyfiles vẫn mở.
4. **Nguyên tắc sản phẩm:** chỉ chạy cục bộ trên máy Windows (MSVC + `gpui-kit 1.0` + `windows 0.62`), không cloud, không tài khoản, không skin/theme cho đảo; nguồn ngoài (lời bài hát, thời tiết) phải miễn phí. Cập nhật tự động từ rustyfiles gốc luôn tắt (`installer::UPDATES_FROM_UPSTREAM = false`).

---

## 2. Bản đồ code

| Đường dẫn | Vai trò |
| --- | --- |
| `crates/rf-islet/` | **Lõi Islet dùng chung** cho cả Rustyfiles + Islet và Islet Next |
| `rf-islet/src/lib.rs` | Hằng số `VERSION` (`"0.14.2"`), khai báo toàn bộ module chia sẻ |
| `rf-islet/src/flash.rs`, `rest.rs`, `lunar.rs` | Báo nhanh 1,5 giây, danh sách đảo lúc rảnh, đếm ngược và âm lịch UTC+7 |
| `rf-win/src/volkeys.rs`, `sysstatus/brightness.rs` | Nhận phím âm lượng, xác định màn hình trong bằng QueryDisplayConfig và chỉnh sáng ở luồng riêng |
| `rf-islet/src/host.rs` | Trait `Host` trừu tượng hoá host (`HostSettings`, `TraySpec`, `NearbyNews`, `DownloadsBridge`, mở Công cụ/Cài đặt, `--snip`, mở thư mục...) |
| `rf-islet/src/glass.rs` | `IslandGlass`, `Tone`, `Machine` tự chủ gọi thẳng `rf_win::glass` & `rf_win::dock::layout` (không phụ thuộc `crates/rf-app/src/dock/`) |
| `rf-islet/src/ui.rs` | `hwnd_of`, `raise`, `set_reveal_file`, `weather_code_label`, `theme::WindowPalette`, `prompt::ask_text` (kèm hộp thoại GPUI dựng sẵn) |
| `rf-islet/src/pipe.rs` | Giao thức pipe 1 dòng ngăn bằng tab (`STANDALONE_APP = "islet-next"`, `stop`, `reload`, `share`, `tools`, `tool-done`) |
| `rf-islet/src/i18n.rs`, `storage.rs` | `set_translator` hook cho `rf-app`, hoặc bảng FNV-1a nhúng sẵn `crates/rf-app/locales/vi.json` cho Islet Next; hook `app_dir` |
| `rf-islet/src/island.rs`, `views.rs`, `shape.rs` | Trạng thái đảo, vẽ giao diện đảo, kích thước & hiệu ứng (`HOME_PAD = 20`, `HOME_GAP = 16`, `HEAD_*`, `HUB_W`) |
| `rf-islet/src/tools_window.rs` | Bộ **Công cụ văn phòng** (`ToolsWindow` nhúng trong Rustyfiles và `open_standalone` + `StandaloneToolsWin` cho Islet Next) |
| `rf-islet/src/{acts,bubble,clips,clock,downloads,folders,links,lyrics,note_window,notes,phone,picker,room,settings,share,shot_window}.rs` | Các module tính năng của đảo (hẹn giờ, clipboard, ghi chú, lời nhạc, tải xuống, chia sẻ file LAN/QR, chú thích ảnh...) |
| `crates/islet-next/` | **Ứng dụng độc lập Islet Next (`islet.exe`)** |
| `islet-next/src/main.rs` | Hook Velopack (`auto_apply_on_startup(false)`), log `islet-next.log`/`crash.log`, CLI (`--snip`, `--settings`, `--tools`), single-instance pipe `"islet-next"`, khởi tạo GPUI & `apply_component_theme` |
| `islet-next/src/config.rs` | Đường dẫn dữ liệu (`ISLET_NEXT_CONFIG_DIR`, `.portable` → `data\`, `%APPDATA%\islet-next\settings.toml`), `StandaloneSettings`, palette Sáng/Tối/Theo hệ thống, `apply_component_theme`, khoá Run `IsletNext` |
| `islet-next/src/host.rs` | `StandaloneHost` thực thi `rf_islet::host::Host`, mở thư mục qua `explorer.exe /select`, gọi `--snip`, điều phối `UiAction` về luồng UI |
| `islet-next/src/settings_win.rs` | Cửa sổ **Cài đặt** độc lập Mica Fluent 9 mục (Chung + 8 nhóm Islet), lưu file + gửi `"reload"` live qua pipe |
| `islet-next/src/nearby.rs` | Wrapper `rf-nearby` gọn cho Islet Next + cửa sổ xác nhận mã ghép đôi |
| `islet-next/src/snip.rs` | Tiến trình `--snip --snip-out=<file>` chụp màn hình nhiều màn hình & trả đường dẫn ảnh cho đảo |
| `islet-next/assets/`, `build.rs`, `islet.rc` | Bộ icon `islet.` (`islet-light.png`, `islet-dark.png`, `islet.ico` 7 cỡ) và tài nguyên nhúng vào `islet.exe` |
| `crates/rf-app/src/islet/` | Phần nối Islet vào Rustyfiles (`mod.rs`, `host.rs` với `RustyfilesHost`, `page.rs`, `control.rs` có logic nhường chỗ `islet_next_running()`) |
| `crates/rf-app/src/suggest.rs` | Bảng **Thiết lập nhanh (Quick setup)** ở Trang chủ Rustyfiles (đã thêm mục `Item::Islet` ngay sau `Item::Dock`) |
| `crates/rf-tools/`, `rf-isletlan/`, `rf-nearby/`, `rf-send/`, `rf-win/` | Công cụ văn phòng, giao thức LAN, gửi file gần đây, và mọi lời gọi Win32/WinRT (`quickpaste.rs`, `weather.rs`, `weather_location.rs`, `glass/`, `window.rs`, `snip/`) |
| `packaging-islet/` | `build.ps1`, `CHANGELOG.md`, `HUONG-DAN-ISLET.html`, `Mo Rustyfiles.bat`, `Mo Islet Next.bat`, `tools/vi_islet.json`, `tools/vi_add.py` |

---

## 3. Tổng kết thay đổi gần đây (0.12.3 → 0.13.2)

- **0.12.3 (`45469c2f`):** Sửa lỗi giữ `Ctrl` + click chọn nhiều file trong Rustyfiles bị Dán nhanh (`rf-win/src/quickpaste.rs`) tự bật thẻ Dán và nuốt cú bấm (do sót hẹn giờ Win32 `KillTimer` và nhận nhầm `Ctrl + Left Click` ngoài con trỏ nhập chữ `I-beam`).
- **0.12.4 (`02d9a9f6`, `e8281903`):** Merge upstream **rustyfiles 1.1.4** (`upstream-v1.1.4`) vào `main`, đưa `Sub::Islet` vào bố cục Cài đặt mới (`Cat::Shell` trong `settings_nav.rs` / `settings_view.rs`).
- **0.13.0 (`2e0d26fe`):** Tách `crates/rf-islet`, tạo ứng dụng độc lập **Islet Next** (`crates/islet-next`), cài đặt cơ chế tự nhường chỗ trong `rf-app/src/islet/control.rs`, cập nhật `build.ps1` phát hành chung 4 tệp trong cùng mỗi tag `islet-v<ver>`.
- **0.13.1 (`0e94aa09`):** Sửa lỗi cửa sổ Công cụ bị màn hình trắng trên Islet Next (`apply_component_theme` đặt nền root `transparent_black()` + `StandaloneToolsWin` bọc Mica + `TitleBar`), và thiết kế lại hoàn toàn cửa sổ Cài đặt (`settings_win.rs`) theo chuẩn Windows 11 Mica Fluent.
- **0.13.2 (`a791fd40`):** Thay bộ icon mới `islet.` (`crates/islet-next/assets/islet.ico`); sửa nhãn thời tiết từ tiếng Thổ Nhĩ Kỳ sang tiếng Anh/Việt chuẩn (`rf_islet::ui::weather_code_label`) và tự tắt `weather_location` khi người dùng nhập thành phố ở Islet Next; tự thu đảo khi mở Cài đặt/Thời tiết từ đảo (`island.rs`, `views.rs`); thêm tuỳ chọn bật **Islet** trong **Thiết lập nhanh** (`suggest.rs`).

---

## 4. Luật làm việc (chủ repo đã chốt)

1. **Liền mạch & khoảng thở:** lề đảo 20 px, khoảng cách thẻ 16 px (`shape::HOME_PAD`, `HOME_GAP`); hàng tab/nút trên cùng giữ nguyên cỡ ở mọi tab (`shape::HEAD_*`).
2. **Hiệu ứng & chữ:** đảo dùng kính `IslandGlass`; chữ dài chạy chữ (marquee), không cắt cụt.
3. **Gọn nhẹ & riêng tư:** gộp popup vào đảo, không skin/theme cho đảo, không cloud/tài khoản.
4. **Không `cargo fmt`:** repo gốc không format bằng `rustfmt`; không chạy `cargo fmt` và không format lại các dòng không liên quan để dễ review/merge.
5. **Phiên bản & nhật ký:** `VERSION` nằm duy nhất ở `crates/rf-islet/src/lib.rs` (3 số, số thứ 2 và 3 tối đa 10 rồi quay vòng: `0.13.2 → ... → 0.13.10 → 0.14.0`). Mỗi bản cập nhật ghi 1 mục tiếng Việt lên đầu `packaging-islet/CHANGELOG.md`.
6. **Không dùng GitHub Actions** (chủ repo chốt lại ngày 18/12/2026): luôn build cục bộ qua `packaging-islet/build.ps1`. Repo không còn workflow nào. Đăng release là bước riêng, chỉ làm khi chủ repo yêu cầu.
7. **Ngôn ngữ giao tiếp:** chủ repo dùng tiếng Việt; trả lời bằng tiếng Việt.
8. **Build Fast mặc định.** Khi chủ dự án nói “build”, dùng Fast trên mã hiện tại. Giữ cache Cargo. Release cục bộ và đăng GitHub là hai yêu cầu riêng.
9. **Bàn giao sau mỗi thay đổi.** Cập nhật `packaging-islet/BAN-GIAO.md` theo quy định đầu file, kể cả khi chỉ sửa quy trình hoặc tài liệu.

---

## 5. Build, kiểm thử & phát hành

### Chạy trong môi trường phát triển (hoặc sandbox)
- Nếu chạy `cargo` trong môi trường không có sẵn biến MSVC (`link.exe` / `rc.exe`), nạp `vcvars64.bat` và đặt `RC`:
  ```powershell
  cmd /c "`"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat`" >nul && set `"RC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe`" && cargo test --offline -p rf-islet -p islet-next"
  ```
- Chạy bản thử Rustyfiles với cấu hình riêng để không đè cài đặt thật:
  `RUSTYFILES_CONFIG_DIR=<thư mục rỗng>` và `RUSTYFILES_MULTI_INSTANCE=1`.
- Chạy bản thử Islet Next với cấu hình riêng:
  `ISLET_NEXT_CONFIG_DIR=<thư mục rỗng>`.
- Lưu ý trong sandbox hạn chế quyền hệ thống, 2 test tạo `icacls` / junction `/J` trong `%TEMP%` (`grant_tests::app_packages_can_read_the_dialog_folder` và `organizer::tests::a_junction_to_a_protected_place_is_refused_like_the_place_itself`) chỉ qua khi chạy ngoài sandbox (như trong `build.ps1`).

### Build cục bộ và phát hành

Dùng PowerShell ở gốc repo và môi trường MSVC x64. Bảng dưới dùng `-NoPull` để build đúng cây làm việc hiện tại. Hai file BAT vẫn kéo mã mới theo quy trình cũ.

| Yêu cầu | Lệnh | Thư mục mặc định |
|---|---|---|
| Build thường | `powershell -NoProfile -ExecutionPolicy Bypass -File packaging-islet/build.ps1 -NoPull` | `dist/fast` |
| Chỉ Islet Next | Thêm `-NextOnly` | `dist/fast/next-only` |
| Build Release cục bộ | Thêm `-ReleaseBuild` | `dist` |
| Phát hành lên GitHub khi được yêu cầu rõ | Thêm `-Release` | `dist` và GitHub Releases |

- Fast dùng `cargo build --profile fast --locked` với cache `target/fast`, bật biên dịch tăng dần và tắt LTO. Tránh đặt `CARGO_INCREMENTAL=0` khi dùng Fast. Lần đầu cần tạo cache, thời gian phụ thuộc máy và phần mã thay đổi.
- `Build Islet.bat` chạy kiểm thử. `Build Islet (nhanh, bo test).bat` dùng `-SkipTests`. Cả hai mặc định dùng Fast. Chỉ dùng `-SkipTests` khi các kiểm thử liên quan đã qua trên đúng mã nguồn hoặc chủ dự án yêu cầu bỏ qua. Script không tự suy đoán kết quả cũ.
- Script tạo ZIP portable và bộ cài Setup.exe nếu có Velopack cho Rustyfiles + Islet và Islet Next. `-NextOnly` chỉ tạo gói Islet Next. Chọn `-OutDir` mới để giữ lại các gói cùng phiên bản. Không dọn cache khi chưa được yêu cầu.
- `-ReleaseBuild` dùng `target/release` và không đăng gì. `-Release` luôn dùng Release cho cả hai ứng dụng và đăng tag `islet-v<ver>` với ghi chú từ `CHANGELOG.md`. Cần cây làm việc sạch, HEAD đã push lên origin và `gh` đăng nhập. Không đăng gói Fast lên GitHub.

### Vị trí lưu dữ liệu của từng ứng dụng
- **Rustyfiles + Islet:** bản cài `%APPDATA%\rustyfiles\`, bản portable `<gốc>\data\` (`settings.toml` chứa `[islet]`).
- **Islet Next:** bản cài `%APPDATA%\islet-next\`, bản portable `<gốc>\data\` (`settings.toml`, `islet-next.log`, `crash.log`, thư mục `nearby\`).

---

## 6. Dịch tiếng Việt (`vi_add.py` & lưu ý trùng khoá)

- Mọi chuỗi giao diện mới trong `rf-islet`, `islet-next`, và phần Islet/Quick setup của `rf-app` viết bằng **tiếng Anh** trong `t!("...")`.
- Thêm cặp `"English": "Tiếng Việt"` vào `packaging-islet/tools/vi_islet.json`, sau đó chạy từ gốc repo:
  ```powershell
  python packaging-islet\tools\vi_add.py crates\rf-islet\src\ui.rs,crates\islet-next\src\settings_win.rs,crates\rf-app\src\suggest.rs crates\rf-app\locales\vi.json packaging-islet\tools\vi_islet.json
  ```
- **Lưu ý cực kỳ quan trọng về trùng khoá FNV-1a:** `vi.json` tra theo mã băm 32-bit FNV-1a của chuỗi tiếng Anh gốc. Một số từ đơn đã có nghĩa khác trong Rustyfiles:
  - `"Light"` đã ánh xạ thành `"Nhẹ"` (mức nén PDF) → chế độ giao diện phải dùng `"Light theme"` / `"Dark theme"`.
  - `"Clear"` đã ánh xạ thành `"Xoá"` (nút xoá) → nhãn thời tiết phải dùng `"Clear sky"`.
  - Luôn kiểm tra giá trị hiện có trong `vi.json` trước khi dùng từ tiếng Anh ngắn làm khoá `t!("...")`.
- **Không dùng tiếng Thổ Nhĩ Kỳ trong `crates/rf-islet`:** vì ở chế độ độc lập `rf_islet::i18n`, ngôn ngữ tiếng Anh trả thẳng key nguyên bản; nếu key là tiếng Thổ Nhĩ Kỳ thì bản tiếng Anh sẽ hiện tiếng Thổ Nhĩ Kỳ (đã gặp ở `weather_code_label` trước bản `0.13.2`).
- Script `vi_add.py` dùng regex `t!\("..."\)`, nên hay báo nhầm các lệnh `format!("...")` (kết thúc bằng `t!`) là `missing`; có thể bỏ qua các chuỗi có `{...}` ở dòng `missing:`.

---

## 7. Các lưu ý kỹ thuật & cạm bẫy khi sửa tiếp

**Từ 0.14.0** giữ quyết định nhận hoặc nhường phím đến hết lần nhả, kể cả khi có lặp phím hoặc đổi công tắc. Không tìm và giấu bảng Windows. Hook chỉ chuyển ba phím âm lượng sang luồng xử lý, phối hợp với `hyperwatch::HookUp`. Ứng dụng chạy quyền quản trị có thể vẫn làm bảng Windows hiện. Dùng `rest_list()` để đọc cả tệp cũ và mới. Hai khoá cũ `rest_weather` và `rest_date` chỉ dùng khi chưa có `rest_items`.

1. **Mọi cửa sổ GPUI dùng `MicaBackdrop` trên Islet Next (`Tools`, `Settings`, `PairView`):**
   - `gpui_kit::open_window` bọc cửa sổ bằng `gpui_component::Root`, mà `Theme` mặc định vẽ nền **trắng đục `#FFFFFF`**. Phải gọi `config::apply_component_theme(cx)` đặt `Theme::background = transparent_black()` và đồng bộ Light/Dark/System; nếu không, cửa sổ sẽ bị trắng toát hoặc xám bệt.
   - Luôn gọi `rf_win::window::set_dark_mode(hwnd, p.dark)` trong `render` mỗi khi `p.dark` đổi và dùng `TitleBar::window_options()` + `TitleBar::new()` để thanh tiêu đề khớp Mica Windows 11.
2. **Thứ tự đóng/mở cửa sổ từ đảo (GPUI panic & Z-order):**
   - Không mở hoặc di chuyển cửa sổ ngay khi đang cập nhật entity; dùng `cx.defer(...)` khi mở và `cx.foreground_executor().spawn(...)` khi dời.
   - Bất kỳ nút nào trên đảo mở cửa sổ riêng (`open_tools`, `open_settings`, `open_weather_settings`) **phải thu đảo ngay** (`if self.view != View::Rest { let v = self.rest_view(); self.go(v, cx); }`) trước khi mở. Lý do: `ui::raise` chỉ đặt cửa sổ mới lên `HWND_TOPMOST` trong 1 giây; nếu đảo vẫn đang mở to (`TOPMOST`), hết 1 giây đảo sẽ đè ngược lên trên cửa sổ vừa mở.
   - **Cửa sổ tạo ẩn (`show: false`) và chưa từng hiện vẫn nuốt chuột của ứng dụng XAML** (Sticky Notes, nút Explorer, menu chuột phải mới) trên Windows 11 26300, trong cả khung của nó. `WindowFromPoint` không thấy, vùng `SetWindowRgn` cũng không giúp. Cửa sổ đã hiện một lần rồi ẩn thì không sao. Mọi cửa sổ ẩn mới phải đặt ngoài màn hình cho tới lần hiện đầu (`OFF_SCREEN` trong `rf-islet/src/bubble.rs`).
3. **Thời tiết (`rf-win/src/weather_location.rs`):**
   - Dự báo từ Open-Meteo; tự động định vị dùng `Windows.Devices.Geolocation.Geolocator` (`PositionAccuracy::Default`). Trên máy bàn không GPS, Windows hay ước lượng lệch theo gateway IP nhà mạng.
   - `LocatedWeather` luôn ưu tiên `weather_location` trước `weather_city`. Do đó trong `islet-next/src/settings_win.rs`, khi người dùng lưu `weather_city` khác rỗng, hệ thống tự set `weather_location = false` để thành phố nhập tay có hiệu lực ngay. Nếu muốn giữ tự định vị nhưng chính xác hơn trên máy bàn, cân nhắc thêm nguồn dò IP công khai (tuỳ chọn rõ ràng cho người dùng) hoặc hiển thị tên thành phố đã resolve thay vì `"Where you are"`.
4. **Chạy song song (`crates/rf-app/src/islet/control.rs`):**
   - `islet_next_running()` kiểm tra bằng `rf_win::single_instance::send_to("islet-next", "ping")`.
   - Lưu ý: `rf_win::single_instance::names_for` gắn hậu tố băm thư mục khi chạy bản `.portable` hoặc đặt `RUSTYFILES_CONFIG_DIR`. Khi **cả hai cùng là bản cài đặt** (hoặc cùng trỏ 1 thư mục cấu hình), tên pipe trùng khớp tuyệt đối. Nếu một bản là cài đặt và một bản là portable chạy song song, hậu tố pipe khác nhau nên Rustyfiles có thể chưa nhận ra Islet Next đang chạy — nếu gặp trường hợp này, cân nhắc cho `islet-next` thông báo thêm một mutex session-wide không kèm hậu tố thư mục.
5. **Merge Rustyfiles upstream sau này:**
   - Giữ `crates/rf-islet/` tách rời hoàn toàn khỏi các file upstream trong `crates/rf-app/src/dock/` (`backdrop.rs`, `look.rs`, `tone.rs`), `glass_watch.rs`, `theme.rs`, `prompt.rs`, `i18n.rs`.
   - Những file của upstream mà fork có chỉnh sửa (cần giữ cẩn thận khi merge tag `vX.Y.Z` mới): `Cargo.toml`, `crates/rf-app/Cargo.toml`, `crates/rf-app/src/{lib.rs,settings.rs,settings_nav.rs,settings_view.rs,suggest.rs,workspace.rs,folder_view.rs,dock/thin.rs}`, `crates/rf-win/src/quickpaste.rs`, `AGENTS.md`, và việc bỏ các `.github/workflows/` CI/release/sign.

---

## 8. Đối chiếu lịch sử kiểm thử ở mốc 0.13.2

- **Đã kiểm thử tự động trên commit `a791fd40` (`build.ps1 -NoPull -Release`):**
  - `islet-next`: **3 passed, 0 failed**
  - `rf-islet`: **70 passed, 0 failed**
  - `rf-app`: **1352 passed, 0 failed, 12 ignored**
  - Biên dịch `--release` và đóng gói `vpk` 4 tệp cho `islet-v0.13.2` thành công.
- **Chưa kiểm thử tương tác trực tiếp trên màn hình thật (cần chủ repo thử thêm):**
  - Hiển thị thực tế của bộ icon `islet.` trên thanh tác vụ / khay hệ thống / bộ cài `0.13.2`, mục **Islet** trong Thiết lập nhanh của Rustyfiles, giao diện Công cụ & Cài đặt sau khi sửa ở `0.13.1`/`0.13.2`, quay màn hình MP4 trên nhiều cấu hình, chia sẻ file LAN hai máy (ghép đôi trên Islet Next + đo tốc độ + quên thiết bị tin cậy), chạy song song 1 bản portable + 1 bản cài đặt.
- **Việc có thể làm tiếp theo:**
  - Nếu cần thời tiết tự động đúng tỉnh/thành trên PC bàn không GPS, bổ sung tuỳ chọn hiển thị tên thành phố đã dò / fallback chọn tỉnh thành.
  - Theo dõi xem trên log có còn lỗi `"hit-testing window controls ... RefCell already borrowed"` hoặc bất kỳ lỗi GPUI nào khi đóng/mở các cửa sổ phụ trên Islet Next hay không.
  - Cân nhắc thêm "quên thiết bị tin cậy" và nút kiểm tra cập nhật thủ công từ `islet-v*` cho Islet Next nếu sau này muốn người dùng cập nhật trong app.
