# Islet 0.14.0: báo nhanh và đảo lúc rảnh tuỳ chỉnh — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Đảo Islet báo nhanh khi âm lượng, độ sáng, pin đổi (phím âm lượng do đảo nhận, nên bảng Windows không hiện), chỉnh âm/độ sáng bằng lăn chuột, và cho chọn, sắp xếp những gì đảo hiện lúc rảnh.

**Architecture:** Lõi `crates/rf-islet` dùng chung cho cả hai ứng dụng. Mọi quyết định (cổng phím, báo nhanh, danh sách mục lúc rảnh, âm lịch, đếm ngược) là hàm thuần có test; phần Windows (hook phím) nằm ở `rf-win`; `island.rs` và `views.rs` chỉ nối và vẽ. Hai trang Cài đặt (Rustyfiles và Islet Next) dùng chung các hàm thuần để đổi thứ tự và bật/tắt.

**Tech Stack:** Rust, GPUI (`gpui_kit`), `windows` 0.62, `chrono`, `serde`/`toml`.

**Spec:** `docs/superpowers/specs/2026-12-20-islet-bao-nhanh-va-dao-nghi-design.md` (đã duyệt 20/12/2026). Đọc cả hai trước khi làm.

## Global Constraints

- Phiên bản mới là `0.14.0`, chỉ đặt ở `crates/rf-islet/src/lib.rs` (Task 11).
- Báo nhanh hiện **1500 ms** (`flash::SHOW_MS`). Bước âm lượng **2%**; bước độ sáng khi lăn **5%**. Đảo lúc rảnh rộng tối đa **560 px** ở cỡ 100%; dòng chữ riêng tối đa **40 ký tự** (tính ký tự, không phải byte).
- Phím chỉ có ba: tăng (`0xAF`), giảm (`0xAE`), tắt tiếng (`0xAD`). Không đụng phím phát nhạc. Có giữ Ctrl, Alt, Shift hoặc Win thì để phím cho Windows.
- Mặc định: `flash_volume`, `flash_brightness`, `flash_battery`, `scroll_adjust` đều **bật**; danh sách lúc rảnh: thời tiết, giờ, ngày bật; âm lịch, pin, đếm ngược, dòng chữ riêng **tắt**. Tệp cài đặt cũ phải cho đảo trông y như trước.
- Chuỗi giao diện mới viết bằng **tiếng Anh** trong `t!("...")`, thêm cặp tiếng Việt vào `packaging-islet/tools/vi_islet.json`, chạy `vi_add.py`, và kiểm tra trùng mã băm FNV-1a theo mục 6 của `packaging-islet/BAN-GIAO.md`. Không dùng tiếng Thổ Nhĩ Kỳ trong `rf-islet`.
- **Không chạy `cargo fmt`.** Không format lại dòng không liên quan.
- Cả `rustyfiles.exe --islet` và Islet Next (`islet.exe`) phải có đủ tính năng.
- Lệnh build/test trên máy này ít bộ nhớ: nạp MSVC (`vcvars64.bat`) và `RC` như mục 5 của `BAN-GIAO.md`, và dùng `cargo test --locked -j 1 ...`.
- Test của upstream `transfer_view::tests::speeds_are_in_the_apps_own_sizes` chập chờn: gặp thì chạy riêng, không sửa.
- Mỗi commit kết thúc bằng dòng `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`; commit theo đường dẫn tệp; tiêu đề tiếng Anh ngắn. Không đẩy lên GitHub và không đóng gói khi chưa được chủ dự án yêu cầu.

## Review Focus

Những chỗ bản thiết kế ngầm đòi nhưng dễ bị bỏ sót, theo thứ tự dễ gây hại nhất (mỗi dòng có test ở task ghi trong ngoặc):

1. **Nhả phím sau khi điều kiện đổi:** đã giữ lần nhấn thì giữ cả lần nhả, kể cả khi vừa vào toàn màn hình hoặc vừa tắt công tắc; lần nhấn đã nhường thì lần nhả cũng nhường. Sai chỗ này thì Windows hoặc game thấy nửa phím và âm lượng kẹt (Task 2).
2. **Báo nhanh đến lúc đang mở thẻ, thông báo hẹn giờ, đang gửi tệp:** không được đóng thẻ, không được che thông báo cần xử lý; hết hạn trong lúc đảo ẩn thì không hiện lại (Task 4).
3. **Cài đặt lạ:** mã mục không biết, mã trùng, tắt hết, dòng chữ có tiếng Việt có dấu tổ hợp, có xuống dòng, hoặc quá 40 ký tự (Task 1, 8).
4. **Đếm ngược:** ngày sai định dạng, ngày đã qua, đúng hôm nay, 29/02, qua ranh giới năm (Task 8).
5. **Âm lịch ở ngày biên:** tháng nhuận, 30 tháng Chạp sang mùng 1, cuối năm dương; đối chiếu với bảng công bố, không chỉ với chính thuật toán (Task 7).

---

## File Structure

| Tệp | Việc |
| --- | --- |
| `crates/rf-islet/src/settings.rs` (sửa) | Khoá mới, `RestEntry`, `rest_list()` |
| `crates/rf-win/src/volkeys.rs` (mới), `lib.rs` (sửa) | Hook phím âm lượng, cổng thuần, `VolumeControl` |
| `crates/rf-islet/src/flash.rs` (mới) | Mô hình báo nhanh thuần |
| `crates/rf-islet/src/lunar.rs` (mới) | Dương sang âm lịch (UTC+7) |
| `crates/rf-islet/src/rest.rs` (mới) | Mục lúc rảnh: chuẩn hoá, đổi thứ tự, chữ từng mục |
| `crates/rf-islet/src/island.rs`, `views.rs`, `shape.rs` (sửa) | Nối sự kiện, vẽ, kích thước |
| `crates/rf-win/src/sysstatus/brightness.rs` (sửa) | Tìm màn hình theo màn hình của đảo |
| `crates/rf-app/src/islet/page.rs`, `crates/islet-next/src/settings_win.rs` (sửa) | Cài đặt |
| `packaging-islet/tools/vi_islet.json`, `crates/rf-app/locales/vi.json`, tài liệu | Dịch, nhật ký, bàn giao |

