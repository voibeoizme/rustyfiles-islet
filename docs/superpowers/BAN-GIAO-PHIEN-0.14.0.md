# Bàn giao phiên làm Islet 0.14.0 (20/12/2026)

Dành cho chat mới. Trả lời bằng **tiếng Việt**. Đọc theo thứ tự: file này, rồi `packaging-islet/BAN-GIAO.md` (kiến trúc, luật), rồi kế hoạch và thiết kế bên dưới.

## 1. Đang ở đâu

- Repo: `C:\Users\phamk\Downloads\rustyfiles-islet`. Nhánh làm việc: **`islet-0.14.0`** (cắt từ `main` tại `00c2525c`). **Chưa đẩy lên GitHub.**
- GitHub `main` = commit `36505db0` (hợp nhất rustyfiles 1.3.0, Islet **0.13.10**). Release **`islet-v0.13.10`** đã đăng (4 gói). Người dùng đã tự cài bản này lúc 23:30 ngày 19/12 (Rustyfiles + Islet), không phải tôi.
- `main` trên máy hơn GitHub 2 commit: `7e681f2f` (bản thiết kế) và `00c2525c` (kế hoạch, sửa ghi chú Tết 2027). Chưa đẩy.
- Tài liệu của việc đang làm:
  - Thiết kế (đã duyệt): `docs/superpowers/specs/2026-12-20-islet-bao-nhanh-va-dao-nghi-design.md`
  - Kế hoạch 11 task: `docs/superpowers/plans/2026-12-20-islet-bao-nhanh-va-dao-nghi.md`
  - Sổ theo dõi (git bỏ qua, có các `Ruling:`): `.superpowers/sdd/2026-12-20-islet-bao-nhanh-va-dao-nghi/progress.md`
- Cách thực hiện đã chọn: **Native** (tự làm inline theo `superpowers:executing-plans`, TDD, một lần duyệt toàn nhánh ở cuối). Người dùng cho phép **build gộp** nhiều task, và đang **chờ bản 0.14.0** (ý là muốn có bản đóng gói).

### Commit trên nhánh `islet-0.14.0`
`20edfa8c` Task 1 (khoá cài đặt) · `20f006fc` Task 2 (hook phím) · `b7671a83` bước độ sáng · `a34709d6` flash/lunar/rest · `caf50811` nối vào đảo · `97ce9bac` nhật ký phím.

### Chưa commit, chưa biên dịch (Task 5, vừa sửa dở)
Ba tệp đang sửa trong cây làm việc: `crates/rf-win/src/sysstatus/brightness.rs` (`Screens::index_of`, `has_lcd`), `crates/rf-islet/src/island.rs` (`sync_screens`, `wheel_island`, `adjust_brightness`, các trường `screens`, `screen_snaps`, `wheel_rest`), `crates/rf-islet/src/views.rs` (`.on_scroll` trên thân đảo). **Việc đầu tiên:** biên dịch, sửa lỗi nếu có, chạy test, xem bằng mắt, rồi commit.

## 2. Tình trạng từng task

| Task | Việc | Tình trạng |
|---|---|---|
| 1 | Khoá cài đặt, `rest_list()` | Xong, đạt test |
| 2 | `rf-win/src/volkeys.rs`: hook phím, cổng, `VolumeControl` | Xong, 13 test đạt |
| 3 | Đảo nhận phím âm lượng | Xong. Thử phím thật đạt (+2%/lần, không còn bảng Windows). **Chưa thử:** giữ phím ở nhịp lặp thật, đảo ẩn khi có ứng dụng toàn màn hình, tắt công tắc khi đảo đang chạy |
| 4 | `flash.rs`, vẽ báo nhanh, `shape::FLASH_PILL` | Âm lượng đã xem bằng mắt đạt. Độ sáng và tai nghe chưa xem |
| 5 | Lăn chuột, độ sáng | **Đang dở** (mục trên) |
| 6 | Báo cắm sạc, tai nghe có pin | Đã nối. Chỉ có test thuần (máy chủ dự án là máy bàn, không pin) |
| 7 | `lunar.rs` | Xong, đạt test. Tết 2027 = **06/02/2027** (HKO). Lịch có sẵn trong Node sai (cho 07/02) |
| 8 | `rest.rs` | Xong, đạt test |
| 9 | Vẽ đảo lúc rảnh theo danh sách | **Chưa làm** |
| 10 | Cài đặt ở hai ứng dụng và bản dịch | **Chưa làm** |
| 11 | 0.14.0, tài liệu, kiểm tra cuối | **Chưa làm** |