---

### Task 1: Khoá cài đặt và danh sách mục lúc rảnh

**Files:**
- Modify: `crates/rf-islet/src/settings.rs`
- Test: cùng tệp (`mod tests`)

**Interfaces:**
- Produces:
  - `pub struct RestEntry { pub id: String, pub on: bool }` (`Serialize, Deserialize, Clone, PartialEq, Debug`).
  - Trường mới của `IsletSettings`: `flash_volume: bool`, `flash_brightness: bool`, `flash_battery: bool`, `scroll_adjust: bool`, `rest_items: Option<Vec<RestEntry>>` (mặc định `None`), `rest_text: String`, `countdown_name: String`, `countdown_date: String`.
  - `impl IsletSettings { pub fn rest_list(&self) -> Vec<RestEntry> }`: danh sách đã chuẩn hoá, luôn đủ 7 mã `weather, time, date, lunar, battery, countdown, text`.
- Consumes: không.

- [ ] **Step 1: Viết test hỏng** trong `mod tests`:
  - `a_file_without_the_new_keys_reads_as_before`: `toml::from_str::<IsletSettings>("rest_weather = false\n")` cho `rest_list()` bằng `[weather off, time on, date on, lunar off, battery off, countdown off, text off]` (ids theo đúng thứ tự đó).
  - `the_default_list_is_weather_time_date_then_off_items`.
  - `an_explicit_list_wins_over_the_old_switches`: `rest_items = [{id="date",on=true},{id="time",on=true}]` và `rest_weather = true` cho thứ tự `date, time` rồi các mã còn thiếu nối vào cuối ở trạng thái **tắt** (kể cả `weather`).
  - `unknown_and_duplicate_ids_are_dropped`: `[{id="zzz",on=true},{id="time",on=true},{id="time",on=false}]` cho `time on` một lần, không có `zzz`.
  - `the_list_round_trips_through_toml`.
  - `new_flash_switches_default_on_and_the_text_empty`.
- [ ] **Step 2: Chạy, thấy hỏng:** `cargo test --locked -j 1 -p rf-islet settings::` — Expected: lỗi biên dịch vì chưa có trường.
- [ ] **Step 3: Cài đặt** các trường và `rest_list()` đúng chữ ký ở trên. Khi `rest_items` là `None`: dựng từ `rest_weather` và `rest_date`, `time` luôn bật. Giữ nguyên hai khoá cũ để còn đọc được.
- [ ] **Step 4: Chạy lại:** cùng lệnh — Expected: PASS, và các test cũ của `settings.rs` vẫn PASS.
- [ ] **Step 5: Commit:** `git add crates/rf-islet/src/settings.rs` rồi `git commit -m "Islet settings for quick alerts and the idle island"`.

---

### Task 2: Cổng phím âm lượng và `VolumeControl` (rf-win)

**Files:**
- Create: `crates/rf-win/src/volkeys.rs`
- Modify: `crates/rf-win/src/lib.rs` (thêm `pub mod volkeys;`)
- Test: `crates/rf-win/src/volkeys.rs` (`mod tests`)

**Interfaces:**
- Consumes: `shellhost::appcmd::{plan_volume, Level, VolumeAction, Outputs, PENDING_MS}`, `sysstatus::hyperwatch::HookUp`. Mẫu hook: `rf-win/src/snip/escape.rs` (luồng riêng, vòng thông điệp, gỡ hook khi thả) và `quickpaste.rs`.
- Produces:
  - `pub enum Key { Up, Down, Mute }` với `Key::from_vk(vk: u32) -> Option<Key>`.
  - `pub struct Conditions { pub enabled: bool, pub shown: bool, pub has_device: bool, pub other_modifiers: bool }`.
  - `pub enum Verdict { Pass, Take(Option<Key>) }`: `Take(Some(k))` là nhấn (kể cả lặp khi giữ) cần làm việc; `Take(None)` là nuốt lần nhả.
  - `pub struct Gate` với `Gate::new()` và `pub fn on_key(&mut self, vk: u32, down: bool, c: Conditions) -> Verdict`.
  - `pub struct Shared { pub enabled: AtomicBool, pub shown: AtomicBool, pub has_device: AtomicBool }` (`Default`).
  - `pub struct Hook` (thả là gỡ hook và kết thúc luồng) và `pub fn start(shared: Arc<Shared>, on_key: impl Fn(Key) + Send + 'static) -> Option<Hook>`. `on_key` chạy trên luồng riêng, không bao giờ trên luồng hook. Luồng hook giữ một `HookUp::new()` suốt đời nó, để `hyperwatch` không đăng ký raw input.
  - `pub struct VolumeControl` (`Default`) với `pub fn apply(&mut self, key: Key, now: std::time::Instant, out: &mut dyn Outputs) -> Option<Level>`: trả mức **sau khi đổi** (`volume`, `muted` đã tính; `steps` giữ nguyên), `None` khi `out.level()` là `None`.

- [ ] **Step 1: Viết test hỏng cho cổng** (thuần, không cần Windows):
  - `a_plain_key_is_taken_and_its_release_with_it`: `on_key(0xAF, true, ok)` là `Take(Some(Key::Up))`, `on_key(0xAF, false, ok)` là `Take(None)`.
  - `a_held_key_repeats_are_each_an_action`: ba lần nhấn liên tiếp đều `Take(Some(Up))`.
  - `each_condition_false_passes_the_press`: lần lượt `enabled`, `shown`, `has_device` = false, và `other_modifiers` = true, đều cho `Pass`.
  - `a_taken_press_keeps_its_release_when_conditions_turn_false` (Review Focus 1): nhấn với điều kiện tốt, nhả với `shown = false` vẫn `Take(None)`.
  - `a_passed_press_keeps_its_release_when_conditions_turn_true`: nhấn với `shown = false` là `Pass`, nhả với điều kiện tốt vẫn `Pass`.
  - `other_keys_always_pass`: `0xB3` (phát/dừng), `0x41` cho `Pass`.
  - `the_three_keys_are_tracked_apart`: giữ Up, nhấn Mute: nhả Up vẫn đúng của Up.
- [ ] **Step 2: Viết test hỏng cho `VolumeControl`** với một `Outputs` giả ghi lại lời gọi:
  - `up_steps_two_percent`: mức 0.50, `steps = 0`, `apply(Up)` trả `volume ≈ 0.52` và gọi `set_volume(0.52)`.
  - `up_on_a_muted_device_unmutes`: trả `muted == false` và gọi `set_muted(false)`.
  - `mute_toggles_and_leaves_the_volume`.
  - `two_quick_presses_do_not_lose_a_step`: hai `apply(Up)` cách 100 ms khi đọc lại vẫn 0.50 cho 0.54.
  - `down_stops_at_zero`.
  - `no_level_means_no_change`: `level()` là `None` cho `None` và không gọi `set_*`.
- [ ] **Step 3: Chạy, thấy hỏng:** `cargo test --locked -j 1 -p rf-win volkeys::` — Expected: lỗi biên dịch.
- [ ] **Step 4: Cài đặt** `Key`, `Gate`, `VolumeControl` (dùng `plan_volume` và `PENDING_MS`, không tự tính lại bước). Quy tắc `Gate`: nhấn → nếu mọi điều kiện đạt thì đánh dấu "đã giữ" cho phím đó và trả `Take(Some)`, không thì xoá dấu và `Pass`; nhả → có dấu thì xoá dấu và `Take(None)`, không thì `Pass`.
- [ ] **Step 5: Cài đặt `start`/`Hook`.** `WH_KEYBOARD_LL`; trong callback: bỏ qua mọi phím không phải ba phím; đọc `Shared` bằng `Ordering::Relaxed`; `other_modifiers` từ `GetAsyncKeyState` của Ctrl, Alt, Shift, Win; nuốt (`LRESULT(1)`) khi `Take`; gửi `Key` qua kênh cho luồng giao nhận. Sự kiện **bị tiêm** (`LLKHF_INJECTED`) vẫn được xử lý như phím thật (phần mềm bàn phím của hãng gửi phím này). Không ghi hay in bất kỳ phím nào khác. Không cài được hook thì trả `None`.
- [ ] **Step 6: Chạy lại:** cùng lệnh — Expected: PASS.
- [ ] **Step 7: Commit:** `git add crates/rf-win/src/volkeys.rs crates/rf-win/src/lib.rs` rồi `git commit -m "Hook for the volume keys, with its pure gate"`.

---

### Task 3: Đảo nhận phím âm lượng (và cổng thử bằng phím thật)

**Files:**
- Modify: `crates/rf-islet/src/island.rs`

**Interfaces:**
- Consumes: Task 1 (`s.flash_volume`), Task 2 (`volkeys::{Hook, Shared, Key, VolumeControl, start}`), `rf_win::shellhost::appcmd::SystemOutputs`.
- Produces (cho Task 4, 5): trường `vol_shared: Arc<volkeys::Shared>`, `vol_ctl: Arc<Mutex<VolumeControl>>`; `Event::Volume(Level)` (kết quả của một lần chỉnh); phương thức `fn adjust_volume(&mut self, key: Key, cx)` dùng chung cho phím và lăn chuột (Task 5).

- [ ] **Step 1: Tách theo dõi âm lượng khỏi nhạc.** `audio_sub` hiện chỉ chạy khi `s.music` (`start_music` / `stop_music`). Thêm `fn sync_audio(&mut self)`: đăng ký khi `music || flash_volume || scroll_adjust`, bỏ khi không ai cần; `start_music`/`stop_music` gọi nó thay vì tự đăng ký. `stop_music` không được tắt khi vẫn còn nhu cầu khác.
- [ ] **Step 2: Nối hook.** Thêm `fn sync_volume_keys(&mut self)`: khi `flash_volume` và chưa có hook thì `volkeys::start(self.vol_shared.clone(), move |k| tx.unbounded_send(Event::VolumeKey(k)))`; tắt công tắc thì thả hook. Gọi từ khởi động và từ `apply(...)`. Cập nhật `Shared`: `enabled = s.flash_volume`, `has_device = self.audio.available` (mỗi lần `Event::Audio`), `shown = !self.hidden && !self.tucked` (cùng chỗ `housekeeping` đổi `hidden`/`tucked`, và khi `apply` đổi `yield_to_windows`).
- [ ] **Step 3: Xử lý `Event::VolumeKey(k)`:** gọi `adjust_volume`, chạy `VolumeControl::apply(k, Instant::now(), &mut SystemOutputs)` trên `cx.background_executor()` (không chặn luồng giao diện), rồi gửi `Event::Volume(level)` về. Task này chỉ ghi `log::debug!` mức mới; hiển thị ở Task 4.
- [ ] **Step 4: Biên dịch và test:** `cargo test --locked -j 1 -p rf-islet -p islet-next` — Expected: PASS.
- [ ] **Step 5: CỔNG THỬ THẬT (bắt buộc, trên máy chủ dự án, ứng dụng đang chạy riêng bằng cấu hình thử `ISLET_NEXT_CONFIG_DIR`).** Bật đảo bản thử, gửi phím âm lượng thật (người dùng bấm, hoặc `keybd_event` với `VK_VOLUME_UP` từ một script) và kiểm tra từng ý:
  1. Âm lượng Windows đổi đúng 2 điểm cho mỗi lần bấm (đọc bằng `audio::read_once` hoặc `Get-AudioDevice`).
  2. Chụp màn hình ngay sau lần bấm: **không có** bảng âm lượng của Windows.
  3. Giữ phím: bước đều, không nhảy bước.
  4. Với một ứng dụng toàn màn hình hoặc khi `yield_to_windows` làm đảo ẩn: bảng của Windows **có** hiện (phím được trả lại).
  5. Tắt `flash_volume`, nạp lại cài đặt: phím về Windows ngay.
  6. Kết thúc đảo bằng `Stop`: phím về Windows, không phải khởi động lại.
  Một ý không đạt thì **dừng và báo chủ dự án**, không làm tiếp Task 4 trở đi.