Kết quả test gộp gần nhất (trước khi thêm nhật ký phím và Task 5): `rf-win` 2.832, `rf-islet` 94, `islet-next` 4, 0 lỗi.

## 3. Việc còn lại, chi tiết

- **Task 5 còn thiếu:** nhánh laptop (`hyperwatch::start`, `Signal::PanelBrightness` đẩy `Flash::Brightness`, bỏ lần đọc đầu và giá trị trùng). `hyperwatch` đã không đăng ký raw input khi `volkeys` giữ `HookUp`. Chưa thử `Lcd` và laptop thật. Mặc định `Screens::index_of` coi màn hình trong là màn hình chính (ghi chú `shortcut`).
- **Task 9:** viết lại `time_pill` và `time_pill_width` trong `views.rs` theo `rest::visible(&s.rest_list(), has)`; sửa `Island::rest_extras()` và chỗ lấy thời tiết ở `island.rs` (quanh dòng có `rest_weather || home_weather`). Kẹp rộng `rest::MAX_W * k`; chỉ dòng chữ riêng chạy chữ (`marquee`). Đếm ngược dùng chuỗi `"{name}: {days} days left"` và `"{name} is today"`, thay `{name}`, `{days}` bằng tay.
- **Task 10:** hai trang Cài đặt: `crates/rf-app/src/islet/page.rs` (`Control::Switch`, `Control::Choice`) và `crates/islet-next/src/settings_win.rs` (`card`, `switch_control`, `action_button`, `mutate_settings`). Danh sách mục dùng `rest::toggled/moved`; ô chữ dùng `ui::prompt::ask_text`; ngày dùng `rest::parse_date` (sai thì không lưu). Thêm bản dịch vào `packaging-islet/tools/vi_islet.json`, chạy `vi_add.py`, kiểm tra trùng khoá FNV. Chuỗi mới có `"Lunar"` (kiểm tra trùng, nếu trùng đổi `"Lunar date"`), `"Muted"`, `"Brightness"`, `"This display cannot change its brightness"`, `"Charging"`, `"Unplugged"`, `"Quick alerts"` và các chuỗi cài đặt.
- **Task 11:** `VERSION = "0.14.0"` ở `crates/rf-islet/src/lib.rs`; mục mới đầu `CHANGELOG.md` (tiếng Việt); cập nhật `BAN-GIAO.md` và `HUONG-DAN-ISLET.html`; sửa dòng "Tết 2027" trong thiết kế (HKO xác nhận 06/02, không cần "chưa chắc"). Chạy test **cả `rf-app`** (chưa biên dịch và chưa test kể từ Task 1: lỗi nếu có sẽ lộ ở Task 10; nhớ `settings_reset.rs` đòi mọi trường mới có trong danh sách).
- **Sau đó:** duyệt toàn nhánh (`review-package` rồi tự duyệt hoặc người duyệt mới, ghi `Final:` vào sổ), sửa Critical/Important bằng TDD, rồi **đóng gói** vì người dùng đang chờ bản: `packaging-islet\build.ps1 -NoPull -OutDir dist\islet-0.14.0-local` (đặt `CARGO_INCREMENTAL=0`, `VPK_RUNTIME=win-x64`, `CARGO_BUILD_JOBS=1`). **Đăng GitHub chỉ khi người dùng bảo.** `-Release` đòi cây sạch và commit đã đẩy.

## 4. Môi trường và cách làm việc trên máy này

- Windows 11, máy chỉ còn khoảng 1 đến 5 GB bộ nhớ cấp phát. **Luôn `-j 1`.** Lỗi `os error 1455` là hết bộ nhớ.
- Nạp MSVC trước khi chạy cargo: `vcvars64.bat` của VS Build Tools 2022 và đặt `RC` = `C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe`; thêm `~\.cargo\bin`, `~\.dotnet\tools`, `Program Files\GitHub CLI` vào `Path`. (Dòng "vswhere.exe is not recognized" là vô hại.)
- **Một lệnh test cố định** để tái dùng bộ nhớ đệm: `cargo test --locked -j 1 --no-fail-fast -p rf-win -p rf-islet -p islet-next` (thêm `-p rf-app` khi cần). Lần đầu sau khi đổi tổ hợp crate mất 25 phút trở lên. Dùng `CARGO_INCREMENTAL=1` khi phát triển, `0` khi đóng gói.
- Test chập chờn của upstream `transfer_view::tests::speeds_are_in_the_apps_own_sizes`: chạy riêng thì đạt, không sửa.
- Quy tắc cứng: **không `cargo fmt`**; commit theo đường dẫn tệp; thân commit kết thúc bằng `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`; tác giả `voibeoizme <voibeoizme@users.noreply.github.com>` (đặt bằng `-c user.name=... -c user.email=...`); chuỗi giao diện viết tiếng Anh trong `t!`; không tiếng Thổ Nhĩ Kỳ trong `rf-islet`. Chế độ `ponytail` đang bật: làm đúng mức tối thiểu.
- `gh` đã đăng nhập tài khoản `voibeoizme`. Không đẩy hay đăng release nếu người dùng chưa bảo.