- [ ] **Step 6: Commit:** `git add crates/rf-islet/src/island.rs` rồi `git commit -m "The island takes the volume keys"`.

---

### Task 4: Mô hình báo nhanh và vẽ trên viên thuốc

**Files:**
- Create: `crates/rf-islet/src/flash.rs`
- Modify: `crates/rf-islet/src/lib.rs` (`pub mod flash;`), `shape.rs`, `island.rs`, `views.rs`

**Interfaces:**
- Produces:
  - `pub const SHOW_MS: u64 = 1500;`
  - `pub enum Flash { Volume { percent: u8, muted: bool }, Brightness { percent: u8 }, BrightnessUnsupported, Headset { name: String, battery: Option<u8> }, Charger { plugged: bool, percent: Option<u8> } }` (`Clone, Debug, PartialEq`).
  - `pub struct Slot` (`Default`) với `pub fn push(&mut self, f: Flash, now: u64)` (thay cái đang có, tính lại từ đầu), `pub fn active(&self, now: u64) -> Option<&Flash>` (`None` sau `SHOW_MS` kể từ lần `push` gần nhất), `pub fn clear(&mut self)`.
  - `pub fn shown<'a>(active: Option<&'a Flash>, view_is_rest: bool, hidden: bool, notice_open: bool) -> Option<&'a Flash>`: chỉ `Some` khi đảo đang là viên thuốc, không ẩn, không có thông báo đang mở.
  - `pub fn bar_fraction(f: &Flash) -> Option<f32>` (0.0..=1.0 cho `Volume`, `Brightness`; `None` cho loại còn lại và cho `Volume` đang tắt tiếng).
  - `shape::FLASH_PILL: Size = Size::new(260.0, 36.0, 18.0)`.
- Consumes: `Event::Volume(Level)` của Task 3.

- [ ] **Step 1: Viết test hỏng** trong `flash.rs`:
  - `a_flash_lasts_exactly_1500_ms`: `push(.., 1000)`: `active(2499)` là `Some`, `active(2500)` là `None`.
  - `a_new_flash_replaces_and_restarts`: `push(Volume 50, 0)`, `push(Volume 52, 1000)`: `active(2400)` là `Volume 52`; `push(Brightness 40, 1200)` thay hẳn.
  - `it_is_shown_only_on_the_resting_pill` (Review Focus 2): bốn tổ hợp `(view_is_rest, hidden, notice_open)` cho đúng kết quả; khi không hiện, `Slot` vẫn giữ nguyên (không bị xoá), và **hết hạn thì không hiện lại** khi điều kiện trở lại.
  - `a_muted_volume_has_no_bar`; `percent_is_the_bar`.
- [ ] **Step 2: Chạy, thấy hỏng:** `cargo test --locked -j 1 -p rf-islet flash::` — Expected: lỗi biên dịch.
- [ ] **Step 3: Cài đặt** `flash.rs` đúng chữ ký trên.
- [ ] **Step 4: Nối vào đảo.** Trường `flash: Slot`; `Event::Volume(level)` đẩy `Flash::Volume { percent: audio::percent(level.volume), muted: level.muted }` (chỉ khi `s.flash_volume`). Sau mỗi `push` gọi `self.retarget(cx)` (đã có) để đảo đổi sang `shape::FLASH_PILL`; `size_with(View::Rest)` trả `FLASH_PILL` khi `flash::shown(...)` là `Some`, **trước** các nhánh nhạc/tải xuống/quay. `housekeeping` (250 ms) gọi `retarget` khi một báo nhanh vừa hết hạn. Báo nhanh **không** làm `go(View::...)`: không đóng thẻ đang mở. Bong bóng hai bên giữ nguyên.
- [ ] **Step 5: Vẽ.** `content()` trong `views.rs`: thêm nhánh `View::Rest if flash::shown(..).is_some() => flash_pill(me, flash, look, size)` ngay sau nhánh `copied_pill`. `flash_pill` vẽ biểu tượng, thanh (dùng `bar_fraction`) hoặc chữ, và phần trăm, giữa viên thuốc. Chuỗi: `t!("Muted")`, `t!("Brightness")`, `t!("This display cannot change its brightness")`, `t!("Charging")`, `t!("Unplugged")`. Âm lượng chỉ được đẩy từ phím hoặc lăn chuột (Task 3, 5), **không** từ `Event::Audio`, nên ứng dụng tự đổi âm thì im lặng.
- [ ] **Step 6: Chạy:** `cargo test --locked -j 1 -p rf-islet -p islet-next` — Expected: PASS (gồm các test hình dạng của `shape.rs`: thêm cặp `(PILL, FLASH_PILL)`, `(MUSIC_PILL, FLASH_PILL)` vào test độ bao).
- [ ] **Step 7: Thử thật:** bấm phím âm lượng: viên thuốc đổi thành thanh 68% trong 1,5 giây rồi trả lại; đang phát nhạc thì đè tạm rồi trả bài hát; mở thẻ đồng hồ rồi bấm phím: thẻ giữ nguyên, âm lượng vẫn đổi.
- [ ] **Step 8: Commit:** `git add crates/rf-islet/src/flash.rs crates/rf-islet/src/lib.rs crates/rf-islet/src/shape.rs crates/rf-islet/src/island.rs crates/rf-islet/src/views.rs` rồi `git commit -m "Quick alert for the volume on the resting island"`.

---

### Task 5: Lăn chuột chỉnh âm lượng và độ sáng

**Files:**
- Modify: `crates/rf-win/src/sysstatus/brightness.rs`, `crates/rf-islet/src/island.rs`, `crates/rf-islet/src/views.rs`

**Interfaces:**
- Consumes: Task 3 (`adjust_volume`), Task 4 (`Flash`, `Slot`), `rf_win::appvolume::{take_notches, notches_of_lines, wheel_lines}`, `brightness::{open_all, Screens, BrightnessSnapshot}`, `hyperwatch::{start, Signal::PanelBrightness}`.
- Produces:
  - `Screens::index_of(&self, monitor: isize) -> Option<usize>`: vị trí của màn hình có tay cầm `monitor` trong danh sách mà `Screens::set(index, ..)` dùng. Màn hình trong của laptop (mục đầu khi `Lcd` mở được) khớp với màn hình mà `QueryDisplayConfig` đánh dấu là nội bộ; không biết được thì khớp màn hình chính. Màn hình rời khớp theo thứ tự `displays()` (chính trước).
  - `pub fn brightness_step(current: u32, min: u32, max: u32, notches: i32) -> u32` (thuần, ở `brightness.rs`): mỗi nấc 5% của khoảng `min..=max`, kẹp trong khoảng.

- [ ] **Step 1: Viết test hỏng** (`brightness.rs`): `brightness_step(50, 0, 100, 1)` là 55; `(98, 0, 100, 1)` là 100; `(3, 0, 100, -1)` là 0; `(40, 10, 90, 2)` là 48 (5% của 80 là 4 mỗi nấc); `(x, 0, 100, 0)` không đổi.
- [ ] **Step 2: Chạy, thấy hỏng:** `cargo test --locked -j 1 -p rf-win brightness::` — Expected: lỗi biên dịch.
- [ ] **Step 3: Cài đặt** `brightness_step` và `Screens::index_of` (lưu danh sách tay cầm trong luồng đọc, như `Screens` đang giữ hàng đợi).
- [ ] **Step 4: Lăn chuột.** Trong `views::island` thêm `.on_scroll(...)` cho thân đảo: chỉ khi `me.view == View::Rest` và `me.s.scroll_adjust`; gom nấc bằng `take_notches(&mut me.wheel_rest, notches_of_lines(lines, wheel_lines()))` (touchpad cộng dồn); lên là tăng. Có giữ Ctrl: độ sáng của màn hình có đảo (`Screens::index_of(self.mon handle)`), đẩy `Flash::Brightness` ngay theo **giá trị muốn đặt** (không đợi màn hình đọc lại), lệnh `Screens::set` chỉ giữ giá trị mới nhất. Không có Ctrl: `adjust_volume` (Task 3) cho từng nấc, đẩy `Flash::Volume`. Nấc đã xử lý thì `cx.stop_propagation()`. Thẻ lớn giữ cách cuộn hiện có (không đổi gì ngoài `Rest`).
- [ ] **Step 5: Màn hình không chỉnh được:** `index_of` trả `None` hoặc snapshot `available == false` thì đẩy `Flash::BrightnessUnsupported` và không làm gì thêm.
- [ ] **Step 6: Laptop.** Khi `flash_brightness` và máy có màn hình trong: `hyperwatch::start` cho `Signal::PanelBrightness(v)`, đẩy `Flash::Brightness` (không báo lần đọc đầu và giá trị trùng: dùng `brightness_changed` của `rf-app` làm mẫu, viết lại gọn trong `rf-islet`).
- [ ] **Step 7: Chạy:** `cargo test --locked -j 1 -p rf-win -p rf-islet -p islet-next` — Expected: PASS.
- [ ] **Step 8: Thử thật** (máy chủ dự án là máy bàn, hai màn hình rời): lăn trên viên thuốc: âm lượng đổi 2% mỗi nấc; Ctrl + lăn: độ sáng màn hình có đảo đổi 5% và thanh theo ngay; màn hình không hỗ trợ báo đúng dòng; lăn khi thẻ lớn đang mở không đổi âm lượng. Ghi rõ: nhánh laptop và `Lcd` chưa thử thật.
- [ ] **Step 9: Commit:** `git add crates/rf-win/src/sysstatus/brightness.rs crates/rf-islet/src/island.rs crates/rf-islet/src/views.rs` rồi `git commit -m "Wheel over the island changes the volume and the brightness"`.

---

### Task 6: Báo nhanh về pin

**Files:**
- Modify: `crates/rf-islet/src/island.rs`

**Interfaces:**
- Consumes: Task 4 (`Flash::Charger`, `Flash::Headset`), `Event::Power(BatterySnapshot)`, `Event::Bluetooth`, `check_links` (hiện đẩy `Notice::Link` cho Bluetooth).
- Produces: hàm thuần `pub(crate) fn charger_edge(before: Option<&BatterySnapshot>, now: &BatterySnapshot) -> Option<Flash>` (trong `flash.rs`).