## 5. Cách thử trên máy thật (đã dùng, đã chạy được)

- Bản đảo thử: `target\debug\islet.exe` (build bằng `cargo build --locked -j 1 -p islet-next`) với `ISLET_NEXT_CONFIG_DIR` trỏ vào một thư mục rỗng riêng. Không đụng `%APPDATA%\islet-next`.
- Phím: `keybd_event` với `0xAF` (tăng), `0xAE` (giảm), `0xAD` (tắt), cờ tiện ích mở rộng. Chụp màn hình bằng `CopyFromScreen`. Chỉ giữ ảnh khi nhật ký đảo có dòng `islet: volume key ...` (cổng nhường phím khi người dùng đang giữ phím khác). Đọc và đặt âm lượng bằng COM `IAudioEndpointVolume`.
- **Âm lượng của người dùng bình thường là 20%.** Luôn trả về mức cũ sau khi thử. Xoá ảnh chụp sau khi xem (chứa màn hình của họ).
- Chỉ tắt tiến trình do mình bật. Muốn tắt của họ phải hỏi. Đảo thật của họ là `rustyfiles.exe --islet`, Dock là `rustyfiles.exe --dock`.
- Điều khiển chuột và bàn phím qua công cụ máy tính cần người dùng mở chính ứng dụng Claude trên PC và cấp quyền; từ Remote Control thì không cấp được.

## 6. Điều đã quyết và điều cần biết

- **Phím âm lượng: đảo nhận phím trước Windows** (Cách 1), không giấu bảng của Windows. Phím lọt sang Windows khi đảo ẩn, khi tắt công tắc, khi không có thiết bị âm thanh, khi giữ Ctrl/Alt/Shift/Win. Ứng dụng quyền quản trị ở phía trước thì bảng Windows vẫn có thể hiện.
- Giữ chức năng chụp và quay màn hình của Islet; HyperSnip (tiện ích của rustyfiles) chỉ là phương án sau này. HyperIsland của rustyfiles để tắt.
- Đã bỏ phần fork trùng với 1.3.0: HyperTask (`dock_hypertask`, tắt sẵn), menu Thùng rác, **Luôn giữ Dock mỏng** (thay bằng Kiểu Dock, Luôn luôn một thanh). Đừng thêm lại.
- **Lỗi kính chưa rõ nguyên nhân:** sau vài giờ, kính của đảo và Dock (tiến trình Rustyfiles) kẹt ở hình nền cũ, hiện màu xanh sai nền. Khởi động lại sửa được: tắt `--islet` thì Rustyfiles tự bật lại; **Dock không tự lên lại**, phải chạy `rustyfiles.exe --dock` (thanh tác vụ sẽ mất khoảng 10 giây). Bản Islet Next mới chạy thì đúng. Khi nó tái diễn, **đo trước khi khởi động lại**; hỏi người dùng lúc đó họ đã làm gì (ngủ máy, tắt màn hình, video toàn màn hình, HDR).
- Cửa sổ ẩn nhưng chưa từng hiện vẫn nuốt chuột của ứng dụng XAML trên máy này: cửa sổ bong bóng đặt ngoài màn hình tới lần hiện đầu (`bubble.rs`, `OFF_SCREEN`). Mọi cửa sổ ẩn mới phải làm như vậy.
- Máy chủ dự án là máy bàn (hai màn hình rời, một đang cắm), không có pin: mọi thứ về pin và `Lcd` chỉ kiểm bằng test.
- Việc có thể làm sau 0.14.0 (đợt 2 trong thiết kế): tốc độ mạng/CPU/RAM, báo Caps Lock và đổi Việt/Anh, chữ đổi theo giờ, tự xoay vòng các mục.

## 7. Câu lệnh gợi ý để mở chat mới

> Đọc `docs/superpowers/BAN-GIAO-PHIEN-0.14.0.md` rồi làm tiếp kế hoạch 0.14.0 từ Task 5 (đang dở trong cây làm việc). Làm theo `superpowers:executing-plans`, build gộp được, trả lời tiếng Việt.