- [ ] **Step 1: Viết test hỏng** (`flash.rs`): `charger_edge(None, ..)` là `None` (lần đọc đầu không phải tin); cắm sạc (`on_ac` false thành true) cho `Charger { plugged: true, percent }`; rút sạc cho `plugged: false`; `on_ac` không đổi hoặc máy không có pin (`present == false` ở một trong hai) cho `None`.
- [ ] **Step 2: Chạy, thấy hỏng:** `cargo test --locked -j 1 -p rf-islet flash::` — Expected: lỗi biên dịch.
- [ ] **Step 3: Cài đặt** `charger_edge`; trong `Event::Power(b)` so với `self.battery` trước khi ghi đè, và đẩy báo nhanh khi `s.flash_battery`. Báo pin yếu 15% giữ nguyên (`check_battery`).
- [ ] **Step 4: Bluetooth kết nối kèm pin.** Trong `check_links`, khi thiết bị vừa **kết nối** (`up == true`, không phải Wi-Fi) và `s.flash_battery` và thiết bị có `battery`, thì đẩy `Flash::Headset { name, battery }` **thay** cho `Notice::Link`; thiết bị không báo pin, hoặc `flash_battery` tắt, hoặc là mất kết nối, giữ `Notice::Link` như cũ. Mỗi lần kết nối chỉ một trong hai.
- [ ] **Step 5: Chạy:** `cargo test --locked -j 1 -p rf-islet -p islet-next` — Expected: PASS.
- [ ] **Step 6: Thử:** nhánh cắm/rút sạc **chỉ kiểm bằng test** (máy chủ dự án không có pin); ghi rõ chưa thử thật. Nếu có tai nghe Bluetooth có báo pin, bật tắt nó và xem báo nhanh.
- [ ] **Step 7: Commit:** `git add crates/rf-islet/src/flash.rs crates/rf-islet/src/island.rs` rồi `git commit -m "Quick alerts for the charger and for headphones with a battery"`.

---

### Task 7: Âm lịch

**Files:**
- Create: `crates/rf-islet/src/lunar.rs`
- Modify: `crates/rf-islet/src/lib.rs` (`pub mod lunar;`)

**Interfaces:**
- Produces: `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct Lunar { pub day: u32, pub month: u32, pub leap: bool, pub year: i32 }` và `pub fn from_solar(year: i32, month: u32, day: u32) -> Lunar`, tính theo múi giờ **UTC+7** (thuật toán Hồ Ngọc Đức, tự cài, không gọi mạng). `year` là năm âm lịch.

- [ ] **Step 1: Lập bảng đối chiếu độc lập.** Lấy ngày mùng 1 Tết các năm 2024 đến 2030 và ngày bắt đầu tháng nhuận 2025 từ bảng công bố của Đài thiên văn Hồng Kông (hoặc nguồn công bố tương đương), **không** từ chính thuật toán. Ghi nguồn và ngày tra trong chú thích đầu tệp. Các mốc đã khớp nhiều nguồn: Tết 29/01/2025, 17/02/2026, 26/01/2028; 20/12/2026 là ngày 12 tháng 11. Tết 2027: lịch có sẵn trong Node cho 07/02, nhiều nguồn ghi 06/02; theo bảng đã tra, và ghi lại chỗ lệch.
- [ ] **Step 2: Viết test hỏng** từ bảng đó: `tet_dates_match_the_published_table` (mỗi năm: ngày trước Tết là 30 hoặc 29 tháng Chạp, ngày Tết là mùng 1 tháng 1); `a_known_ordinary_day` (20/12/2026 là `{day:12, month:11, leap:false}`); `a_leap_month_day` (một ngày thuộc tháng 6 nhuận 2025: `leap == true`, `month == 6`); `the_day_before_a_month_changes_to_its_first` (hai ngày liền kề ở ranh giới tháng); `year_end_in_the_solar_calendar` (31/12 và 01/01).
- [ ] **Step 3: Chạy, thấy hỏng:** `cargo test --locked -j 1 -p rf-islet lunar::` — Expected: lỗi biên dịch.
- [ ] **Step 4: Cài đặt** `from_solar` (số ngày Julian, tính ngày sóc và tiết khí, tìm tháng 11 và tháng nhuận).
- [ ] **Step 5: Chạy lại:** cùng lệnh — Expected: PASS. Nếu thuật toán và bảng khác nhau ở bất kỳ ngày nào, theo bảng và sửa thuật toán; không sửa bảng cho khớp.
- [ ] **Step 6: Commit:** `git add crates/rf-islet/src/lunar.rs crates/rf-islet/src/lib.rs` rồi `git commit -m "Lunar date for the idle island"`.

---

### Task 8: Chữ của từng mục lúc rảnh, đổi thứ tự và bật/tắt

**Files:**
- Create: `crates/rf-islet/src/rest.rs`
- Modify: `crates/rf-islet/src/lib.rs` (`pub mod rest;`)

**Interfaces:**
- Consumes: Task 1 (`RestEntry`, `IsletSettings::rest_list`), Task 7 (`lunar::from_solar`), `rf_win::sysstatus::power::BatterySnapshot`.
- Produces:
  - `pub const TEXT_MAX: usize = 40;` `pub const MAX_W: f32 = 560.0;`
  - `pub enum RestItem { Weather, Time, Date, Lunar, Battery, Countdown, Text }` (`Clone, Copy, PartialEq, Eq, Debug`) với `pub const ALL: [RestItem; 7]`, `pub fn id(self) -> &'static str`, `pub fn from_id(&str) -> Option<RestItem>`.
  - `pub fn visible(list: &[RestEntry], has: impl Fn(RestItem) -> bool) -> Vec<RestItem>`: mục bật **và** có gì để hiện (`has`); rỗng thì trả `[RestItem::Time]`.
  - `pub fn toggled(list: &[RestEntry], id: &str) -> Vec<RestEntry>` và `pub fn moved(list: &[RestEntry], id: &str, delta: i32) -> Vec<RestEntry>` (kẹp ở hai đầu).
  - `pub fn clip_text(s: &str) -> String`: gộp mọi khoảng trắng và xuống dòng thành một dấu cách, cắt hai đầu, tối đa `TEXT_MAX` **ký tự** (không cắt giữa một ký tự có dấu).
  - `pub enum Count { Left(i64), Today }` và `pub fn countdown(date: &str, today: (i32, u32, u32)) -> Option<Count>`: `None` khi `date` sai `YYYY-MM-DD`, không có thật (ví dụ 2026-02-30), hoặc đã qua.
  - `pub fn parse_date(s: &str) -> Option<(i32, u32, u32)>`.
  - `pub struct BatteryPart { pub label: Option<String>, pub percent: u8, pub charging: bool }` và `pub fn battery_part(pc: &BatterySnapshot, devices: &[(String, u8)]) -> Option<BatteryPart>`: pin máy khi `present` và biết phần trăm; không thì thiết bị Bluetooth thấp nhất (`label` là tên); không có gì thì `None`.
  - `pub fn lunar_label(y: i32, m: u32, d: u32) -> String`: `"12/11 ÂL"`, tháng nhuận `"12/6N ÂL"`; phần `ÂL` lấy từ `t!("Lunar")` (kiểm tra trùng khoá, nếu trùng dùng `"Lunar date"`).

- [ ] **Step 1: Viết test hỏng:**
  - `visible`: tắt hết hoặc không mục nào có gì để hiện cho `[Time]`; thứ tự theo danh sách; mục bật mà `has` trả false bị bỏ.
  - `moved`: lên ở đầu và xuống ở cuối không đổi; `delta = 1` đổi chỗ hai mục liền nhau; mã lạ không đổi gì. `toggled` đảo đúng một mục.
  - `clip_text` (Review Focus 3): `"  Khôi  Phạm\nKý "` thành `"Khôi Phạm Ký"`; chuỗi 60 ký tự cho đúng 40 ký tự; `"Việt Nam"` viết với dấu tổ hợp (NFD) không bị cắt giữa dấu; chuỗi rỗng cho rỗng.
  - `countdown` (Review Focus 4): ngày mai là `Left(1)`; hôm nay là `Today`; hôm qua là `None`; `"2026-02-30"`, `"abc"`, `""`, `"2026-2-3"` đều `None`; `"2028-02-29"` hợp lệ; từ `(2026,12,31)` đến `"2027-01-02"` là `Left(2)`.
  - `battery_part`: máy có pin 80% cắm sạc cho `{label:None, 80, true}`; máy bàn với hai thiết bị 60 và 35 cho thiết bị 35 kèm tên; không gì cả cho `None`; pin máy không biết phần trăm thì rơi xuống thiết bị.
  - `lunar_label` với 20/12/2026 là `"12/11 ÂL"` trong bản dịch tiếng Việt (test dùng bộ dịch như các test khác của `rf-islet`; nếu không có thì chỉ kiểm phần `12/11`).
- [ ] **Step 2: Chạy, thấy hỏng:** `cargo test --locked -j 1 -p rf-islet rest::` — Expected: lỗi biên dịch.
- [ ] **Step 3: Cài đặt** đúng chữ ký trên. `countdown` dùng `chrono::NaiveDate`.
- [ ] **Step 4: Chạy lại:** cùng lệnh — Expected: PASS.
- [ ] **Step 5: Commit:** `git add crates/rf-islet/src/rest.rs crates/rf-islet/src/lib.rs` rồi `git commit -m "Items of the idle island: text, order and switches"`.

---

### Task 9: Vẽ đảo lúc rảnh theo danh sách

**Files:**
- Modify: `crates/rf-islet/src/views.rs`, `crates/rf-islet/src/island.rs`

**Interfaces:**
- Consumes: Task 1 (`rest_list`, `rest_text`, `countdown_name`, `countdown_date`), Task 8 (`rest::*`), `views::time_pill`, `time_pill_width`, helper chạy chữ (`marquee`) đã có trong `views.rs` mà viên thuốc nhạc đang dùng.
- Produces: `Island::rest_extras()` trả `true` khi danh sách có mục hiện được khác ngoài `Time`, hoặc hẹn giờ/bấm giờ đang chạy.

- [ ] **Step 1: Đọc** `time_pill`, `time_pill_width` và `rest_extras` hiện có (các chỗ dùng `rest_weather`, `rest_date` ở `views.rs` dòng 136 đến 215 và `island.rs` 457, 2566).
- [ ] **Step 2: Viết lại `time_pill`** thành vòng lặp qua `rest::visible(&me.s.rest_list(), has)`, với `has` đúng cho: `Weather` khi có `me.weather`; `Time` luôn; `Date` luôn; `Lunar` luôn; `Battery` khi `battery_part(..)` là `Some`; `Countdown` khi `countdown(..)` là `Some`; `Text` khi `clip_text(rest_text)` không rỗng. Mỗi mục vẽ như cũ (thời tiết có biểu tượng, giờ đậm, còn lại màu mờ); `Countdown` dùng `t!("{name}: {days} days left")` và `t!("{name} is today")` thay `{name}`/`{days}` bằng tay. Hẹn giờ và bấm giờ vẫn đứng cuối, như hiện nay.
- [ ] **Step 3: `time_pill_width`** đi cùng danh sách và cùng điều kiện `has`, kẹp ở `rest::MAX_W * k`. Khi tổng vượt, **chỉ** dòng chữ riêng chạy chữ (`marquee`), các mục khác giữ nguyên, không cắt.
- [ ] **Step 4: Thay `rest_extras`** theo mô tả ở Interfaces; chỗ `island.rs:2566` (`rest_weather || home_weather`) vẫn đúng vì nó hỏi "có cần lấy thời tiết không": đổi thành "thẻ Trang chủ cần, hoặc mục `weather` đang bật trong `rest_list()`".
- [ ] **Step 5: Chạy:** `cargo test --locked -j 1 -p rf-islet -p islet-next` — Expected: PASS (các test hình dạng của `shape.rs` không đổi).
- [ ] **Step 6: Thử thật:** đặt tay `[islet]` trong cài đặt thử: mặc định thấy y như cũ; bật âm lịch, đếm ngược (`countdown_name = "Tết"`, `countdown_date` mai), dòng chữ riêng dài, rồi thử tắt hết: viên thuốc chỉ còn giờ; kiểm tra vừa khít chữ và dòng dài chạy chữ.
- [ ] **Step 7: Commit:** `git add crates/rf-islet/src/views.rs crates/rf-islet/src/island.rs` rồi `git commit -m "The idle island shows what the list says"`.

---

### Task 10: Cài đặt ở hai ứng dụng và bản dịch

**Files:**
- Modify: `crates/rf-app/src/islet/page.rs`, `crates/islet-next/src/settings_win.rs`, `packaging-islet/tools/vi_islet.json`, `crates/rf-app/locales/vi.json`

**Interfaces:**
- Consumes: Task 1 (các khoá), Task 8 (`rest::{toggled, moved, parse_date, clip_text, RestItem}`). Rustyfiles dùng `Control::Switch`/`Control::Choice` (hàm vẽ riêng như `apps_choice`) và `crate::settings::update`; Islet Next dùng `card`, `switch_control`, `action_button` và `mutate_settings`. Hộp nhập chữ: `rf_islet::ui::prompt::ask_text`.

- [ ] **Step 1: Mục "Quick alerts"** (cả hai trang, nhóm mới hoặc nhóm Island): bốn công tắc `flash_volume`, `flash_brightness`, `flash_battery`, `scroll_adjust`. Mô tả của `flash_volume` phải nói rõ: "Islet takes the volume keys; an app that handles them itself stops receiving them. When the island is hidden, the keys go back to Windows."
- [ ] **Step 2: Danh sách "Idle island"** trong nhóm Clock and weather, thay hai công tắc `rest_weather`/`rest_date`: mỗi mục một hàng gồm tên, công tắc, nút lên và xuống (gọi `rest::toggled`/`rest::moved` rồi ghi `rest_items = Some(list)`). Dưới đó: nút nhập dòng chữ riêng (`rest_text`, qua `clip_text`), nút đặt đếm ngược (hai ô: tên và ngày; ngày sai thì không lưu và hộp nhập báo lỗi bằng `parse_date`), mỗi cái có nút xoá.
- [ ] **Step 3: Dịch.** Thêm cặp tiếng Anh–Việt cho mọi chuỗi mới (kể cả các chuỗi của Task 4, 8, 9) vào `vi_islet.json`; chạy lệnh `vi_add.py` ở mục 6 của `BAN-GIAO.md` kèm đủ các tệp nguồn; kiểm tra trùng khoá FNV với `vi.json`.
- [ ] **Step 4: Chạy:** `cargo test --locked -j 1 -p rf-islet -p islet-next -p rf-app` — Expected: PASS, gồm kiểm tra bản dịch của `rf-app` (không thiếu chuỗi) và `settings_reset` (nếu một test đòi khoá mới, thêm vào danh sách theo ghi chú trong `BAN-GIAO.md`).
- [ ] **Step 5: Thử thật:** mở Cài đặt của Islet Next và của Rustyfiles: đổi thứ tự, bật/tắt, nhập chữ ký, nhập ngày sai; đảo đang chạy đổi theo ngay (qua `reload`), và tệp `settings.toml` có đúng `rest_items`.
- [ ] **Step 6: Commit:** `git add crates/rf-app/src/islet/page.rs crates/islet-next/src/settings_win.rs packaging-islet/tools/vi_islet.json crates/rf-app/locales/vi.json` rồi `git commit -m "Settings for the quick alerts and the idle island"`.

---

### Task 11: Phiên bản 0.14.0, tài liệu và kiểm tra cuối

**Files:**
- Modify: `crates/rf-islet/src/lib.rs`, `packaging-islet/CHANGELOG.md`, `packaging-islet/BAN-GIAO.md`, `packaging-islet/HUONG-DAN-ISLET.html`, `Cargo.lock` (chỉ nếu cần)

- [ ] **Step 1:** đặt `VERSION = "0.14.0"` ở `crates/rf-islet/src/lib.rs`. Thêm mục `## Islet 0.14.0 (20/12/2026), trên rustyfiles 1.3.0` lên đầu `CHANGELOG.md` bằng tiếng Việt: báo nhanh, phím âm lượng do đảo nhận (và khi nào trả lại), lăn chuột, đảo lúc rảnh tuỳ chỉnh, âm lịch, đếm ngược, dòng chữ riêng.
- [ ] **Step 2:** cập nhật `BAN-GIAO.md` (trạng thái, bản đồ code: `flash.rs`, `lunar.rs`, `rest.rs`, `volkeys.rs`; ghi rằng bản 0.13.10 đã phát hành tại `islet-v0.13.10`; cạm bẫy: hook phím, và **không** quay lại việc giấu bảng Windows) và `HUONG-DAN-ISLET.html` (phần mới).
- [ ] **Step 3: Test toàn bộ:** `cargo test --locked -j 1 -p rf-islet -p islet-next -p rf-app -p rf-win -p rf-core -p rf-shellguard` — Expected: 0 lỗi (chấp nhận duy nhất test chập chờn đã ghi, và chỉ khi nó đạt khi chạy riêng).
- [ ] **Step 4: Thử thật tổng hợp** (bản debug, cấu hình thử): các ý ở mục "Kiểm thử" của spec: hai màn hình, đang phát nhạc, đảo thu gọn và đang mở, ứng dụng toàn màn hình, ứng dụng quyền quản trị (bảng Windows có thể hiện: ghi nhận, không phải lỗi), **Sticky Notes vẫn bấm được khi báo nhanh đang hiện** và khi đảo ẩn, chỉ một đảo giữ hook (Rustyfiles + Islet và Islet Next không cùng chạy). Ghi rõ những gì chưa thử (pin, laptop).
- [ ] **Step 4b:** kiểm tra không còn tên lạ: `git grep -n "flash_volume\|scroll_adjust\|rest_items" -- crates` chỉ ở những chỗ có trong plan này.
- [ ] **Step 5: Commit:** `git add crates/rf-islet/src/lib.rs packaging-islet/CHANGELOG.md packaging-islet/BAN-GIAO.md packaging-islet/HUONG-DAN-ISLET.html` rồi `git commit -m "Islet 0.14.0"`.
- [ ] **Step 6: Dừng.** Báo chủ dự án kết quả; **đóng gói và đăng bản phát hành chỉ khi chủ dự án yêu cầu.**
