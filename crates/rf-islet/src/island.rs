//! The island itself: one window at the top of the screen, made exactly like a Dock island (a GPUI pop-up with a transparent background
//! that `rf_win::dock::island::make_island` makes always on top, never activated and without a taskbar button), with the Dock's own
//! glass behind it (`dock::backdrop::IslandGlass`, the HyperGlass engine; only its corner radius is the island's).
//!
//! The window does not change size while the island moves: it is as big as the biggest shape, and the glass's SHAPE and the window's
//! REGION (`rf_win::dock::hit`) follow the island, so everything around it lets the pointer through. A drag moves the island along the
//! top of the screen and it snaps back to the middle when let go near it. A full-screen program on the island's monitor hides it.
//!
//! WHAT A CLICK DOES (Islet's rules). Nothing playing: the pill (the time) opens the clock card, a click closes it. Music playing: the
//! pill shows the cover, the title (running when it is too long) and bars; the first click opens the player (seekable progress, -10 s,
//! previous, play / pause, next, +10 s, the output device), the second the big island (the lyrics), the third closes it. An open card
//! closes by itself a moment after the pointer has left it.
//!
//! The music is Windows' media session (`rf_win::sysstatus::media`, any program that plays: Spotify, a browser, ...); the output devices
//! are `rf_win::sysstatus::audio`; the lyrics come from `lyrics.rs`. The drawing is in `views.rs`.
//!
//! FILES (Islet's LAN sharing, `share.rs`): files dragged onto the island are sent to a device chosen on it; an offer that comes in
//! shows on the island until it is accepted or declined.
//!
//! CLIPBOARD AND NOTES (`clips.rs`, `notes.rs`): the clock card has two more tabs, the clipboard's history (click a row to copy it
//! again, pin, remove) and quick notes (written on the island itself, which takes the keyboard while a note is open). A copy shows
//! "Copied" on the pill for a moment (Settings › Islet › Notifications). Quick paste (`rf_win::quickpaste`): holding the middle button
//! (or Ctrl + left) half a second in another program opens the texts on the island; a click on one pastes it where the press was.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};
use gpui_kit::*;
use rf_win::dock::layout::Rect;
use rf_win::dock::{MonitorInfo, hit, island};
use rf_win::sysstatus::Subscription;
use rf_win::sysstatus::audio::{self, AudioSnapshot};
use rf_win::sysstatus::bluetooth::{self, BluetoothSnapshot};
use rf_win::sysstatus::brightness::{self, BrightnessSnapshot};
use rf_win::sysstatus::power::{self, BatterySnapshot};
use rf_win::weather::{Observation, Outcome};
use rf_win::sysstatus::media::{self, Artwork, Media, MediaSnapshot, Transport};

use crate::t;
use super::acts::{self, Act};
use super::bubble::{self, BubbleWin};
use super::clips::{self, Content, History};
use super::clock::{self, Stopwatch, Timer};
use super::notes::{self, Notebook};
use crate::pipe::{self, Command};
use super::lyrics::{self, Line};
use super::settings::{IsletScreen, IsletSettings};
use super::shape::{self, Size};
use super::share::{InState, Incoming, Outgoing};
use crate::glass::{self as backdrop, IslandGlass};
use crate::host::{Host, NearbyNews};

/// What the island shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum View {
    /// The pill: the time, or the song while one plays.
    Rest,
    /// The clock card (a click with nothing playing).
    Clock,
    /// The player (the first click while music plays).
    Player,
    /// The big island (the second click while music plays): the music with the lyrics, and the clock card's tabs beside it.
    Big,
    /// A notice: the timer ran out, or a battery is low.
    Notice,
    /// Files dragged or dropped on the island: the devices to send them to, then the send.
    Share,
    /// An offer from another device (and then its progress, its end).
    Offer,
    /// Quick paste: the texts to paste where the press was.
    Paste,
    /// A phone without Islet: the QR code of the page that takes or gives files (`phone.rs`).
    Phone,
    /// HyperDownload's downloads: each one's progress, pause and cancel.
    Downloads,
    /// Before a screen recording: what to record (a part or the whole screen), the frame rate, the sound, the pointer; Start.
    RecordSetup,
    /// A recording under way: its time, pause, the microphone, stop.
    Recording,
    /// The first click on a running timer's or stopwatch's pill (Islet's small clock card): the time large, pause / go on, X. A
    /// second click opens the clock card.
    ClockMini,
}

/// How the next recording is made (from Settings › Islet, changed on the setup card for this island's life).
#[derive(Clone, Copy, Debug)]
pub(super) struct RecCfg {
    pub screen: bool,
    pub fps: u32,
    pub cursor: bool,
    pub highlight: bool,
    pub mic: bool,
    pub system: bool,
}

/// The phone's card: the page's server, its QR code and what the phone did.
pub(super) struct PhoneCard {
    _server: super::phone::Server,
    /// Sending to the phone (else taking from it).
    pub send: bool,
    pub url: String,
    pub qr: (usize, Vec<bool>),
    /// The files that came, the texts that came, the files the phone took.
    pub got: Vec<std::path::PathBuf>,
    pub texts: usize,
    pub took: usize,
    /// The zips of the folders sent, removed when the card closes.
    temp: Option<std::path::PathBuf>,
    /// Where its X goes back to: the page of the island it was opened from, else the island's Home.
    back: (View, Tab),
}

/// Where the phone card's X goes back to, opened from `view` on `tab`: that page when it was the island's card with tabs (the
/// QR button sits on its top row), else the island's Home (the card opened from a drop or a send).
pub(super) fn phone_back(view: View, tab: Tab) -> (View, Tab) {
    if matches!(view, View::Clock | View::Big) { (view, tab) } else { (View::Clock, Tab::Home) }
}

impl Drop for PhoneCard {
    fn drop(&mut self) {
        if let Some(t) = &self.temp {
            let _ = std::fs::remove_dir_all(t);
        }
    }
}

/// The clock card's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    /// Islet's "Trang chủ": the music card, the weather and the lyrics, the app shortcuts.
    Home,
    Clock,
    Batteries,
    Clipboard,
    Notes,
}

/// The Home tab's right card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Weather,
    Lyrics,
}

/// What a notice says.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Notice {
    TimerDone,
    /// An alarm rang: its time ("07:30").
    Alarm(String),
    /// A note's reminder: the note and its title.
    Reminder { id: u64, title: String },
    /// Wi-Fi (`wifi`) or a Bluetooth device connected (`up`) or went: its name.
    Link { wifi: bool, name: String, up: bool },
    /// A battery at 15 % or less: the device's name (`None`: this PC) and the percent.
    LowBattery(Option<String>, u8),
    /// A download ended (`ok`) or failed: its name and file.
    Download { name: String, path: Option<std::path::PathBuf>, ok: bool },
    /// Keep the current picture available for OCR and manual saving.
    Shot(crate::screenshot::Shot),
    /// A recording ended: its file, or why it failed.
    Recorded(Result<std::path::PathBuf, String>),
    /// A tool's job ended (the Tools window): the tool, and the files made or why it failed.
    Tool { title: String, result: Result<Vec<std::path::PathBuf>, String> },
}

impl Notice {
    pub(super) fn has_file_actions(&self) -> bool {
        matches!(self, Self::Tool { result: Ok(files), .. } if !files.is_empty())
            || matches!(self, Self::Download { ok: true, path: Some(_), .. })
    }


    /// The timer's and an alarm's notice: it chimes until it is clicked (or snoozed).
    pub(super) fn rings(&self) -> bool {
        matches!(self, Notice::TimerDone | Notice::Alarm(_))
    }
}

/// Where the alarms are kept.
fn alarms_file() -> Option<std::path::PathBuf> {
    crate::storage::app_dir().map(|d| d.join("islet-alarms.json"))
}

/// Where the timer lengths used most are kept.
fn timers_file() -> Option<std::path::PathBuf> {
    crate::storage::app_dir().map(|d| d.join("islet-timers.json"))
}

/// The clock card's picker wheels: the timer's hours, minutes and seconds, then the alarm's hours and minutes.
pub(super) const WHEEL_TIMER: [usize; 3] = [0, 1, 2];
pub(super) const WHEEL_ALARM: [usize; 2] = [3, 4];

/// What the other threads tell the island.
pub(super) enum Event {
    Media(MediaSnapshot),
    /// A volume key the island took (the hook's own thread told it).
    VolumeKey(rf_win::volkeys::Key),
    /// The sound after the island changed it.
    Volume(rf_win::shellhost::appcmd::Level),
    PanelAvailable,
    Panel(u32),
    Audio(AudioSnapshot),
    Power(BatterySnapshot),
    Bluetooth(BluetoothSnapshot),
    /// The Wi-Fi network the PC is on (`None`: none).
    Network(Option<String>),
    Lan(rf_isletlan::Event),
    /// Sending through the host's `rf-nearby` service.
    Send(NearbyNews),
    /// The send from the island: bytes sent, of all.
    SendProgress(u64, u64),
    SendDone(rf_isletlan::SendResult),
    /// The phone's page: something happened there.
    Phone(super::phone::PhoneEvent),
    /// The folders of a send to the phone are zipped (the files to give, the temporary folder), or could not be.
    PhoneZipped(Option<(Vec<std::path::PathBuf>, std::path::PathBuf)>),
    QuickPaste(rf_win::quickpaste::Event),
}

/// A press on the island, followed until the button is let go (the pointer is read from the system, so a drag that leaves the window
/// is still followed while the window itself moves under it).
#[derive(Clone, Copy, Debug)]
struct Press {
    /// The pointer when it went down (device px).
    x: i32,
    /// The island's offset from the middle of the monitor then (device px).
    offset: i32,
    dragging: bool,
}

pub struct Island {
    host: Arc<dyn Host>,
    pub(super) glass: Rc<RefCell<IslandGlass>>,
    hwnd: isize,
    mon: MonitorInfo,
    /// The phone's QR card is being opened from the send card: its X goes back there (the files are still to be sent elsewhere,
    /// or worked on), not to the island's Home.
    phone_from_share: bool,
    /// The monitor the island was dragged to (its device name, `DISPLAY2`'s), kept across starts: with Settings › Islet › Screen on
    /// the primary monitor, the island stays where it was put. `None`: the primary one.
    kept_mon: Option<String>,
    /// Device px per logical px on the island's monitor.
    pub(super) dev: f32,
    /// Settings › Islet › Size as a factor.
    pub(super) k: f32,
    pub(super) s: IsletSettings,
    rest_entries: Vec<super::settings::RestEntry>,
    /// The island's offset from the middle of the monitor (device px), moved by a drag: where the pill is.
    offset: i32,
    /// How far the island has slid in from there (device px) so that an open card near the screen's edge is all on it: from, to (with
    /// the move of the shape, `since`) and now.
    slide_from: i32,
    slide_to: i32,
    slide_now: i32,
    /// The bubbles flowing into the island while it is dragged (0: beside it, 1: in it), eased at `merge_at`.
    merge: f32,
    merge_at: u64,
    pub(super) view: View,
    /// What it showed before the last change (its content fades out while the new one fades in).
    pub(super) prev_view: View,
    /// The tab open before the last change (the clock card's and the big island's: its body fades out while the new tab's fades
    /// in; the row of tabs stays).
    pub(super) prev_tab: Tab,
    /// The move from one shape to another: from, to (both with `k`), start (`backdrop::now_ms`).
    pub(super) from: Size,
    pub(super) to: Size,
    since: u64,
    press: Option<Press>,
    /// The pointer left the open card at this time (closes it after a moment).
    away_since: Option<u64>,
    /// A click outside the open island is being watched for (`watch_outside`), and whether the left button was down at the last look.
    outside_watch: bool,
    outside_down: bool,
    /// A full-screen program is in front on the island's monitor: the island is not shown.
    hidden: bool,
    /// Tucked away for a window in front that reaches its place (Settings › Islet › "Step aside for other windows": `room.rs`).
    tucked: bool,
    visibility_pending: bool,
    room: super::room::Room,
    clock_stamp: (bool, rf_win::dock::clock::ClockTime),
    pub(super) time: String,
    pub(super) date: String,
    /// What the window's region was last made of (sent only when it changes).
    region: Option<Vec<hit::Part>>,
    // ---- music
    events: UnboundedSender<Event>,
    media: Option<Media>,
    audio_sub: Option<Subscription>,
    pub(super) snap: MediaSnapshot,
    music_pause: acts::MusicPause,
    pub(super) audio: AudioSnapshot,
    /// The cover as a picture GPUI draws (made once per artwork) and its average colour.
    pub(super) art: Option<(u64, Arc<RenderImage>, Hsla)>,
    lyrics_key: Option<(String, String)>,
    pub(super) lyrics: Vec<Line>,
    pub(super) lyrics_loading: bool,
    /// The progress bar is being dragged: where to (0 to 1).
    pub(super) seeking: Option<f32>,
    /// The progress bar in the window (logical px: left, width), as last drawn.
    pub(super) bar: Option<(f32, f32)>,
    /// The list of output devices is open in the player.
    pub(super) devices_open: bool,
    /// When the song shown last changed (`backdrop::now_ms`): a running title starts still for a moment.
    pub(super) track_since: u64,
    // ---- clock, weather, batteries
    pub(super) timer: Timer,
    pub(super) stopwatch: Stopwatch,
    /// The stopwatch's laps (its time at each mark).
    pub(super) laps: Vec<u64>,
    /// The alarms (`clock::Alarm`), kept in `islet-alarms.json`.
    pub(super) alarms: Vec<clock::Alarm>,
    /// The alarm being set on the clock card: which (`None`: a new one), hour, minute.
    pub(super) alarm_edit: Option<(Option<usize>, u8, u8)>,
    /// What the clock card shows (its switch: timer, stopwatch, alarms).
    pub(super) clock_mode: clock::ClockMode,
    /// The picker wheels ([`WHEEL_TIMER`], [`WHEEL_ALARM`]).
    pub(super) wheels: [clock::Wheel; 5],
    /// A wheel being dragged: which, where the pointer went down (logical px, from the window's top) and the wheel's place then.
    pub(super) wheel_drag: Option<(usize, f32, f32)>,
    /// What a touchpad scrolled and has not yet made a whole value (logical px).
    wheel_acc: f32,
    /// The last frame the wheels eased in.
    wheels_at: u64,
    /// The timer lengths used most (ms, times used), kept in `islet-timers.json`.
    pub(super) timers: Vec<(u64, u32)>,
    pub(super) notice: Option<Notice>,
    /// When the notice came (a battery notice goes by itself after a while; the timer's rings until it is clicked).
    notice_since: u64,
    pub(super) weather: Option<Observation>,
    /// Which weather task is the current one (a settings change starts another; the old one stops at its next turn).
    weather_gen: u64,
    weather_src: (String, bool),
    /// The city and the location switch the weather was last asked to follow (the Home tab's refresh asks again with them).
    pub(super) weather_args: (String, bool),
    /// The forecast's details (the Home tab) and whether it is for the PC's position (else the city).
    pub(super) weather_more: Option<rf_win::weather::Details>,
    pub(super) weather_here: bool,
    /// The weather is being asked for (the refresh button turns).
    pub(super) weather_busy: bool,
    /// The Home tab's right card.
    pub(super) side: Side,
    /// The Home tab's app icons, by path (`None`: asked for, none came).
    pub(super) app_icons: std::collections::HashMap<String, Option<Arc<RenderImage>>>,
    power_sub: Option<Subscription>,
    net_sub: Option<Subscription>,
    /// The Wi-Fi network and the Bluetooth devices connected, told when they change (`links.rs`).
    wifi_edges: super::links::Edges,
    bt_edges: super::links::Edges,
    bt_sub: Option<bluetooth::Follower>,
    pub(super) battery: BatterySnapshot,
    /// Connected Bluetooth devices that report a battery: name, percent.
    pub(super) bt_batteries: Vec<(String, u8)>,
    /// The low-battery card was shown for this battery (the PC's is ""), until it is charged above the line.
    low_told: std::collections::HashMap<String, bool>,
    // ---- files on the network
    lan: Option<rf_isletlan::Service>,
    pub(super) peers: Vec<rf_isletlan::Peer>,
    /// The devices the rustyfiles way sees, and the send under way that way (its transfer).
    rf_peers: Vec<rf_nearby::Peer>,
    rf_out: Option<u64>,
    pub(super) outgoing: Option<Outgoing>,
    /// Offers that came in, the one shown first.
    pub(super) incoming: Vec<Incoming>,
    /// Files were last dragged over the island at this time.
    drag_at: u64,
    // ---- clipboard and notes
    pub(super) tab: Tab,
    pub(super) clips: History,
    /// The pictures of the history, by key.
    pub(super) pictures: std::collections::HashMap<u64, Arc<gpui_kit::Image>>,
    clip_seq: u32,
    alert_owner: Option<rf_win::single_instance::Presence>,
    clipboard_owner: Option<rf_win::single_instance::Presence>,
    /// The clipboard's number after the island itself wrote to it (that copy is not shown as new).
    own_seq: u32,
    /// "Copied" shows on the pill since then.
    pub(super) copied_at: u64,
    quick: Option<rf_win::quickpaste::Hook>,
    /// The volume keys, taken by the island while its switch is on: the hook, what the hook reads, and what a press does to the sound.
    vol_keys: Option<rf_win::volkeys::Hook>,
    vol_shared: Arc<rf_win::volkeys::Shared>,
    vol_ctl: Arc<std::sync::Mutex<rf_win::volkeys::VolumeControl>>,
    /// The quick alert on show (volume, brightness, battery).
    flash: super::flash::Slot,
    /// The displays' brightness (for the wheel with Ctrl), and what they last said.
    screens: Option<brightness::Screens>,
    screen_snaps: Arc<std::sync::Mutex<Vec<BrightnessSnapshot>>>,
    /// The wheel's turns not yet a whole notch.
    wheel_rest: f32,
    has_panel: bool,
    panel_watch: Option<Subscription>,
    panel_level: Option<u32>,
    /// Where quick paste was asked for (device px) and whether a text could be typed there.
    paste_at: Option<(i32, i32, bool)>,
    pub(super) notebook: Notebook,
    /// The folders of the notes and the pinned clips, and the one the Notes and Clipboard tabs show (`None`: all).
    pub(super) folders: super::folders::Folders,
    pub(super) folder_filter: Option<u64>,
    pub(super) phone: Option<PhoneCard>,
    /// The note open on the Notes tab and its text box.
    pub(super) editing: Option<(u64, Entity<gpui_kit::component::input::TextareaState>)>,
    /// The window that had the keyboard before a note was opened (it gets it back).
    front_before: isize,
    // ---- several at once (`acts.rs`)
    /// The activity put on the pill by a click on its bubble.
    picked: Option<Act>,
    /// The bubbles' windows.
    bubbles: Vec<BubbleWin>,
    /// The resting pill's width with a timer, a stopwatch or the weather (logical px at 100 %; 0 before it is measured).
    pub(super) rest_w: f32,
    black_desktop: Option<Rect>,
    /// The music's beat now, 0 to 1 (the output's level, falling slowly): the bars and the progress bar bounce with it.
    pub(super) beat: f32,
    beat_at: u64,
    /// The pointer on the resting pill: it swells a little (0 to 1, eased), and sinks a little while pressed (below 0).
    pub(super) hover: f32,
    pub(super) pill_hover: [f32; 3],
    hover_motion: [shape::Hover; 4],
    // 0 for a single pill, 1..=3 for a split layout.
    hover_target: Option<usize>,
    // ---- screenshots and recording
    shooting: bool,
    pub(super) rec: Option<rf_win::record::Recorder>,
    /// A recording about to start: when the countdown began and the part of the screen.
    pub(super) rec_count: Option<(u64, Rect)>,
    /// A recording being started or finished (its threads are at work).
    rec_busy: bool,
    pub(super) rec_cfg: RecCfg,
    /// HyperDownload's downloads now, and what its thread last read (`watch_downloads`).
    pub(super) downloads: Vec<super::downloads::Dl>,
    dl_feed: Arc<std::sync::Mutex<DlFeed>>,
    dl_on: Arc<std::sync::atomic::AtomicBool>,
    /// Notes open in windows of their own (`note_window.rs`).
    note_windows: Vec<(u64, AnyWindowHandle)>,
}

impl Island {
    fn duration(&self) -> u64 {
        if self.host.animations() { shape::duration_ms(self.s.speed, shape::grows(self.from, self.to)) } else { 0 }
    }

    pub(super) fn has_music(&self) -> bool {
        self.s.music && !self.music_pause.expired() && self.snap.session.as_ref().is_some_and(|m| !m.title.trim().is_empty())
    }

    pub(super) fn playing(&self) -> bool {
        self.snap.session.as_ref().is_some_and(|m| m.playing)
    }

    /// The shape a view has (with `k`).
    pub(super) fn size_of(&self, view: View) -> Size {
        self.size_with(view, self.tab)
    }

    /// The shape a view has with this tab open (the clock card's and the big island's size follows the tab).
    pub(super) fn size_with(&self, view: View, tab: Tab) -> Size {
        match view {
            View::Rest if self.flash_now(backdrop::now_ms()).is_some() => shape::FLASH_PILL,
            View::Rest if self.main_act() == Some(Act::Music) => shape::MUSIC_PILL,
            View::Rest if self.main_act() == Some(Act::Download) => shape::DOWNLOAD_PILL,
            View::Rest if self.main_act() == Some(Act::Record) => shape::REC_PILL,
            // (as wide as what it shows: measured as it is drawn, `views::time_pill_width`)
            View::Rest if self.rest_extras() => Size::new(if self.rest_w > 0. { self.rest_w } else { shape::WIDE_PILL.w }, shape::WIDE_PILL.h, shape::WIDE_PILL.r),
            View::Rest => shape::PILL,
            View::Clock | View::Big if tab == Tab::Home => shape::home(!self.s.home_apps.is_empty()),
            // (with music the card is the big island's size)
            View::Clock if self.has_music() => shape::BIG,
            View::Clock => shape::CLOCK_CARD,
            View::Paste => shape::PASTE,
            View::Player => shape::PLAYER,
            View::Big => shape::BIG,
            View::Notice if matches!(self.notice, Some(Notice::Shot(_))) => shape::SCREENSHOT_RESULT,
            View::Notice if matches!(self.notice, Some(Notice::Recorded(_))) => shape::SHOT,
            View::Notice if self.notice.as_ref().is_some_and(Notice::has_file_actions) => shape::FILE_RESULT,
            View::Notice => shape::NOTICE,
            View::Share if self.outgoing.as_ref().is_some_and(|o| o.picking()) => shape::SHARE,
            View::Share => shape::NOTICE,
            View::Offer if self.incoming.first().is_some_and(|i| i.state == InState::Asking) => shape::OFFER,
            View::Offer => shape::NOTICE,
            View::Phone => shape::PHONE,
            View::Downloads => shape::downloads_card(self.downloads.len()),
            View::RecordSetup => shape::REC_SETUP,
            View::Recording => shape::REC_CARD,
            View::ClockMini if self.main_act() == Some(Act::Stopwatch) => shape::CLOCK_MINI_WATCH,
            View::ClockMini => shape::CLOCK_MINI,
        }
        .at(self.k)
    }

    /// Filter unavailable items before both measuring and drawing the pill.
    pub(super) fn idle_items(&self) -> Vec<crate::rest::RestItem> {
        use crate::rest::{self, RestItem::*};
        rest::visible(&self.rest_entries, |item| match item {
            Weather => self.weather.is_some(),
            Battery => rest::battery_part(&self.battery, &self.bt_batteries).is_some(),
            Countdown => self.idle_count().is_some(),
            Text => !rest::clip_text(&self.s.rest_text).is_empty(),
            Time | Date | Lunar => true,
        })
    }

    pub(super) fn idle_count(&self) -> Option<crate::rest::Count> {
        use chrono::Datelike;
        let today = chrono::Local::now();
        crate::rest::countdown(&self.s.countdown_date, (today.year(), today.month(), today.day()))
    }

    pub(super) fn rest_extras(&self) -> bool {
        matches!(self.main_act(), Some(Act::Timer | Act::Stopwatch)) || self.idle_items().iter().any(|item| *item != crate::rest::RestItem::Time)
    }

    /// What runs now, in Islet's order: a timer, a stopwatch, the music.
    fn running_acts(&self) -> impl Iterator<Item = Act> + Clone {
        [
            (self.rec.is_some() || self.rec_count.is_some()).then_some(Act::Record),
            self.timer.running().then_some(Act::Timer),
            self.stopwatch.running().then_some(Act::Stopwatch),
            self.has_music().then_some(Act::Music),
            (self.s.downloads && !self.downloads.is_empty()).then_some(Act::Download),
        ].into_iter().flatten()
    }

    /// What the pill shows (`None`: the time only).
    pub(super) fn main_act(&self) -> Option<Act> {
        acts::slots(self.running_acts(), self.picked).0
    }

    /// What bubble `slot` holds and its size (logical px, with `k`).
    pub(super) fn bubble_at(&self, slot: usize, now: u64) -> Option<(Act, Size)> {
        let _ = now;
        let act = acts::slots(self.running_acts(), self.picked).1.nth(slot)?;
        // a round bubble, always (a whole, even number of device px across, so that it is round on the screen)
        let d = (36. * self.k * shape::drop_scale(self.merge) * self.dev / 2.).round() * 2.;
        let h = d / self.dev;
        Some((act, Size::new(h, h, h / 2.)))
    }

    /// A click on a bubble: its activity goes on the pill, the pill's becomes a bubble.
    pub(super) fn promote(&mut self, act: Act, cx: &mut Context<Self>) {
        self.picked = Some(act);
        if self.view == View::Rest {
            self.retarget(cx);
        }
        cx.notify();
    }

    /// The bubbles follow the pill `f` (shown only while the island rests, and not over a full-screen program).
    fn sync_bubbles(&mut self, f: Size, now: u64, cx: &mut Context<Self>) {
        if self.bubbles.is_empty() {
            return;
        }
        let show = self.view == View::Rest && !self.hidden && !self.tucked && self.merge < 0.95;
        let sizes: Vec<(f32, f32)> = if show { (0..acts::MAX_BUBBLES).filter_map(|i| self.bubble_at(i, now)).map(|(_, s)| (s.w, s.h)).collect() } else { Vec::new() };
        if sizes.is_empty() && self.bubbles.iter().all(|b| !matches!(b.placed, Some((_, true)))) {
            return;
        }
        let d = self.dev;
        let g = shape::in_window(f, self.k);
        let win = self.window_rect();
        let pill = [win.left as f32 + g[0] * d, win.top as f32 + g[1] * d, g[2] * d, g[3] * d];
        let dev_sizes: Vec<(f32, f32)> = sizes.iter().map(|(w, h)| (w * d, h * d)).collect();
        let mut rects = acts::bubble_rects(pill, &dev_sizes, 8. * self.k * d);
        // (flowing into the pill: to the middle of its round end on their side)
        if self.merge > 0. {
            for (i, r) in rects.iter_mut().enumerate() {
                let into = if i == 0 { pill[0] + pill[2] - pill[3] / 2. } else { pill[0] + pill[3] / 2. };
                r[0] = shape::drop_x(r[0] + r[2] / 2., into, self.merge) - r[2] / 2.;
            }
        }
        for (i, b) in self.bubbles.iter_mut().enumerate() {
            let hwnd = b.hwnd;
            let Some(r) = rects.get(i) else {
                if let Some((r, true)) = b.placed {
                    b.placed = Some((r, false));
                    cx.foreground_executor().spawn(async move { island::set_visible(hwnd, false) }).detach();
                }
                continue;
            };
            let r = Rect::from_xywh(r[0].round() as i32, r[1].round() as i32, r[2].round() as i32, r[3].round() as i32);
            let was = b.placed;
            if was == Some((r, true)) {
                continue;
            }
            b.placed = Some((r, true));
            b.glass.borrow_mut().set_frame([0., 0., r.width() as f32, r.height() as f32], r.height() as f32 / d / 2.);
            let shown = was.is_some_and(|(_, s)| s);
            cx.foreground_executor()
                .spawn(async move {
                    island::place(hwnd, r);
                    if !shown {
                        island::set_visible(hwnd, true);
                    }
                })
                .detach();
            let v = b.view.downgrade();
            cx.spawn(async move |_, cx| {
                let _ = v.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
    }

    /// The bubbles' glass lets go of their windows (the island is going away).
    pub(super) fn release_bubbles(&mut self) {
        for b in &self.bubbles {
            b.glass.borrow_mut().release();
        }
    }

    /// The shape now, how far the move is (0 to 1), and whether it is still moving.
    pub(super) fn current(&self, now: u64) -> (Size, f32, bool) {
        let t = shape::progress(now.saturating_sub(self.since), self.duration());
        (shape::between(self.from, self.to, shape::eased(self.from, self.to, t)), t, t < 1.0)
    }

    /// Turns to `view` from wherever the island is now (a click in the middle of a move turns it around without a jump).
    fn go(&mut self, view: View, cx: &mut Context<Self>) {
        self.prev_tab = self.tab;
        if !matches!(view, View::Clock | View::Big) && self.editing.is_some() {
            self.close_note(cx);
        }
        // the big island opens on Home (as Islet); the card opened from a timer or a stopwatch on the pill, on the clock
        if view == View::Big && self.view == View::Player {
            self.tab = Tab::Home;
        } else if view == View::Clock && self.view == View::ClockMini {
            self.tab = Tab::Clock;
        } else if view == View::Clock && self.view == View::Rest {
            self.tab = if matches!(self.main_act(), Some(Act::Timer | Act::Stopwatch)) { Tab::Clock } else { Tab::Home };
        }
        // the clock card opens on what runs: the timer, else the stopwatch, else where it was left
        if matches!(view, View::Clock | View::Big) && self.tab == Tab::Clock && self.view != view {
            if self.timer.is_set() {
                self.clock_mode = clock::ClockMode::Timer;
            } else if self.stopwatch.is_used() {
                self.clock_mode = clock::ClockMode::Stopwatch;
            }
        }
        if view != View::Paste {
            self.paste_at = None;
        }
        if !matches!(view, View::Clock | View::Big) {
            self.alarm_edit = None;
        }
        if view != View::Phone {
            self.phone = None;
        }
        // (the files a send card kept for the QR card's way back: going anywhere else from the QR card, they are let go)
        if self.view == View::Phone && view != View::Share && self.outgoing.as_ref().is_some_and(|o| !o.sending()) {
            self.outgoing = None;
        }
        let now = backdrop::now_ms();
        self.from = self.current(now).0;
        self.prev_view = self.view;
        self.view = view;
        self.sync_battery_pace();
        self.to = self.size_of(view);
        self.since = now;
        self.slide_from = self.slide_now;
        self.slide_to = self.slide_for(self.to);
        self.away_since = None;
        self.devices_open = false;
        self.seeking = None;
        if view == View::Rest {
            self.give_keyboard_back();
        } else {
            self.watch_outside(cx);
        }
        cx.notify();
    }

    /// While the island is open, a click anywhere outside it (and outside its bubbles) closes it to the pill, as Islet 1.0.8's
    /// `CollapseAfterOutsideClick`: a look at the music, then a click on the page, and it is small again. The island never has the
    /// focus, so the button is read from the mouse's state every 16 ms (a click is longer than that) while it is open, and not at all
    /// while it rests.
    fn watch_outside(&mut self, cx: &mut Context<Self>) {
        if self.outside_watch {
            return;
        }
        self.outside_watch = true;
        // (the button that opened it may still be down: only a press that starts after this counts)
        self.outside_down = rf_win::dock::zoomwatch::pointer().is_some_and(|(_, _, down)| down);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let go_on = this.update(cx, |me, cx| me.check_outside(cx)).unwrap_or(false);
                if !go_on {
                    break;
                }
            }
        })
        .detach();
    }

    /// One look for [`watch_outside`]. False when the island rests again (the watch ends).
    fn check_outside(&mut self, cx: &mut Context<Self>) -> bool {
        if self.view == View::Rest {
            self.outside_watch = false;
            return false;
        }
        let Some((x, y, down)) = rf_win::dock::zoomwatch::pointer() else { return true };
        let pressed = down && !self.outside_down;
        self.outside_down = down;
        if !pressed {
            return true;
        }
        let now = backdrop::now_ms();
        let on_island = self.island_on_screen(now).contains(x, y);
        let on_bubble = self.bubbles.iter().any(|b| b.placed.is_some_and(|(r, shown)| shown && r.contains(x, y)));
        if on_island || on_bubble {
            return true;
        }
        if self.devices_open {
            // (a click beside the list of speakers closes the list, not the card)
            self.devices_open = false;
            cx.notify();
            return true;
        }
        // what waits for an answer or is being written stays: an offer of files, the phone's QR (closed by its X), a note open on the
        // card, a drag or a seek under way
        let holds = matches!(self.view, View::Offer | View::Phone) || self.editing.is_some() || self.press.is_some() || self.seeking.is_some();
        if !holds {
            let v = self.rest_view();
            self.go(v, cx);
        }
        true
    }

    /// The view stays, its shape changed (music came or went, the size setting moved): it moves to the new shape.
    fn retarget(&mut self, cx: &mut Context<Self>) {
        let want = self.size_of(self.view);
        if want != self.to {
            let now = backdrop::now_ms();
            self.from = self.current(now).0;
            self.to = want;
            self.prev_view = self.view;
            self.since = now;
            self.slide_from = self.slide_now;
            self.slide_to = self.slide_for(want);
            cx.notify();
        }
    }

    /// How far the island slides in for shape `s` (with `k`) to be all on the screen.
    fn slide_for(&self, s: Size) -> i32 {
        let d = self.dev;
        // (with the swelling under the pointer)
        let w = ((s.w + 12. * self.k) * d).round() as i32;
        shape::slide_in(self.offset, self.mon.rect.width(), w, (shape::EDGE * d).round() as i32)
    }

    /// Where the pill may be dragged to: its resting shape stays on the screen.
    fn clamp_place(&self, offset: i32) -> i32 {
        let d = self.dev;
        let w = ((self.size_of(View::Rest).w + 12. * self.k) * d).round() as i32;
        shape::clamp_offset(offset, self.mon.rect.width(), w + 2 * (shape::EDGE * d).round() as i32)
    }

    /// The slide at `now` (with the shape's move; no overshoot), and the window moved to it when it changed.
    fn follow_slide(&mut self, t: f32, cx: &mut Context<Self>) {
        let e = shape::eased(self.from, self.to, t);
        let s = (self.slide_from as f32 + (self.slide_to - self.slide_from) as f32 * e).round() as i32;
        if s != self.slide_now {
            self.slide_now = s;
            let (hwnd, rect) = (self.hwnd, self.window_rect());
            // (from the message loop, outside this draw: moving the window sends it messages)
            cx.foreground_executor().spawn(async move { island::place(hwnd, rect) }).detach();
        }
    }

    fn next_view(&self) -> View {
        match self.view {
            View::Rest if self.main_act() == Some(Act::Music) => View::Player,
            View::Rest if self.main_act() == Some(Act::Download) => View::Downloads,
            View::Rest if self.main_act() == Some(Act::Record) => if self.rec.is_some() { View::Recording } else { View::Rest },
            View::Rest if matches!(self.main_act(), Some(Act::Timer | Act::Stopwatch)) => View::ClockMini,
            View::Rest => View::Clock,
            View::ClockMini => View::Clock,
            View::Player => View::Big,
            // (a note being written stays open on a click)
            View::Clock | View::Big if self.editing.is_some() => self.view,
            View::Clock | View::Big | View::Notice | View::Paste | View::Downloads | View::RecordSetup | View::Recording => View::Rest,
            // (an offer waits for its buttons; a send goes on)
            View::Offer => View::Offer,
            View::Share if self.outgoing.as_ref().is_some_and(|o| o.sending()) => View::Share,
            View::Share => self.rest_view(),
            // (the QR stays until its X)
            View::Phone => View::Phone,
        }
    }

    /// Where the island goes back to: an offer still waiting, or the pill.
    pub(super) fn rest_view(&self) -> View {
        if self.incoming.is_empty() { View::Rest } else { View::Offer }
    }

    /// The window's rectangle on the screen (device px).
    fn window_rect(&self) -> Rect {
        let (w, h) = shape::window_size(self.k);
        let (w, h) = ((w * self.dev).round() as i32, (h * self.dev).round() as i32);
        let left = shape::window_left(self.mon.rect.left, self.mon.rect.right, w, self.offset + self.slide_now);
        Rect::from_xywh(left, self.mon.rect.top, w, h)
    }

    /// The island on the screen (device px), to tell whether the pointer is on it.
    fn island_on_screen(&self, now: u64) -> Rect {
        let g = shape::in_window(shape::swollen(self.current(now).0, self.hover, self.k), self.k);
        let w = self.window_rect();
        let d = self.dev;
        Rect::from_xywh(w.left + (g[0] * d) as i32, w.top + (g[1] * d) as i32, (g[2] * d) as i32, (g[3] * d) as i32)
    }

    fn desktop_probe_area(&self, now: u64) -> Option<Rect> {
        if self.hidden || self.tucked || self.view != View::Rest || self.press.is_some() || self.current(now).2 {
            return None;
        }
        let glass = self.glass.borrow();
        if glass.plain() || glass.fallback() {
            return None;
        }
        Some(self.island_on_screen(now))
    }

    fn hover_hit(&self, now: u64) -> Option<usize> {
        if let Some(parts) = self.region.as_ref().filter(|r| r.len() > 1) {
            let (x, y, _) = rf_win::dock::zoomwatch::pointer()?;
            let w = self.window_rect();
            return parts.iter().position(|p| hit::takes_pointer(std::slice::from_ref(p), x - w.left, y - w.top)).map(|i| i + 1);
        }
        self.pointer_on_island(now).then_some(0)
    }

    pub(super) fn check_hover(&self, cx: &mut Context<Self>) {
        if self.view == View::Rest && !self.hidden && !self.tucked && self.hover_target != self.hover_hit(backdrop::now_ms()) {
            cx.notify();
        }
    }

    fn pointer_on_island(&self, now: u64) -> bool {
        rf_win::dock::zoomwatch::pointer().is_some_and(|(x, y, _)| {
            if let Some(region) = self.region.as_ref().filter(|parts| parts.len() > 1) {
                let w = self.window_rect();
                return hit::takes_pointer(region, x - w.left, y - w.top);
            }
            let r = self.island_on_screen(now);
            x >= r.left && x < r.right && y >= r.top && y < r.bottom
        })
    }

    /// The island stands on `mon` now (dragged there): its scale, its glass and its bubbles follow.
    fn switch_monitor(&mut self, mon: MonitorInfo, cx: &mut Context<Self>) {
        self.mon = mon;
        self.dev = mon.scale();
        let now = backdrop::now_ms();
        self.glass.borrow_mut().sync(!self.s.light, self.dev, now);
        for b in &mut self.bubbles {
            b.glass.borrow_mut().sync(!self.s.light, self.dev, now);
            // (placed again on the new monitor at the next frame)
            b.placed = b.placed.map(|(r, shown)| (Rect::from_xywh(r.left, r.top, 0, 0), shown));
        }
        cx.notify();
    }

    /// Moves the island's window to where it stands now. Not at once: from the message loop, after the update that asks for it. A
    /// window moved onto another monitor is sent its new monitor's messages there and then (DPI, display change), and the toolkit,
    /// still inside the island's update, took the application twice and the island ended ("RefCell already borrowed", a drag onto
    /// the second monitor). The moves keep their order.
    fn place(&mut self, cx: &mut Context<Self>) {
        self.region = None;
        let (hwnd, rect) = (self.hwnd, self.window_rect());
        cx.foreground_executor().spawn(async move { island::place(hwnd, rect) }).detach();
    }

    pub(super) fn on_press(&mut self, cx: &mut Context<Self>) {
        let Some((x, _, _)) = rf_win::dock::zoomwatch::pointer() else { return };
        self.press = Some(Press { x, offset: self.offset, dragging: false });
        cx.notify();
        // follow the pointer until the button is let go
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(12)).await;
                let go_on = this.update(cx, |me, cx| me.follow_press(cx)).unwrap_or(false);
                if !go_on {
                    break;
                }
            }
        })
        .detach();
    }

    /// One look at the pointer during a press. False when the press is over.
    fn follow_press(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(mut press) = self.press else { return false };
        let Some((x, _, down)) = rf_win::dock::zoomwatch::pointer() else {
            self.press = None;
            cx.notify();
            return false;
        };
        let dx = x - press.x;
        if !press.dragging && (dx.abs() as f32) > shape::DRAG_START * self.dev {
            press.dragging = true;
        }
        if down {
            // dragged onto another monitor: the island goes over to it, held where it was held
            if press.dragging
                && let Some((x, y, _)) = rf_win::dock::zoomwatch::pointer()
                // (the monitors are read only once the pointer has left this one: not at every look of a drag)
                && !self.mon.rect.contains(x, y)
                && let Some(d) = rf_win::dock::monitors::displays().into_iter().find(|d| d.info != self.mon && d.info.rect.contains(x, y))
            {
                let held = press.x - (self.mon.rect.left + self.mon.rect.right) / 2 - press.offset;
                let held = (held as f32 * d.info.scale() / self.dev).round() as i32;
                self.kept_mon = (!d.primary).then(|| d.name.clone());
                self.switch_monitor(d.info, cx);
                let offset = self.clamp_place(x - held - (d.info.rect.left + d.info.rect.right) / 2);
                self.offset = offset;
                press.x = x;
                press.offset = offset;
                self.slide_now = self.slide_for(self.to);
                self.slide_from = self.slide_now;
                self.slide_to = self.slide_now;
                self.place(cx);
                self.press = Some(press);
                cx.notify();
                return true;
            }
            if press.dragging {
                let offset = self.clamp_place(press.offset + dx);
                if offset != self.offset {
                    self.offset = offset;
                    // (an open card dragged to the edge stays on the screen at once)
                    self.slide_now = self.slide_for(self.to);
                    self.slide_from = self.slide_now;
                    self.slide_to = self.slide_now;
                    self.place(cx);
                    cx.notify();
                }
            }
            self.press = Some(press);
            return true;
        }
        self.press = None;
        if press.dragging {
            let snapped = shape::snapped(self.offset, self.dev);
            if snapped != self.offset {
                self.offset = snapped;
                self.slide_now = self.slide_for(self.to);
                self.slide_from = self.slide_now;
                self.slide_to = self.slide_now;
                self.place(cx);
            }
            self.save_place();
        } else if self.devices_open {
            // a click beside the list closes it
            self.devices_open = false;
        } else if self.view == View::Notice {
            self.dismiss_notice(cx);
        } else if self.view == View::Share && !self.outgoing.as_ref().is_some_and(|o| o.sending()) {
            self.outgoing = None;
            let v = self.rest_view();
            self.go(v, cx);
        } else {
            let next = self.next_view();
            if next != self.view {
                if next != View::Rest {
                    self.take_keyboard();
                }
                self.go(next, cx);
            }
        }
        cx.notify();
        false
    }

    // ---- the player's buttons and bar

    pub(super) fn transport(&mut self, t: Transport) {
        if let Some(m) = &self.media {
            m.transport(t);
        }
    }

    /// The track's place now (ms) and its length, when the program tells.
    pub(super) fn position(&self) -> Option<(u64, u64)> {
        let t = self.snap.timeline?;
        Some((t.position_at(Instant::now(), self.playing()), t.duration_ms))
    }

    /// -10 s / +10 s.
    pub(super) fn jump(&mut self, by_ms: i64) {
        if let (Some((pos, len)), Some(m)) = (self.position(), &self.media) {
            m.seek((pos as i64 + by_ms).clamp(0, len as i64) as u64);
        }
    }

    pub(super) fn bar_fraction(&self, x: f32) -> Option<f32> {
        let (left, w) = self.bar?;
        (w > 0.0).then(|| ((x - left) / w).clamp(0.0, 1.0))
    }

    pub(super) fn seek_end(&mut self, cx: &mut Context<Self>) {
        if let Some(f) = self.seeking.take() {
            if let (Some((_, len)), Some(m)) = (self.position(), &self.media) {
                m.seek((f * len as f32) as u64);
            }
            cx.notify();
        }
    }

    pub(super) fn choose_output(&mut self, id: String, cx: &mut Context<Self>) {
        audio::set_default_output(&id);
        self.devices_open = false;
        cx.notify();
    }

    pub(super) fn toggle_devices(&mut self, cx: &mut Context<Self>) {
        self.devices_open = !self.devices_open && self.audio.devices.len() > 1;
        cx.notify();
    }

    // ---- the clock card's timer and stopwatch

    pub(super) fn timer_toggle(&mut self, cx: &mut Context<Self>) {
        let now = backdrop::now_ms();
        self.timer = if self.timer.running() { self.timer.pause(now) } else { self.timer.start(now) };
        self.retarget(cx);
    }

    pub(super) fn timer_clear(&mut self, cx: &mut Context<Self>) {
        self.timer = Timer::default();
        self.retarget(cx);
    }

    /// The small clock card's X: the timer or the stopwatch on it ends, and the island rests.
    pub(super) fn clock_mini_close(&mut self, cx: &mut Context<Self>) {
        match self.main_act() {
            Some(Act::Timer) => self.timer = Timer::default(),
            Some(Act::Stopwatch) => {
                self.stopwatch = Stopwatch::default();
                self.laps.clear();
            }
            _ => {}
        }
        let v = self.rest_view();
        self.go(v, cx);
    }

    /// The small clock card's pause / go on.
    pub(super) fn clock_mini_toggle(&mut self, cx: &mut Context<Self>) {
        match self.main_act() {
            Some(Act::Timer) => self.timer_toggle(cx),
            Some(Act::Stopwatch) => self.stopwatch_toggle(cx),
            _ => {}
        }
    }

    pub(super) fn stopwatch_toggle(&mut self, cx: &mut Context<Self>) {
        self.stopwatch = self.stopwatch.toggle(backdrop::now_ms());
        self.retarget(cx);
    }

    pub(super) fn stopwatch_clear(&mut self, cx: &mut Context<Self>) {
        self.stopwatch = Stopwatch::default();
        self.laps.clear();
        self.retarget(cx);
    }

    /// Marks a lap on the running stopwatch.
    pub(super) fn stopwatch_lap(&mut self, cx: &mut Context<Self>) {
        if self.stopwatch.running() && self.laps.len() < clock::MAX_LAPS {
            self.laps.push(self.stopwatch.shown(backdrop::now_ms()));
            cx.notify();
        }
    }

    // ---- the clock card's switch and wheels

    pub(super) fn clock_mode_set(&mut self, mode: clock::ClockMode, cx: &mut Context<Self>) {
        self.clock_mode = mode;
        self.wheel_drag = None;
        cx.notify();
    }

    /// A notch (or what a touchpad scrolled, `px` logical px against rows `row` high) on wheel `i`.
    pub(super) fn wheel_scroll(&mut self, i: usize, notches: f32, px: f32, row: f32, cx: &mut Context<Self>) {
        let by = if notches != 0.0 {
            // (scrolling up brings the smaller values down into the middle, as on a phone)
            -(notches.signum() * notches.abs().max(1.0).round()) as i32
        } else {
            self.wheel_acc -= px;
            let whole = (self.wheel_acc / row).trunc();
            self.wheel_acc -= whole * row;
            whole as i32
        };
        if by != 0
            && let Some(w) = self.wheels.get_mut(i)
        {
            w.step(by);
            self.away_since = None;
            cx.notify();
        }
    }

    pub(super) fn wheel_press(&mut self, i: usize, y: f32) {
        if let Some(w) = self.wheels.get(i) {
            self.wheel_drag = Some((i, y, w.pos));
            self.away_since = None;
        }
    }

    /// The pointer moved to `y` with the button down: the wheel follows it (`row` logical px a value).
    pub(super) fn wheel_move(&mut self, y: f32, row: f32, cx: &mut Context<Self>) {
        if let Some((i, y0, p0)) = self.wheel_drag
            && let Some(w) = self.wheels.get_mut(i)
        {
            w.drag_to(p0 - (y - y0) / row);
            cx.notify();
        }
    }

    /// Let go: the wheel eases onto the nearest value.
    pub(super) fn wheel_release(&mut self, cx: &mut Context<Self>) {
        if self.wheel_drag.take().is_some() {
            cx.notify();
        }
    }

    /// The wheels ease onto their values at `now`; true while one still moves (another frame is wanted).
    fn ease_wheels(&mut self, now: u64) -> bool {
        let dt = now.saturating_sub(self.wheels_at).min(100) as f32;
        self.wheels_at = now;
        let held = self.wheel_drag.map(|(i, _, _)| i);
        let mut moving = false;
        for (i, w) in self.wheels.iter_mut().enumerate() {
            if Some(i) != held {
                moving |= w.ease(dt);
            }
        }
        moving
    }

    /// The timer's wheels as a length (ms).
    fn wheel_timer_ms(&self) -> u64 {
        let [h, m, s] = WHEEL_TIMER.map(|i| self.wheels[i].value() as u64);
        (h * 3600 + m * 60 + s) * 1000
    }

    /// Starts a timer of `ms` (a new one: what ran before is replaced), and counts the length as used.
    pub(super) fn timer_run(&mut self, ms: u64, cx: &mut Context<Self>) {
        if ms == 0 {
            return;
        }
        self.timer = Timer { set_ms: ms, left_ms: ms, ends_at: None }.start(backdrop::now_ms());
        clock::remember_timer(&mut self.timers, ms);
        self.save_timers();
        self.retarget(cx);
    }

    /// The wheels' length started.
    pub(super) fn timer_from_wheels(&mut self, cx: &mut Context<Self>) {
        let ms = self.wheel_timer_ms();
        self.timer_run(ms, cx);
    }

    /// A length used before, started (and shown on the wheels, for next time).
    pub(super) fn timer_preset(&mut self, ms: u64, cx: &mut Context<Self>) {
        let s = ms / 1000;
        for (i, v) in WHEEL_TIMER.into_iter().zip([s / 3600, s / 60 % 60, s % 60]) {
            self.wheels[i].set(v as i32);
        }
        self.timer_run(ms, cx);
    }

    fn save_timers(&self) {
        let Some(f) = timers_file() else { return };
        if let Ok(json) = serde_json::to_string(&self.timers)
            && let Err(e) = std::fs::write(&f, json)
        {
            log::warn!("islet: cannot keep the timer lengths: {e}");
        }
    }

    // ---- alarms

    /// Alarm `i` on the wheels, to be changed (Save keeps it, Cancel leaves it as it was).
    pub(super) fn alarm_open(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(a) = self.alarms.get(i) {
            let (h, m) = (a.hour, a.minute);
            self.wheels[WHEEL_ALARM[0]].set(i32::from(h));
            self.wheels[WHEEL_ALARM[1]].set(i32::from(m));
            self.alarm_edit = Some((Some(i), h, m));
            self.away_since = None;
            cx.notify();
        }
    }

    /// The wheels' time: the alarm being changed gets it, else it is a new alarm (when there is room for one).
    pub(super) fn alarm_save(&mut self, cx: &mut Context<Self>) {
        let (h, m) = (self.wheels[WHEEL_ALARM[0]].value() as u8, self.wheels[WHEEL_ALARM[1]].value() as u8);
        match self.alarm_edit.take() {
            Some((Some(i), _, _)) => {
                if let Some(a) = self.alarms.get_mut(i) {
                    *a = clock::Alarm::new(h, m);
                }
            }
            _ if self.alarms.len() < clock::MAX_ALARMS => {
                // (the same time twice is one alarm, switched on)
                match self.alarms.iter_mut().find(|a| a.hour == h && a.minute == m) {
                    Some(a) => a.on = true,
                    None => self.alarms.push(clock::Alarm::new(h, m)),
                }
            }
            _ => {}
        }
        self.alarms.sort_by_key(|a| (a.hour, a.minute));
        self.save_alarms();
        cx.notify();
    }

    pub(super) fn alarm_cancel(&mut self, cx: &mut Context<Self>) {
        self.alarm_edit = None;
        cx.notify();
    }

    /// Alarm `i` goes.
    pub(super) fn alarm_delete(&mut self, i: usize, cx: &mut Context<Self>) {
        if i < self.alarms.len() {
            self.alarms.remove(i);
            self.save_alarms();
            // (the one being changed: gone, or one place up)
            self.alarm_edit = match self.alarm_edit {
                Some((Some(e), _, _)) if e == i => None,
                Some((Some(e), h, m)) if e > i => Some((Some(e - 1), h, m)),
                other => other,
            };
        }
        cx.notify();
    }

    pub(super) fn alarm_toggle(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(a) = self.alarms.get_mut(i) {
            a.on = !a.on;
            self.save_alarms();
            cx.notify();
        }
    }

    fn save_alarms(&self) {
        let Some(f) = alarms_file() else { return };
        match serde_json::to_string(&self.alarms) {
            Ok(json) => {
                if let Err(e) = std::fs::write(&f, json) {
                    log::warn!("islet: cannot keep the alarms: {e}");
                }
            }
            Err(e) => log::warn!("islet: cannot write the alarms: {e}"),
        }
    }

    /// An alarm whose minute it is rings (once a day).
    fn check_alarms(&mut self, cx: &mut Context<Self>) {
        if self.alarms.is_empty() {
            return;
        }
        use chrono::Timelike as _;
        let now = chrono::Local::now();
        let minute = (now.hour() as u8, now.minute() as u8);
        let today = now.format("%Y-%m-%d").to_string();
        if let Some(i) = clock::due(&mut self.alarms, &today, minute.0, minute.1) {
            let text = self.alarms[i].text();
            self.save_alarms();
            self.show_notice(Notice::Alarm(text), cx);
        }
    }

    /// Wi-Fi or a Bluetooth device came or went: a short notice on the resting island (the newest change, when several came at once).
    fn check_links(&mut self, now: u64, cx: &mut Context<Self>) {
        let wifi = self.wifi_edges.settled(now, super::links::WIFI_SETTLE);
        let bt = self.bt_edges.settled(now, super::links::BLUETOOTH_SETTLE);
        if self.hidden || self.view != View::Rest || self.press.is_some() {
            return;
        }
        let last = wifi.into_iter().map(|(n, up)| (true, n, up)).chain(bt.into_iter().map(|(n, up)| (false, n, up))).last();
        if let Some((wifi, name, up)) = last {
            // (a headset that reports its battery comes up as a quick alert, not as the plain notice: one of the two per connection)
            if !wifi
                && up
                && self.s.flash_battery
                && let Some((_, p)) = self.bt_batteries.iter().find(|(n, _)| *n == name)
            {
                cx.notify();
                self.flash.push(super::flash::Flash::Headset { name: name.clone(), battery: Some(*p) }, now);
                self.retarget(cx);
                return;
            }
            if self.s.notifications {
                self.show_notice(Notice::Link { wifi, name, up }, cx);
            }
        }
    }

    // ---- screenshots

    fn report_capture_hotkeys(&mut self, failed: Vec<String>, cx: &mut Context<Self>) {
        if !failed.is_empty() {
            let message = format!("{} {}", t!("Windows could not register these shortcuts:"), failed.join(", "));
            self.tool_done(t!("Capture shortcuts").to_owned(), Err(message), cx);
        }
    }

    pub(super) fn shoot(&mut self, cx: &mut Context<Self>) {
        if self.shooting { return; }
        self.shooting = true;
        if self.view != View::Rest { self.go(View::Rest, cx); }
        let host = self.host.clone();
        let edit = self.s.screenshot_edit_first;
        let save = self.s.screenshot_autosave;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(350)).await;
            let result = cx.background_executor().spawn(async move {
                let mut cmd = host.snip_command(std::path::Path::new("-")).ok_or("Cannot start capture")?;
                let out = cmd.output().map_err(|e| e.to_string())?;
                if !out.status.success() { return Err("Capture failed".to_string()); }
                if out.stdout.is_empty() { return Ok(None); }
                let shot = crate::screenshot::Shot::read(out.stdout)?;
                if edit { Ok(Some(shot)) } else { shot.finish(&[], save).map(Some) }
            }).await;
            let _ = this.update(cx, |me, cx| {
                me.shooting = false;
                match result {
                    Ok(Some(shot)) if edit => me.review_shot(shot, save, cx),
                    Ok(None) => {}
                    Ok(Some(shot)) => me.shot_result(Ok(shot), cx),
                    Err(e) => me.shot_result(Err(e), cx),
                }
            });
        }).detach();
    }

    pub(super) fn shot_result(&mut self, result: Result<crate::screenshot::Shot, String>, cx: &mut Context<Self>) {
        match result {
            Ok(shot) => self.show_notice(Notice::Shot(shot), cx),
            Err(e) => self.show_notice(Notice::Tool { title: t!("Screenshot").into(), result: Err(e) }, cx),
        }
    }

    pub(super) fn review_shot(&mut self, shot: crate::screenshot::Shot, save: bool, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        cx.defer(move |cx| super::shot_window::review(me, shot, save, cx));
        if self.view == View::Notice { self.dismiss_notice(cx); }
    }

    pub(super) fn save_shot(&mut self, shot: crate::screenshot::Shot, send: bool, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move {
                crate::screenshot::save_picture(&rf_win::snip::encode::png(&shot.frame()))
            }).await;
            let _ = this.update(cx, |me, cx| match result {
                Ok(path) if send => me.send_file(path, cx),
                Ok(path) => me.show_file(path, cx),
                Err(e) => me.shot_result(Err(e), cx),
            });
        }).detach();
    }

    /// Sends a file (the screenshot, the video) to a device on the network: the island's share card.
    pub(super) fn send_file(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        self.notice = None;
        self.dropped(vec![path], cx);
    }

    /// Shows a file in rustyfiles (and the card goes).
    pub(super) fn show_file(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        self.host.reveal_file(path);
        self.dismiss_notice(cx);
    }

    /// Opens a file with its program (and the card goes).
    pub(super) fn open_and_close(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        cx.open_with_system(&path);
        self.dismiss_notice(cx);
    }

    // ---- screen recording

    /// The setup card (or, while it records, the recording's card).
    /// Back to the pill (Cancel).
    pub(super) fn go_rest(&mut self, cx: &mut Context<Self>) {
        let v = self.rest_view();
        self.go(v, cx);
    }

    pub(super) fn record_setup(&mut self, cx: &mut Context<Self>) {
        let v = if self.rec.is_some() { View::Recording } else { View::RecordSetup };
        self.go(v, cx);
    }

    pub(super) fn rec_set(&mut self, f: impl FnOnce(&mut RecCfg), cx: &mut Context<Self>) {
        f(&mut self.rec_cfg);
        cx.notify();
    }

    /// Start on the setup card: the part of the screen (dragged, or the whole island's monitor), then three seconds, then it records.
    pub(super) fn record_go(&mut self, cx: &mut Context<Self>) {
        if self.rec.is_some() || self.rec_count.is_some() || self.rec_busy {
            return;
        }
        self.go(View::Rest, cx);
        let mon = self.mon.rect;
        if self.rec_cfg.screen {
            self.record_countdown(mon, cx);
            return;
        }
        let me = cx.entity().downgrade();
        // (every monitor: the part to record may be on any of them, and a click on one takes it whole)
        let monitors: Vec<(Rect, f32)> = rf_win::dock::monitors::displays().into_iter().map(|d| (d.info.rect, d.info.scale())).collect();
        let monitors = if monitors.is_empty() { vec![(mon, self.dev)] } else { monitors };
        cx.spawn(async move |_, cx| {
            // (the card shrinks away before the screen is dimmed)
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let _ = cx.update(|cx| {
                super::picker::open(
                    monitors,
                    move |rect, cx| {
                        if let Some(r) = rect {
                            let _ = me.update(cx, |me, cx| me.record_countdown(r, cx));
                        }
                    },
                    cx,
                )
            });
        })
        .detach();
    }

    fn record_countdown(&mut self, rect: Rect, cx: &mut Context<Self>) {
        self.rec_count = Some((backdrop::now_ms(), rect));
        self.apply_capture(cx);
        self.retarget(cx);
        cx.notify();
    }

    /// Seconds left before it records (3, 2, 1).
    pub(super) fn countdown_left(&self, now: u64) -> Option<u64> {
        self.rec_count.map(|(at, _)| 3u64.saturating_sub(now.saturating_sub(at) / 1000).max(1))
    }

    /// Every quarter second: the countdown's end starts the recording; a recording that failed by itself is stopped.
    fn check_recording(&mut self, now: u64, cx: &mut Context<Self>) {
        if let Some((at, rect)) = self.rec_count
            && now.saturating_sub(at) >= 3000
            && !self.rec_busy
        {
            self.rec_busy = true;
            let c = self.rec_cfg;
            let opts = rf_win::record::Options {
                rect: (rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top),
                fps: c.fps,
                cursor: c.cursor,
                highlight: c.highlight,
                microphone: c.mic,
                system_audio: c.system,
                path: rf_win::record::new_path(),
            };
            cx.spawn(async move |this, cx| {
                let r = cx.background_executor().spawn(async move { rf_win::record::start(opts) }).await;
                let _ = this.update(cx, |me, cx| {
                    me.rec_busy = false;
                    me.rec_count = None;
                    match r {
                        Ok(rec) => me.rec = Some(rec),
                        Err(e) => {
                            log::warn!("islet: recording did not start: {e}");
                            me.show_notice(Notice::Recorded(Err(e)), cx);
                        }
                    }
                    me.apply_capture(cx);
                    me.retarget(cx);
                    cx.notify();
                });
            })
            .detach();
        }
        if self.rec.as_ref().is_some_and(|r| r.failed().is_some()) {
            self.record_stop(cx);
        }
        if self.rec.is_some() || self.rec_count.is_some() {
            cx.notify();
        }
    }

    pub(super) fn record_pause(&mut self, cx: &mut Context<Self>) {
        if let Some(r) = &self.rec {
            r.pause(!r.paused());
        }
        cx.notify();
    }

    pub(super) fn record_mute(&mut self, cx: &mut Context<Self>) {
        if let Some(r) = &self.rec {
            r.set_mic_muted(!r.mic_muted());
        }
        cx.notify();
    }

    /// Stop: the file is finished on a thread, then its card comes up (open it, send it, show it).
    pub(super) fn record_stop(&mut self, cx: &mut Context<Self>) {
        if self.rec_count.take().is_some() && self.rec.is_none() {
            self.apply_capture(cx);
            self.retarget(cx);
            return;
        }
        let Some(rec) = self.rec.take() else { return };
        self.rec_busy = true;
        if self.view == View::Recording {
            self.go(View::Rest, cx);
        }
        cx.spawn(async move |this, cx| {
            let r = cx.background_executor().spawn(async move { rec.stop() }).await;
            let _ = this.update(cx, |me, cx| {
                me.rec_busy = false;
                me.apply_capture(cx);
                me.show_notice(Notice::Recorded(r), cx);
            });
        })
        .detach();
        self.apply_capture(cx);
        self.retarget(cx);
    }

    // ---- downloads

    /// What the downloads' thread read: the list (the pill, the bubble, the card follow it) and the downloads that ended (a notice).
    fn check_downloads(&mut self, cx: &mut Context<Self>) {
        let (list, ended) = {
            let Ok(mut f) = self.dl_feed.lock() else { return };
            if !f.fresh {
                return;
            }
            f.fresh = false;
            (f.list.clone(), std::mem::take(&mut f.ended))
        };
        let had = !self.downloads.is_empty();
        self.downloads = list;
        if !self.s.downloads {
            self.downloads.clear();
        }
        if self.view == View::Downloads && self.downloads.is_empty() {
            let v = self.rest_view();
            self.go(v, cx);
        } else if had != !self.downloads.is_empty() || matches!(self.view, View::Rest | View::Downloads) {
            self.retarget(cx);
        }
        if self.s.downloads
            && let Some(e) = ended.into_iter().last()
            && !self.hidden
            && matches!(self.view, View::Rest | View::Notice)
            && self.press.is_none()
        {
            self.show_notice(Notice::Download { name: e.name, path: e.path, ok: e.ok }, cx);
        }
        cx.notify();
    }

    /// Pause, resume or cancel a download (`aria2.pause`, `unpause`, `remove`), off the UI thread.
    pub(super) fn download_do(&mut self, gid: String, what: &'static str, cx: &mut Context<Self>) {
        // (shown at once; the add-on's answer follows on the next look)
        if let Some(d) = self.downloads.iter_mut().find(|d| d.gid == gid) {
            match what {
                "aria2.pause" => d.paused = true,
                "aria2.unpause" => d.paused = false,
                _ => {}
            }
        }
        if what == "aria2.remove" {
            self.downloads.retain(|d| d.gid != gid);
            if self.downloads.is_empty() && self.view == View::Downloads {
                let v = self.rest_view();
                self.go(v, cx);
            } else {
                self.retarget(cx);
            }
        }
        let host = self.host.clone();
        std::thread::spawn(move || {
            if let Some(rpc) = host.downloads_bridge()
                && let Err(e) = rpc.call(what, vec![serde_json::json!(gid)])
            {
                log::warn!("islet: {what} {gid}: {e}");
            }
        });
        cx.notify();
    }

    /// "Get text" on a screenshot's card: the text in it goes to the clipboard (Windows' recognizer, on a worker thread).
    pub(super) fn shot_text(&mut self, shot: crate::screenshot::Shot, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let text = cx
                .background_executor()
                .spawn(async move {
                    #[cfg(windows)]
                    {
                        let frame = shot.frame();
                        rf_win::ocr::recognize_text(&rf_win::thumbs::Bgra { width: frame.width, height: frame.height, data: frame.bgra }).map_err(|e| e.to_string())
                    }
                    #[cfg(not(windows))]
                    {
                        let _ = shot;
                        Err::<String, String>("needs Windows".into())
                    }
                })
                .await;
            let _ = this.update(cx, |me, cx| match text {
                Ok(t) if !t.trim().is_empty() => {
                    cx.write_to_clipboard(ClipboardItem::new_string(t));
                    me.dismiss_notice(cx);
                    me.copied_at = backdrop::now_ms();
                    cx.notify();
                }
                Ok(_) => me.show_notice(Notice::Tool { title: t!("Get text").to_string(), result: Err(t!("No text in the picture").to_string()) }, cx),
                Err(e) => me.show_notice(Notice::Tool { title: t!("Get text").to_string(), result: Err(e) }, cx),
            });
        })
        .detach();
    }

    /// Opens the Tools window (on `tool` with `files` when given).
    /// The office tools, on their page in the main rustyfiles window (`--tools=`: a running window shows it, else one opens on it),
    /// with `tool` and the files given.
    pub(super) fn open_tools(&mut self, tool: Option<rf_tools::Tool>, files: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        if self.outgoing.is_some() && !files.is_empty() {
            self.cancel_share(cx);
        }
        // the island gets out of the way at once: an open card stayed up over the new window (it stands on top of everything), and only
        // went when the pointer had been away from it for a while
        if self.view != View::Rest {
            let v = self.rest_view();
            self.go(v, cx);
        }
        let host = self.host.clone();
        cx.defer(move |cx| host.open_tools(tool, files, cx));
    }

    /// A tool's job ended: the island says so (Open, Show, Send).
    pub(super) fn tool_done(&mut self, title: String, result: Result<Vec<std::path::PathBuf>, String>, cx: &mut Context<Self>) {
        if self.hidden {
            return;
        }
        self.show_notice(Notice::Tool { title, result }, cx);
    }

    /// Shows a downloaded file in the file manager (and the notice goes).
    pub(super) fn show_download(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        self.host.reveal_file(path);
        if matches!(self.notice, Some(Notice::Download { .. } | Notice::Tool { .. })) {
            self.dismiss_notice(cx);
        }
    }

    /// Opens a downloaded file with its program (and the notice goes).
    pub(super) fn open_download(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        cx.open_with_system(&path);
        if matches!(self.notice, Some(Notice::Download { .. } | Notice::Tool { .. })) {
            self.dismiss_notice(cx);
        }
    }

    /// Snooze on a ringing notice: it stops, and a timer of five minutes runs.
    pub(super) fn snooze(&mut self, cx: &mut Context<Self>) {
        if let Some(Notice::Reminder { id, .. }) = &self.notice {
            let id = *id;
            if self.notebook.snooze(id, chrono::Utc::now().timestamp_millis()) {
                self.save_notes();
            }
            self.notice = None;
            let v = self.rest_view();
            self.go(v, cx);
            return;
        }
        let now = backdrop::now_ms();
        self.timer = Timer::default().add(clock::SNOOZE_MIN, now);
        self.dismiss_notice(cx);
    }

    /// Opens the clock card whatever plays (a right click on the island).
    pub(super) fn open_clock(&mut self, cx: &mut Context<Self>) {
        if self.editing.is_some() {
            return;
        }
        if self.view != View::Clock {
            self.go(View::Clock, cx);
        } else {
            self.go(View::Rest, cx);
        }
    }

    fn show_notice(&mut self, n: Notice, cx: &mut Context<Self>) {
        self.notice = Some(n);
        self.notice_since = backdrop::now_ms();
        self.go(View::Notice, cx);
    }

    pub(super) fn dismiss_notice(&mut self, cx: &mut Context<Self>) {
        // (a reminder clicked away is done: once it goes, every day it moves to tomorrow)
        if let Some(Notice::Reminder { id, .. }) = &self.notice
            && self.notebook.reminder_done(*id, Self::next_daily_ms)
        {
            self.save_notes();
        }
        self.notice = None;
        let v = self.rest_view();
        self.go(v, cx);
    }

    // ---- clipboard

    pub(super) fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.editing.is_some() {
            self.close_note(cx);
        }
        self.prev_tab = self.tab;
        self.tab = tab;
        self.sync_battery_pace();
        self.away_since = None;
        if tab == Tab::Home {
            self.want_app_icons(cx);
        }
        self.retarget(cx);
        cx.notify();
    }

    /// Looks at the clipboard (every quarter second): a new copy goes into the history.
    fn watch_clipboard(&mut self, now: u64, cx: &mut Context<Self>) {
        if !self.s.clipboard {
            return;
        }
        let seq = rf_win::clipboard::sequence();
        if seq == self.clip_seq {
            return;
        }
        self.clip_seq = seq;
        if seq == self.own_seq || rf_win::clipboard::is_private() {
            return;
        }
        let Some(item) = cx.read_from_clipboard() else { return };
        let (mut text, mut files, mut picture) = (None, None, None);
        for e in item.entries() {
            match e {
                ClipboardEntry::String(s) => text = Some(s.text().to_string()),
                ClipboardEntry::ExternalPaths(p) => files = Some(p.paths().to_vec()),
                ClipboardEntry::Image(i) => picture = Some(i.clone()),
            }
        }
        // (files first: Explorer also puts their names as text; then a text, a picture last: a sheet's cells come with a picture of them)
        let content = if let Some(f) = files.filter(|f| !f.is_empty()) {
            Content::Files(f)
        } else if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            Content::Text(t)
        } else if let Some(p) = picture {
            let key = p.id;
            self.pictures.insert(key, Arc::new(p));
            Content::Picture { key, w: 0, h: 0 }
        } else {
            return;
        };
        let at = chrono::Utc::now().timestamp_millis();
        for gone in self.clips.add(content, at) {
            self.pictures.remove(&gone);
        }
        if self.s.notifications && !self.hidden {
            self.copied_at = now;
        }
        cx.notify();
    }

    /// Puts a clip back on the clipboard (the island's own write is not taken as a new copy).
    pub(super) fn copy_clip(&mut self, id: u64, cx: &mut Context<Self>) -> bool {
        let Some(c) = self.clips.find(id).cloned() else { return false };
        let ok = match &c.content {
            Content::Text(t) => {
                cx.write_to_clipboard(ClipboardItem::new_string(t.clone()));
                true
            }
            Content::Files(f) => rf_win::clipboard::set_files(windows::Win32::Foundation::HWND(self.hwnd as *mut _), f, rf_win::fileops::Transfer::Copy).is_ok(),
            Content::Picture { key, .. } => match self.pictures.get(key) {
                Some(p) => {
                    cx.write_to_clipboard(ClipboardItem::new_image(p));
                    true
                }
                None => false,
            },
        };
        if ok {
            self.own_seq = rf_win::clipboard::sequence();
            self.clip_seq = self.own_seq;
            // (it goes to the top, as a copy would put it)
            let at = chrono::Utc::now().timestamp_millis();
            for gone in self.clips.add(c.content, at) {
                self.pictures.remove(&gone);
            }
            self.copied_at = backdrop::now_ms();
        }
        cx.notify();
        ok
    }

    pub(super) fn pin_clip(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.clips.toggle_pin(id) {
            self.save_clips();
        }
        cx.notify();
    }

    pub(super) fn remove_clip(&mut self, id: u64, cx: &mut Context<Self>) {
        let was_pinned = self.clips.find(id).is_some_and(|c| c.pinned);
        if let Some(key) = self.clips.remove(id) {
            self.pictures.remove(&key);
        }
        if was_pinned {
            self.save_clips();
        }
        cx.notify();
    }

    pub(super) fn clear_clips(&mut self, cx: &mut Context<Self>) {
        for key in self.clips.clear_unpinned() {
            self.pictures.remove(&key);
        }
        cx.notify();
    }

    fn save_clips(&self) {
        if let Some(f) = clips::file() {
            // (small: written at once, so nothing is lost when the island ends right after)
            if let Some(d) = f.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            if let Err(e) = std::fs::write(&f, self.clips.pinned_json()) {
                log::warn!("islet: cannot write {}: {e}", f.display());
            }
        }
    }

    // ---- quick paste

    /// Quick paste follows its setting (and the clipboard's: it pastes from the history).
    fn sync_quick_paste(&mut self) {
        if self.alert_owner.is_some() && self.s.clipboard != self.clipboard_owner.is_some() {
            self.clipboard_owner = if self.s.clipboard { pipe::announce_owner(true) } else { None };
        }
        let want = self.s.clipboard && self.s.quick_paste;
        if want && self.quick.is_none() {
            let tx = self.events.clone();
            self.quick = rf_win::quickpaste::start(move |e| {
                let _ = tx.unbounded_send(Event::QuickPaste(e));
            });
            if self.quick.is_none() {
                log::warn!("islet: quick paste: no mouse hook");
            }
        } else if !want {
            self.quick = None;
        }
    }

    fn on_quick_paste(&mut self, e: rf_win::quickpaste::Event, cx: &mut Context<Self>) {
        use rf_win::quickpaste::Event as Q;
        match e {
            Q::Fired { x, y, text_cursor } => {
                if self.hidden || self.editing.is_some() {
                    return;
                }
                self.go(View::Paste, cx);
                self.paste_at = Some((x, y, text_cursor));
            }
            Q::Pressed { x, y } => {
                if self.view == View::Paste {
                    let r = self.island_on_screen(backdrop::now_ms());
                    if !(x >= r.left && x < r.right && y >= r.top && y < r.bottom) {
                        let v = self.rest_view();
                        self.go(v, cx);
                    }
                }
            }
        }
    }

    /// A text picked in quick paste: copied, and pasted where the press was when a text could be typed there.
    pub(super) fn paste_clip(&mut self, id: u64, cx: &mut Context<Self>) {
        let at = self.paste_at.take();
        if !self.copy_clip(id, cx) {
            return;
        }
        let v = self.rest_view();
        self.go(v, cx);
        if let Some((x, y, true)) = at {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(40));
                let back = rf_win::dock::zoomwatch::pointer().map_or((x, y), |(px, py, _)| (px, py));
                rf_win::quickpaste::click_at((x, y), back);
                std::thread::sleep(Duration::from_millis(60));
                rf_win::quickpaste::ctrl_v();
            });
        }
    }

    // ---- notes

    fn save_notes(&self) {
        if let Some(f) = notes::file() {
            // (small: written at once, so nothing is lost when the island ends right after)
            if let Some(d) = f.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            if let Err(e) = std::fs::write(&f, self.notebook.to_json()) {
                log::warn!("islet: cannot write {}: {e}", f.display());
            }
        }
    }

    /// Opens a note (a new one when `id` is `None`) to write in: the island takes the keyboard.
    pub(super) fn open_note(&mut self, id: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_some() {
            self.close_note(cx);
        }
        let now = chrono::Utc::now().timestamp_millis();
        let id = id.unwrap_or_else(|| self.notebook.add(now));
        let text = self.notebook.get(id).map(|n| n.text.clone()).unwrap_or_default();
        let state = cx.new(|cx| {
            let mut st = gpui_kit::component::input::TextareaState::new(window, cx).rows(6);
            st.set_value(text, window, cx);
            st
        });
        self.take_keyboard();
        state.update(cx, |st, cx| st.focus(window, cx));
        self.editing = Some((id, state));
        self.away_since = None;
        cx.notify();
    }

    /// Closes the note being written: its text is kept (an empty note goes), and the keyboard goes back.
    pub(super) fn close_note(&mut self, cx: &mut Context<Self>) {
        let Some((id, state)) = self.editing.take() else { return };
        let text = state.read(cx).value().to_string();
        self.notebook.set(id, &text, chrono::Utc::now().timestamp_millis());
        self.save_notes();
        // (the keyboard stays while the card is open: it goes back when the island rests)
        cx.notify();
    }

    /// Opens a note in a window of its own (`None`: a new one); the one written on the island goes there. A note already open in a
    /// window comes forward. The island goes back to its pill.
    pub(super) fn open_note_window(&mut self, id: Option<u64>, cx: &mut Context<Self>) {
        let id = match (id, &self.editing) {
            (None, Some((open, _))) => Some(*open),
            _ => id,
        };
        if self.editing.is_some() {
            self.close_note(cx);
        }
        self.note_windows.retain(|(_, h)| h.update(cx, |_, _, _| ()).is_ok());
        if let Some(id) = id
            && let Some((_, h)) = self.note_windows.iter().find(|(n, _)| *n == id)
        {
            let _ = h.update(cx, |_, window, _| window.activate_window());
            return;
        }
        let id = id.unwrap_or_else(|| self.notebook.notes.iter().map(|n| n.id).chain(self.note_windows.iter().map(|(n, _)| *n)).max().unwrap_or(0) + 1);
        let note = self.notebook.get(id).cloned();
        let folders = self.folder_names();
        rf_win::look::win::allow_any_foreground();
        // (opened once this update is over: Windows draws a new window at once, and its first frame must not find the island locked)
        let me = cx.entity().downgrade();
        cx.defer(move |cx| {
            if let Some(h) = super::note_window::open(me.clone(), id, note, folders, cx) {
                let _ = me.update(cx, |isl, _| isl.note_windows.push((id, h)));
            }
        });
        let v = self.rest_view();
        self.go(v, cx);
    }

    /// A note window saved its note.
    pub(super) fn note_from_window(&mut self, id: u64, draft: &notes::Draft, cx: &mut Context<Self>) {
        if self.notebook.set_all(id, draft, chrono::Utc::now().timestamp_millis()) {
            self.save_notes();
        }
        // (pictures taken out of the note, or of a note that went, leave its folder)
        let keep = self.notebook.get(id).map(|n| n.images.clone()).unwrap_or_default();
        prune_pictures(id, &keep);
        cx.notify();
    }

    // ---- folders (the notes' and the pinned clips')

    /// A new folder (or the one of that name); its id.
    /// The folders (id, name), for a note window.
    pub(super) fn folder_names(&self) -> Vec<(u64, String)> {
        self.folders.list.iter().map(|f| (f.id, f.name.clone())).collect()
    }

    pub(super) fn folder_add(&mut self, name: &str, cx: &mut Context<Self>) -> Option<u64> {
        let id = self.folders.add(name)?;
        self.save_folders();
        cx.notify();
        Some(id)
    }

    /// A folder goes; its notes and clips stay, in none.
    pub(super) fn folder_remove(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.folders.remove(id) {
            if self.notebook.forget_folder(id) {
                self.save_notes();
            }
            self.clips.forget_folder(id);
            self.save_clips();
            self.save_folders();
            if self.folder_filter == Some(id) {
                self.folder_filter = None;
            }
        }
        cx.notify();
    }

    pub(super) fn set_folder_filter(&mut self, f: Option<u64>, cx: &mut Context<Self>) {
        self.folder_filter = f;
        cx.notify();
    }

    /// A clip goes to the next folder (after the last: out of folders).
    pub(super) fn clip_next_folder(&mut self, id: u64, cx: &mut Context<Self>) {
        let now = self.clips.find(id).and_then(|c| c.folder);
        if self.clips.move_to(id, self.folders.next_after(now)) {
            self.save_clips();
        }
        cx.notify();
    }

    fn save_folders(&self) {
        let Some(f) = super::folders::file() else { return };
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Err(e) = std::fs::write(&f, self.folders.to_json()) {
            log::warn!("islet: cannot keep the folders: {e}");
        }
    }

    // ---- reminders

    /// A note whose reminder is due rings on the island (once: it stays until it is done or snoozed).
    fn check_reminders(&mut self, cx: &mut Context<Self>) {
        let now = chrono::Utc::now().timestamp_millis();
        let Some(id) = self.notebook.due(now) else { return };
        if matches!(&self.notice, Some(Notice::Reminder { id: shown, .. }) if *shown == id) {
            return;
        }
        if self.notice.as_ref().is_some_and(Notice::rings) {
            return;
        }
        let title = self.notebook.get(id).and_then(|n| n.title(60)).unwrap_or_else(|| t!("Note").to_string());
        chime();
        self.show_notice(Notice::Reminder { id, title }, cx);
    }

    /// The next `hour:minute` of the day, local time, in ms since 1970.
    pub(super) fn next_daily_ms(hour: u8, minute: u8) -> i64 {
        let next = notes::next_daily(chrono::Local::now().naive_local(), hour, minute);
        next.and_local_timezone(chrono::Local).earliest().map(|d| d.timestamp_millis()).unwrap_or_else(|| chrono::Utc::now().timestamp_millis() + 86_400_000)
    }

    /// A note window was cancelled: pictures added there and not kept leave.
    pub(super) fn prune_note_pictures(&self, id: u64) {
        let keep = self.notebook.get(id).map(|n| n.images.clone()).unwrap_or_default();
        prune_pictures(id, &keep);
    }

    pub(super) fn note_window_closed(&mut self, id: u64) {
        self.note_windows.retain(|(n, _)| *n != id);
    }

    pub(super) fn delete_note(&mut self, cx: &mut Context<Self>) {
        if let Some((id, _)) = &self.editing {
            let id = *id;
            self.editing = None;
            self.notebook.remove(id);
            self.save_notes();
            prune_pictures(id, &[]);
        }
        cx.notify();
    }

    // ---- files on the network

    /// Starts the sharing service (once): sending always works; offers are taken while Settings › Islet › Receive is on.
    fn start_lan(&mut self) {
        if self.lan.is_some() {
            return;
        }
        let save = rf_win::known::KnownFolder::Downloads.path().unwrap_or_else(|| std::env::temp_dir());
        let mut cfg = rf_isletlan::Config::new(self.device_name(), save);
        cfg.receiving = self.s.lan_receive;
        cfg.broadcasts = Box::new(rf_win::sysstatus::network::lan_broadcasts);
        let tx = self.events.clone();
        match rf_isletlan::Service::start(cfg, move |e| {
            let _ = tx.unbounded_send(Event::Lan(e));
        }) {
            Ok(s) => self.lan = Some(s),
            Err(e) => log::warn!("islet: file sharing is off: {e:#}"),
        }
    }

    /// The name the other devices see: the one set in Settings › Islet, else the computer's.
    fn device_name(&self) -> String {
        let set = rf_isletlan::proto::display_name(self.s.device_name.trim());
        if set.is_empty() { super::share::computer_name() } else { set }
    }

    /// Says bye to the other devices (the process ends).
    pub(super) fn stop_lan(&mut self) {
        if let Some(lan) = self.lan.take() {
            lan.stop();
        }
    }

    /// Files are dragged over the island: it opens as a drop target.
    pub(super) fn drag_over(&mut self, cx: &mut Context<Self>) {
        self.drag_at = backdrop::now_ms();
        let busy = self.outgoing.as_ref().is_some_and(|o| o.to.is_some() && o.result.is_none());
        if busy || self.view == View::Share {
            return;
        }
        self.outgoing = Some(Outgoing::dragging());
        self.go(View::Share, cx);
    }

    /// Files were dropped on the island: the devices to send them to.
    pub(super) fn dropped(&mut self, paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        if self.outgoing.as_ref().is_some_and(|o| o.sending()) {
            return;
        }
        let o = Outgoing::dropped(&paths);
        self.outgoing = Some(o);
        if self.view != View::Share {
            self.go(View::Share, cx);
        } else {
            self.retarget(cx);
        }
        self.away_since = None;
    }

    /// The one list of devices to send to: the rustyfiles way and Islet's, each device once (`rf_send`).
    pub(super) fn devices(&self) -> Vec<rf_send::Device> {
        let r: Vec<rf_send::RustyfilesPeer> = self.rf_peers.iter().map(|p| rf_send::RustyfilesPeer { id: &p.id, name: &p.name, os: &p.os, trusted: p.trusted }).collect();
        let i: Vec<rf_send::IsletPeer> = self.peers.iter().map(|p| rf_send::IsletPeer { id: &p.id, name: &p.name, phone: p.phone }).collect();
        rf_send::merge(&r, &i)
    }

    /// Sends the dropped files to a device of the one list, whichever way it takes them.
    pub(super) fn send_to_device(&mut self, d: rf_send::Device, cx: &mut Context<Self>) {
        match d.via {
            rf_send::Via::Islet(id) => {
                if let Some(peer) = self.peers.iter().find(|p| p.id == id).cloned() {
                    self.send_to(peer, cx);
                }
            }
            rf_send::Via::Rustyfiles(id) => {
                let Some(o) = self.outgoing.as_mut() else { return };
                if !o.picking() {
                    return;
                }
                // (folders go as they are: the rustyfiles way takes them)
                let paths: Vec<std::path::PathBuf> = o.files.iter().chain(o.folders.iter()).cloned().collect();
                o.to = Some(d.name.clone());
                match self.host.nearby_send(&id, &paths, cx) {
                    Ok(t) => self.rf_out = Some(t),
                    Err(e) => {
                        log::warn!("islet: cannot send to {}: {e}", d.name);
                        if let Some(o) = self.outgoing.as_mut() {
                            o.result = Some(rf_isletlan::SendResult::Failed);
                            o.ended_at = backdrop::now_ms();
                        }
                    }
                }
                self.retarget(cx);
            }
        }
    }

    /// Pairs with a device via the host's `rf-nearby` service (both show the code to confirm; then it is trusted).
    pub(super) fn pair_device(&mut self, id: String, cx: &mut Context<Self>) {
        self.host.nearby_pair(&id, cx);
    }

    /// What the host's `rf-nearby` service says: its devices, an offer, files coming in, a transfer's progress and end.
    fn on_send(&mut self, news: NearbyNews, cx: &mut Context<Self>) {
        use NearbyNews as N;
        use rf_isletlan::Event as E;
        match news {
            N::Peers => self.rf_peers = self.host.nearby_peers(cx),
            N::Offer(o) => {
                let id = o.transfer;
                self.on_lan(E::Offer(super::share::offer_of(&o)), cx);
                if let Some(i) = self.incoming.iter_mut().find(|i| i.offer.id == id) {
                    i.rf = Some(o);
                }
            }
            N::Receiving(o) => {
                let id = o.transfer;
                if !self.incoming.iter().any(|i| i.offer.id == id) {
                    // (a trusted device's: taken without a question, shown with its progress)
                    self.on_lan(E::Offer(super::share::offer_of(&o)), cx);
                }
                if let Some(i) = self.incoming.iter_mut().find(|i| i.offer.id == id) {
                    i.state = InState::Receiving { done: 0, total: o.total_bytes };
                    i.since = backdrop::now_ms();
                    i.rf = Some(o);
                }
            }
            N::Progress { transfer, done, total } if self.rf_out == Some(transfer) => {
                if let Some(o) = self.outgoing.as_mut() {
                    o.done = done;
                    o.total = total;
                }
            }
            N::Progress { transfer, done, total } => self.on_lan(E::Progress { id: transfer, done, total }, cx),
            N::Finished { transfer, result } if self.rf_out == Some(transfer) => {
                self.rf_out = None;
                if let Some(o) = self.outgoing.as_mut() {
                    o.result = Some(if result.ok {
                        rf_isletlan::SendResult::Delivered
                    } else if result.error.as_deref().is_some_and(|e| e.contains("declined")) {
                        rf_isletlan::SendResult::Declined
                    } else {
                        if !result.cancelled {
                            log::warn!("islet: a send ended: {}", self.host.nearby_why(&result));
                        }
                        rf_isletlan::SendResult::Failed
                    });
                    o.ended_at = backdrop::now_ms();
                }
            }
            N::Finished { transfer, result } if result.ok => self.on_lan(E::Received { id: transfer, paths: result.paths.iter().map(std::path::PathBuf::from).collect() }, cx),
            N::Finished { transfer, .. } => self.on_lan(E::Failed(transfer), cx),
        }
        self.retarget(cx);
        cx.notify();
    }

    /// Sends the dropped files to a device, from a thread (the progress comes back as events).
    pub(super) fn send_to(&mut self, peer: rf_isletlan::Peer, cx: &mut Context<Self>) {
        let (Some(lan), Some(o)) = (self.lan.clone(), self.outgoing.as_mut()) else { return };
        if !o.picking() {
            return;
        }
        o.to = Some(peer.name.clone());
        let mut files = o.files.clone();
        let folders = o.folders.clone();
        let cancel = o.cancel.clone();
        let tx = self.events.clone();
        std::thread::spawn(move || {
            // (each folder goes as a zip of it, made here and removed after the send)
            let temp = std::env::temp_dir().join(format!("rustyfiles-islet-send-{}", chrono::Utc::now().timestamp_millis()));
            if !folders.is_empty() {
                match super::share::zip_folders(&folders, &temp, &cancel) {
                    Ok(zips) => files.extend(zips),
                    Err(e) => {
                        log::warn!("islet: cannot zip the folders to send: {e}");
                        let _ = std::fs::remove_dir_all(&temp);
                        let _ = tx.unbounded_send(Event::SendDone(rf_isletlan::SendResult::Failed));
                        return;
                    }
                }
            }
            let mut last = Instant::now();
            let ptx = tx.clone();
            let r = lan.send(
                &peer,
                &files,
                &mut |done, total| {
                    if last.elapsed() >= Duration::from_millis(100) || done == total {
                        last = Instant::now();
                        let _ = ptx.unbounded_send(Event::SendProgress(done, total));
                    }
                },
                &cancel,
            );
            let _ = std::fs::remove_dir_all(&temp);
            let _ = tx.unbounded_send(Event::SendDone(r));
        });
        self.retarget(cx);
    }

    // ---- a phone without Islet (`phone.rs`)

    fn phone_words() -> super::phone::Words {
        super::phone::Words {
            title_receive: t!("Send to this PC").to_string(),
            title_send: t!("Files from this PC").to_string(),
            sub: format!("{} · {}", super::share::computer_name(), t!("same Wi-Fi, nothing goes through the internet")),
            pick: t!("Tap to choose photos, videos or files").to_string(),
            send_files: t!("Send files").to_string(),
            text_hint: t!("Or paste a text or a link to copy it on the PC").to_string(),
            send_text: t!("Send text").to_string(),
            sent: t!("Sent ✓").to_string(),
            text_sent: t!("Sent: it is in the PC's clipboard ✓").to_string(),
            failed: t!("Could not send. Check the Wi-Fi, or open the QR code again on the PC.").to_string(),
        }
    }

    fn open_phone_card(&mut self, server: std::io::Result<super::phone::Server>, send: bool, temp: Option<std::path::PathBuf>, cx: &mut Context<Self>) {
        let server = match server {
            Ok(s) => s,
            Err(e) => {
                log::warn!("islet: the phone page did not start: {e}");
                if let Some(t) = temp {
                    let _ = std::fs::remove_dir_all(t);
                }
                return;
            }
        };
        let url = server.url.clone();
        let Some(qr) = super::phone::qr(&url) else { return };
        // (a card already open keeps where it came from: a second QR does not make the X go back to the first)
        let from_share = std::mem::take(&mut self.phone_from_share) && self.outgoing.is_some();
        let back = match &self.phone {
            Some(p) if self.view == View::Phone => p.back,
            _ if from_share => (View::Share, self.tab),
            _ => phone_back(self.view, self.tab),
        };
        self.phone = Some(PhoneCard { _server: server, send, url, qr, got: Vec::new(), texts: 0, took: 0, temp, back });
        self.take_keyboard();
        self.go(View::Phone, cx);
    }

    /// The QR code of the page where a phone sends this PC files or a text.
    pub(super) fn phone_receive(&mut self, cx: &mut Context<Self>) {
        let Some(ip) = super::phone::lan_ip() else {
            self.show_notice(Notice::Link { wifi: true, name: t!("Not on a network").to_string(), up: false }, cx);
            return;
        };
        let save = rf_win::known::KnownFolder::Downloads.path().unwrap_or_else(std::env::temp_dir);
        let tx = self.events.clone();
        let server = super::phone::receive(&ip, save, Self::phone_words(), move |e| {
            let _ = tx.unbounded_send(Event::Phone(e));
        });
        self.open_phone_card(server, false, None, cx);
    }

    /// The QR code of the page that gives the dropped files (and folders, zipped first) to a phone.
    pub(super) fn phone_send(&mut self, cx: &mut Context<Self>) {
        // (the send card keeps its files: the QR card's X comes back to it)
        let Some(o) = self.outgoing.as_ref() else { return };
        let (files, folders, cancel) = (o.files.clone(), o.folders.clone(), o.cancel.clone());
        self.phone_from_share = true;
        if folders.is_empty() {
            self.phone_serve(files, None, cx);
            return;
        }
        let tx = self.events.clone();
        std::thread::spawn(move || {
            let temp = std::env::temp_dir().join(format!("rustyfiles-islet-phone-{}", chrono::Utc::now().timestamp_millis()));
            let r = super::share::zip_folders(&folders, &temp, &cancel).map(|zips| (files.into_iter().chain(zips).collect::<Vec<_>>(), temp.clone()));
            if let Err(e) = &r {
                log::warn!("islet: cannot zip the folders for the phone: {e}");
                let _ = std::fs::remove_dir_all(&temp);
            }
            let _ = tx.unbounded_send(Event::PhoneZipped(r.ok()));
        });
        let v = self.rest_view();
        self.go(v, cx);
    }

    fn phone_serve(&mut self, files: Vec<std::path::PathBuf>, temp: Option<std::path::PathBuf>, cx: &mut Context<Self>) {
        let Some(ip) = super::phone::lan_ip() else {
            if let Some(t) = temp {
                let _ = std::fs::remove_dir_all(t);
            }
            self.show_notice(Notice::Link { wifi: true, name: t!("Not on a network").to_string(), up: false }, cx);
            return;
        };
        let tx = self.events.clone();
        let server = super::phone::send(&ip, files, Self::phone_words(), move |e| {
            let _ = tx.unbounded_send(Event::Phone(e));
        });
        self.open_phone_card(server, true, temp, cx);
    }

    /// The card's X: back to the page it was opened from (or the island's Home), not down to the pill. An offer waiting comes first.
    pub(super) fn close_phone(&mut self, cx: &mut Context<Self>) {
        let back = self.phone.take().map(|p| p.back);
        // (back to the send card only while its files are still there)
        let back = match back {
            Some((View::Share, _)) if self.outgoing.is_none() => Some(phone_back(View::Rest, self.tab)),
            b => b,
        };
        match back {
            Some((view, tab)) if self.rest_view() == View::Rest => {
                self.tab = tab;
                self.go(view, cx);
            }
            _ => {
                let v = self.rest_view();
                self.go(v, cx);
            }
        }
    }

    /// Shows the files that came from the phone in rustyfiles.
    pub(super) fn show_phone_files(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.phone.as_ref().and_then(|c| c.got.last().cloned()) {
            self.host.reveal_file(p);
        }
        cx.notify();
    }

    /// Opens a received file with its program.
    pub(super) fn open_file(&mut self, p: std::path::PathBuf, cx: &mut Context<Self>) {
        cx.open_with_system(&p);
    }

    /// Stops a send (or closes the list).
    pub(super) fn cancel_share(&mut self, cx: &mut Context<Self>) {
        if let Some(o) = self.outgoing.take() {
            o.cancel.store(true, Ordering::SeqCst);
        }
        if let Some(t) = self.rf_out.take() {
            self.host.nearby_cancel(t, cx);
        }
        let v = self.rest_view();
        self.go(v, cx);
    }

    /// The answer to the offer shown. A text that is taken is copied.
    pub(super) fn answer_offer(&mut self, accept: bool, cx: &mut Context<Self>) {
        let Some(first) = self.incoming.first_mut() else { return };
        if first.state != InState::Asking {
            return;
        }
        match &first.rf {
            Some(o) => self.host.nearby_answer(o, accept, cx),
            None => {
                if let Some(lan) = &self.lan {
                    lan.answer(first.offer.id, accept);
                }
            }
        }
        if !accept {
            self.incoming.remove(0);
            let v = self.rest_view();
            self.go(v, cx);
            return;
        }
        first.since = backdrop::now_ms();
        first.state = match &first.offer.text {
            Some(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                InState::Done(Vec::new())
            }
            None => InState::Receiving { done: 0, total: first.offer.total },
        };
        self.retarget(cx);
    }

    /// Shows what was received in rustyfiles (the first file selected), and closes the card.
    pub(super) fn show_received(&mut self, cx: &mut Context<Self>) {
        if let Some(Incoming { state: InState::Done(paths), .. }) = self.incoming.first()
            && let Some(p) = paths.first().cloned()
        {
            self.host.reveal_file(p);
        }
        self.next_incoming(cx);
    }

    /// The card of the offer shown goes; the next one (or the pill) shows.
    pub(super) fn next_incoming(&mut self, cx: &mut Context<Self>) {
        if let Some(first) = self.incoming.first()
            && first.state == InState::Asking
        {
            return;
        }
        if !self.incoming.is_empty() {
            self.incoming.remove(0);
        }
        if self.view == View::Offer || self.incoming.is_empty() {
            let v = if self.view == View::Offer { self.rest_view() } else { self.view };
            if v != self.view {
                self.go(v, cx);
            } else {
                self.retarget(cx);
            }
        }
    }

    fn on_lan(&mut self, e: rf_isletlan::Event, cx: &mut Context<Self>) {
        use rf_isletlan::Event as E;
        let now = backdrop::now_ms();
        let set = |me: &mut Self, id: u64, state: InState| {
            if let Some(i) = me.incoming.iter_mut().find(|i| i.offer.id == id) {
                // (a text was answered here already)
                if !matches!(i.state, InState::Done(_)) || matches!(state, InState::Done(_)) && i.offer.text.is_none() {
                    i.state = state;
                    i.since = now;
                }
            }
        };
        match e {
            E::Peers(p) => self.peers = p,
            E::Offer(o) => {
                self.incoming.push(Incoming { offer: o, rf: None, state: InState::Asking, since: now });
                chime();
                if self.incoming.len() == 1 && !self.hidden && !matches!(self.view, View::Notice) && !self.outgoing.as_ref().is_some_and(|o| o.sending()) {
                    self.outgoing = None;
                    self.go(View::Offer, cx);
                }
            }
            E::Expired(id) => set(self, id, InState::Expired),
            E::Progress { id, done, total } => {
                if let Some(i) = self.incoming.iter_mut().find(|i| i.offer.id == id)
                    && matches!(i.state, InState::Receiving { .. })
                {
                    i.state = InState::Receiving { done, total };
                }
            }
            E::Received { id, paths } => set(self, id, InState::Done(paths)),
            E::Failed(id) => set(self, id, InState::Failed),
        }
        self.retarget(cx);
    }

    /// Looks at one battery: the low-battery card once when it goes down to 15 % (Settings › Islet › Battery).
    fn check_battery(&mut self, key: &str, name: Option<String>, percent: Option<u8>, charging: bool, cx: &mut Context<Self>) {
        let told = self.low_told.get(key).copied().unwrap_or(false);
        let (show, told) = clock::low_battery(percent, charging, told);
        self.low_told.insert(key.to_string(), told);
        if show && self.s.low_battery && !self.hidden && !self.notice.as_ref().is_some_and(Notice::rings) {
            self.show_notice(Notice::LowBattery(name, percent.unwrap_or(0)), cx);
        }
    }

    fn sync_battery_pace(&mut self) {
        if let Some(bt) = &mut self.bt_sub {
            let panel = self.s.device_batteries && matches!(self.view, View::Clock | View::Big) && self.tab == Tab::Batteries;
            bt.set_pace(if panel { bluetooth::Pace::Panel } else { bluetooth::Pace::Background });
        }
    }

    fn start_batteries(&mut self) {
        let tx = self.events.clone();
        self.power_sub = Some(power::subscribe(move |b| {
            let _ = tx.unbounded_send(Event::Power(b));
        }));
        // (Bluetooth is followed for the devices' batteries, and for the notices of devices coming and going)
        let want_bt = self.s.device_batteries || self.s.notifications || self.s.flash_battery
            || self.rest_entries.iter().any(|e| e.on && e.id == "battery");
        if want_bt && self.bt_sub.is_none() {
            let tx = self.events.clone();
            // The island lives all day. Connection events still wake the watcher immediately.
            self.bt_sub = Some(bluetooth::follow(bluetooth::Pace::Background, move |b| {
                let _ = tx.unbounded_send(Event::Bluetooth(b.clone()));
            }));
        } else if !want_bt {
            self.bt_sub = None;
            self.bt_edges = Default::default();
        }
        if !want_bt {
            self.bt_batteries.clear();
        }
        self.sync_battery_pace();
        if self.s.notifications && self.net_sub.is_none() {
            let tx = self.events.clone();
            self.net_sub = Some(rf_win::sysstatus::network::subscribe(move |n| {
                let name = match &n.link {
                    rf_win::sysstatus::network::Link::WiFi { name, .. } => Some(name.clone()),
                    _ => None,
                };
                let _ = tx.unbounded_send(Event::Network(name));
            }));
        } else if !self.s.notifications {
            self.net_sub = None;
            self.wifi_edges = Default::default();
        }
    }

    /// The Home tab's refresh button: the weather is asked for again now.
    pub(super) fn refresh_weather(&mut self, cx: &mut Context<Self>) {
        if self.weather_busy {
            return;
        }
        let (city, location) = self.weather_args.clone();
        // (a place no follow can have: the next follow starts a new task)
        self.weather_src = ("\u{0}".to_string(), false);
        let (old, more, here) = (self.weather, self.weather_more.clone(), self.weather_here);
        self.follow_weather(city, location, cx);
        // (what was shown stays until the new answer comes)
        if self.weather_busy {
            (self.weather, self.weather_more, self.weather_here) = (old, more, here);
        }
        cx.notify();
    }

    /// The Home tab's city: weather settings.
    pub(super) fn open_weather_settings(&mut self, cx: &mut Context<Self>) {
        if self.view != View::Rest {
            let v = self.rest_view();
            self.go(v, cx);
        }
        rf_win::look::win::allow_any_foreground();
        let host = self.host.clone();
        cx.defer(move |_| host.open_weather_settings());
    }

    /// The gear on the big island: Islet settings.
    pub(super) fn open_settings(&mut self, cx: &mut Context<Self>) {
        if self.view != View::Rest {
            let v = self.rest_view();
            self.go(v, cx);
        }
        rf_win::look::win::allow_any_foreground();
        let host = self.host.clone();
        cx.defer(move |_| host.open_settings());
    }

    /// The Home tab's play button: the session's play / pause, or with none the Play key (Windows gives it to the program that played
    /// last, which goes on with its song).
    pub(super) fn home_play(&mut self) {
        if self.snap.session.is_some() {
            self.transport(Transport::PlayPause);
        } else {
            rf_win::dock::triggers::media_play_pause();
        }
    }

    /// Starts a Home tab shortcut.
    pub(super) fn launch_app(&mut self, path: String) {
        rf_win::look::win::allow_any_foreground();
        std::thread::spawn(move || {
            if let Err(e) = rf_win::shell::open(std::path::Path::new(&path)) {
                log::warn!("islet: could not start {path}: {e:#}");
            }
        });
    }

    /// Loads the icons of the Home tab's shortcuts not loaded yet (on a worker thread).
    pub(super) fn want_app_icons(&mut self, cx: &mut Context<Self>) {
        let want: Vec<String> = self.s.home_apps.iter().filter(|p| !self.app_icons.contains_key(*p)).cloned().collect();
        if want.is_empty() {
            return;
        }
        for p in &want {
            self.app_icons.insert(p.clone(), None);
        }
        let px = (44.0 * self.k * self.dev).round().max(16.0) as u32;
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_executor()
                .spawn(async move {
                    want.into_iter()
                        .map(|p| {
                            let bgra = crate::ui::icons::load_bgra(&[rf_win::dock::IconSource::File(std::path::PathBuf::from(&p))], px);
                            (p, bgra)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |me, cx| {
                for (p, bgra) in got {
                    me.app_icons.insert(p, bgra.and_then(crate::ui::icons::to_image));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Follows the weather of the city set for the Dock (Settings › Dock), or of the PC's position when that is on there, every 30
    /// minutes (sooner after a failure). A change of the place starts a new task; the old one ends at its next turn.
    fn follow_weather(&mut self, city: String, location: bool, cx: &mut Context<Self>) {
        // no city set on the Dock page: where the computer is
        self.weather_args = (city.clone(), location);
        let location = location || city.trim().is_empty();
        let shown = self.s.home_weather || self.rest_entries.iter().any(|e| e.on && e.id == "weather");
        let want = shown && (!city.trim().is_empty() || location);
        let src = (city.trim().to_string(), location && shown);
        if want && src == self.weather_src && self.weather_gen != 0 {
            return;
        }
        self.weather_gen += 1;
        self.weather_src = src;
        self.weather = None;
        self.weather_more = None;
        self.weather_busy = want;
        if !want {
            self.retarget(cx);
            return;
        }
        let generation = self.weather_gen;
        cx.spawn(async move |this, cx| {
            let mut feed = rf_win::weather_location::LocatedWeather::new(&city, location);
            loop {
                if !matches!(this.update(cx, |me, _| me.weather_gen == generation), Ok(true)) {
                    break;
                }
                let (back, outcome) = cx
                    .background_executor()
                    .spawn(async move {
                        let o = feed.poll();
                        let more = feed.details();
                        let here = feed.by_position();
                        (feed, (o, more, here))
                    })
                    .await;
                let (outcome, more, here) = outcome;
                feed = back;
                let alive = this.update(cx, |me, cx| {
                    if me.weather_gen != generation {
                        return false;
                    }
                    me.weather_busy = false;
                    if let Some(o) = outcome.observation() {
                        me.weather = Some(o);
                        me.weather_more = more;
                        me.weather_here = here;
                        me.retarget(cx);
                        cx.notify();
                    }
                    true
                });
                if !matches!(alive, Ok(true)) {
                    break;
                }
                let wait = if matches!(outcome, Outcome::Weather(_)) { 30 * 60 } else { 5 * 60 };
                cx.background_executor().timer(Duration::from_secs(wait)).await;
            }
        })
        .detach();
    }

    // ---- music

    fn start_music(&mut self) {
        if self.media.is_some() {
            return;
        }
        let tx = self.events.clone();
        self.media = Some(media::subscribe(move |snap| {
            let _ = tx.unbounded_send(Event::Media(snap.clone()));
        }));
        self.sync_audio();
    }

    /// The sound is followed while the music, the volume alerts or the wheel need it.
    fn sync_audio(&mut self) {
        let want = self.s.music || self.s.flash_volume || self.s.scroll_adjust;
        if want && self.audio_sub.is_none() {
            let tx = self.events.clone();
            self.audio_sub = Some(audio::subscribe(move |a| {
                let _ = tx.unbounded_send(Event::Audio(a.clone()));
            }));
        } else if !want {
            self.audio_sub = None;
        }
    }

    /// The volume keys follow the switch (the hook is up only while it is on) and whether the island is on the screen.
    fn sync_volume_keys(&mut self) {
        self.vol_shared.enabled.store(self.s.flash_volume, Ordering::Relaxed);
        self.vol_shared.shown.store(!self.hidden && !self.tucked, Ordering::Relaxed);
        log::info!("islet: volume keys: switch {}, island shown {}, sound device {}", self.s.flash_volume, !self.hidden && !self.tucked, self.audio.available);
        if self.s.flash_volume && self.vol_keys.is_none() {
            let tx = self.events.clone();
            self.vol_keys = rf_win::volkeys::start(self.vol_shared.clone(), move |k| {
                let _ = tx.unbounded_send(Event::VolumeKey(k));
            });
            if self.vol_keys.is_none() {
                log::warn!("islet: the volume keys could not be taken");
            }
        } else if !self.s.flash_volume && !self.vol_shared.held.load(Ordering::Acquire) {
            self.vol_keys = None;
        }
    }

    /// A volume key or a turn of the wheel: the sound is changed off the interface thread, then the result comes back as `Event::Volume`.
    pub(super) fn adjust_volume(&mut self, key: rf_win::volkeys::Key, cx: &mut Context<Self>) {
        let (ctl, tx) = (self.vol_ctl.clone(), self.events.clone());
        cx.background_executor()
            .spawn(async move {
                let level = ctl.lock().unwrap_or_else(|p| p.into_inner()).apply(key, Instant::now(), &mut rf_win::shellhost::appcmd::SystemOutputs);
                if let Some(l) = level {
                    let _ = tx.unbounded_send(Event::Volume(l));
                }
            })
            .detach();
    }

    /// The displays' brightness is followed while the wheel can change it.
    fn sync_screens(&mut self) {
        use rf_win::sysstatus::hyperwatch;
        if self.has_panel && self.s.flash_brightness && self.panel_watch.is_none() {
            let tx = self.events.clone();
            self.panel_watch = Some(hyperwatch::start(move |signal| {
                if let hyperwatch::Signal::PanelBrightness(v) = signal {
                    let _ = tx.unbounded_send(Event::Panel(v));
                }
            }));
        } else if !self.s.flash_brightness {
            self.panel_watch = None;
            self.panel_level = None;
        }
        if self.s.scroll_adjust && self.screens.is_none() {
            self.screen_snaps = Default::default();
            let snaps = self.screen_snaps.clone();
            self.screens = Some(brightness::open_all(move |all| {
                *snaps.lock().unwrap_or_else(|p| p.into_inner()) = all.to_vec();
            }));
        } else if !self.s.scroll_adjust {
            self.screens = None;
        }
    }

    /// A turn of the wheel over the resting island: the volume, or with Ctrl the brightness of the display the island is on.
    pub(super) fn wheel_island(&mut self, e: &ScrollEvent, cx: &mut Context<Self>) {
        if self.view != View::Rest || !self.s.scroll_adjust || self.hidden || self.tucked {
            return;
        }
        let lines = match e.delta {
            ScrollDelta::Lines(p) => p.y,
            ScrollDelta::Pixels(p) => f32::from(p.y) / 16.0,
        };
        let notches = rf_win::appvolume::take_notches(&mut self.wheel_rest, rf_win::appvolume::notches_of_lines(lines, rf_win::appvolume::wheel_lines()));
        if notches == 0 {
            return;
        }
        if e.modifiers.control {
            self.adjust_brightness(notches, cx);
        } else {
            let key = if notches > 0 { rf_win::volkeys::Key::Up } else { rf_win::volkeys::Key::Down };
            for _ in 0..notches.abs() {
                self.adjust_volume(key, cx);
            }
        }
        cx.stop_propagation();
    }

    fn adjust_brightness(&mut self, notches: i32, cx: &mut Context<Self>) {
        let index = self.screens.as_ref().and_then(|s| s.index_of(self.mon.handle));
        let snap = index.and_then(|i| self.screen_snaps.lock().unwrap_or_else(|p| p.into_inner()).get(i).copied()).filter(|s| s.available);
        let flash = match (index, snap) {
            (Some(i), Some(s)) => {
                let value = brightness::brightness_step(s.value, s.min, s.max, notches);
                if let Some(screens) = &self.screens {
                    screens.set(i, value);
                }
                // (the next notch steps from the level just asked for, not from the old reading)
                if let Some(slot) = self.screen_snaps.lock().unwrap_or_else(|p| p.into_inner()).get_mut(i) {
                    slot.value = value;
                }
                super::flash::Flash::Brightness { percent: (BrightnessSnapshot { value, ..s }.fraction() * 100.0).round() as u8 }
            }
            _ => super::flash::Flash::BrightnessUnsupported,
        };
        if !super::flash::wheel_alert(self.s.flash_brightness, &flash) {
            return;
        }
        self.flash.push(flash, backdrop::now_ms());
        self.retarget(cx);
        cx.notify();
    }

    /// The quick alert to draw now, if any.
    pub(super) fn flash_now(&self, now: u64) -> Option<&super::flash::Flash> {
        super::flash::shown(self.flash.active(now), self.view == View::Rest, self.hidden || self.tucked, self.notice.is_some())
    }

    fn stop_music(&mut self) {
        self.media = None;
        self.sync_audio();
        self.snap = MediaSnapshot::default();
        self.music_pause = acts::MusicPause::default();
        self.art = None;
        self.lyrics_key = None;
        self.lyrics.clear();
        self.lyrics_loading = false;
    }

    fn on_event(&mut self, e: Event, cx: &mut Context<Self>) {
        match e {
            Event::Lan(e) => self.on_lan(e, cx),
            Event::Send(n) => self.on_send(n, cx),
            Event::QuickPaste(e) => self.on_quick_paste(e, cx),
            Event::SendProgress(done, total) => {
                if let Some(o) = self.outgoing.as_mut() {
                    o.done = done;
                    o.total = total;
                }
            }
            Event::Phone(e) => {
                if let Some(c) = self.phone.as_mut() {
                    match e {
                        super::phone::PhoneEvent::Got(p) => c.got.push(p),
                        super::phone::PhoneEvent::Text(t) => {
                            c.texts += 1;
                            cx.write_to_clipboard(ClipboardItem::new_string(t));
                        }
                        super::phone::PhoneEvent::Took(_) => c.took += 1,
                    }
                }
            }
            Event::PhoneZipped(r) => match r {
                Some((files, temp)) => self.phone_serve(files, Some(temp), cx),
                None => {}
            },
            Event::SendDone(r) => {
                if let Some(o) = self.outgoing.as_mut()
                    && o.to.is_some()
                {
                    o.result = Some(r);
                    o.ended_at = backdrop::now_ms();
                }
            }
            Event::Audio(a) => {
                self.vol_shared.has_device.store(a.available, Ordering::Relaxed);
                self.audio = a;
                // Only the player shows the output device. Volume alerts arrive separately.
                if self.view != View::Player {
                    return;
                }
            }
            Event::VolumeKey(k) => {
                log::info!("islet: volume key {k:?}");
                self.adjust_volume(k, cx)
            }
            Event::PanelAvailable => {
                self.has_panel = true;
                self.sync_screens();
            }
            Event::Panel(v) => {
                if self.screens.as_ref().is_some_and(brightness::Screens::has_lcd)
                    && let Some(panel) = self.screen_snaps.lock().unwrap_or_else(|p| p.into_inner()).first_mut()
                {
                    panel.value = v.min(100);
                }
                if self.s.flash_brightness && panel_changed(&mut self.panel_level, v) {
                    self.flash.push(super::flash::Flash::Brightness { percent: v.min(100) as u8 }, backdrop::now_ms());
                    self.retarget(cx);
                    cx.notify();
                }
            }
            Event::Volume(level) => {
                log::info!("islet: volume {}%{}", audio::percent(level.volume), if level.muted { " (muted)" } else { "" });
                let flash = super::flash::Flash::Volume { percent: audio::percent(level.volume), muted: level.muted };
                if !super::flash::wheel_alert(self.s.flash_volume, &flash) {
                    return;
                }
                self.flash.push(flash, backdrop::now_ms());
                self.retarget(cx);
                cx.notify();
            }
            Event::Power(b) => {
                if self.s.flash_battery
                    && let Some(f) = super::flash::charger_edge(Some(&self.battery), &b)
                {
                    self.flash.push(f, backdrop::now_ms());
                    self.retarget(cx);
                    cx.notify();
                }
                self.battery = b;
                if b.present {
                    self.check_battery("", None, b.percent, b.charging || b.on_ac, cx);
                }
            }
            Event::Network(name) => {
                self.wifi_edges.observe(name, backdrop::now_ms());
                // check_links displays the notice once the connection has settled.
                return;
            }
            Event::Bluetooth(b) => {
                self.bt_edges.observe(b.connected.iter().cloned(), backdrop::now_ms());
                self.bt_batteries = b.devices.iter().filter(|d| d.connected).filter_map(|d| d.battery.map(|p| (d.name.clone(), p))).collect();
                if self.s.device_batteries {
                    for (name, p) in self.bt_batteries.clone() {
                        self.check_battery(&format!("bt:{name}"), Some(name.clone()), Some(p), false, cx);
                    }
                }
            }
            Event::Media(snap) => {
                let art_id = snap.session.as_ref().and_then(|s| s.artwork.as_ref()).map(|a| a.id);
                if art_id != self.art.as_ref().map(|(id, ..)| *id) {
                    self.art = snap.session.as_ref().and_then(|s| s.artwork.as_deref()).and_then(|a| art_image(a).map(|(img, c)| (a.id, img, c)));
                }
                let key = |s: &MediaSnapshot| s.session.as_ref().map(|m| (m.title.clone(), m.artist.clone()));
                if key(&snap) != key(&self.snap) {
                    self.track_since = backdrop::now_ms();
                }
                self.music_pause.observe(snap.session.as_ref().is_some_and(|s| !s.playing), backdrop::now_ms());
                self.snap = snap;
                self.want_lyrics(cx);
                self.refresh_music_view(cx);
            }
        }
        cx.notify();
    }

    fn refresh_music_view(&mut self, cx: &mut Context<Self>) {
        match self.view {
            // Keep the user's current tab open when only the player goes away.
            View::Big if !self.has_music() => self.go(View::Clock, cx),
            View::Player if !self.has_music() => self.go(View::Rest, cx),
            _ => self.retarget(cx),
        }
    }

    /// Fetches the lyrics of the song playing when it changed (and they are wanted).
    fn want_lyrics(&mut self, cx: &mut Context<Self>) {
        let key = self.snap.session.as_ref().map(|m| (m.title.trim().to_string(), m.artist.trim().to_string()));
        if !self.s.lyrics || key.is_none() || key == self.lyrics_key {
            if !self.s.lyrics {
                self.lyrics_key = None;
                self.lyrics.clear();
                self.lyrics_loading = false;
            }
            return;
        }
        self.lyrics_key = key.clone();
        self.lyrics.clear();
        self.lyrics_loading = true;
        let Some((title, artist)) = key else { return };
        let duration = self.snap.timeline.map_or(0, |t| t.duration_ms);
        cx.spawn(async move |this, cx| {
            let (t, a) = (title.clone(), artist.clone());
            let lines = cx.background_executor().spawn(async move { lyrics::fetch(&t, &a, duration) }).await;
            let _ = this.update(cx, |me, cx| {
                if me.lyrics_key.as_ref() == Some(&(title, artist)) {
                    log::info!("islet: lyrics: {} lines", lines.len());
                    me.lyrics = lines;
                    me.lyrics_loading = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // ---- the timers

    /// Every quarter second: the clock's text, a full-screen program in front, and an open card closing when the pointer has left it.
    fn housekeeping(&mut self, cx: &mut Context<Self>) {
        let now = backdrop::now_ms();
        // A lost mouse-leave (for example during capture) must not leave a pill raised.
        if self.hover_target.is_some() {
            self.check_hover(cx);
        }
        if self.music_pause.expire(now) {
            self.refresh_music_view(cx);
            // A music bubble can disappear without changing the main island's size.
            cx.notify();
        }
        if self.flash.expire(now) {
            cx.notify();
        }
        // (a quick alert that ran out gives the pill its size back)
        if self.view == View::Rest {
            self.retarget(cx);
        }
        for b in &self.bubbles {
            if b.placed.is_some_and(|(_, shown)| shown) {
                b.view.update(cx, |_, cx| cx.notify());
            }
        }
        if self.timer.rang(now) {
            self.timer = Timer::default();
            self.show_notice(Notice::TimerDone, cx);
        }
        self.check_alarms(cx);
        self.check_reminders(cx);
        self.check_links(now, cx);
        self.check_downloads(cx);
        self.check_recording(now, cx);
        match &self.notice {
            // the timer's notice chimes every 2 s for a minute, until it is clicked
            Some(n) if n.rings() => {
                let since = now.saturating_sub(self.notice_since);
                if since < 60_000 && since % 2000 < 250 {
                    chime();
                }
            }
            Some(Notice::LowBattery(..)) if now.saturating_sub(self.notice_since) > 8000 && self.view == View::Notice => self.dismiss_notice(cx),
            Some(Notice::Link { .. }) if now.saturating_sub(self.notice_since) > 3000 && self.view == View::Notice => self.dismiss_notice(cx),
            Some(Notice::Download { .. } | Notice::Tool { .. }) if now.saturating_sub(self.notice_since) > 7000 && self.view == View::Notice && !self.pointer_on_island(now) => self.dismiss_notice(cx),
            Some(Notice::Shot(_) | Notice::Recorded(_)) if now.saturating_sub(self.notice_since) > 12000 && self.view == View::Notice && !self.pointer_on_island(now) => self.dismiss_notice(cx),
            _ => {}
        }
        self.watch_clipboard(now, cx);
        if self.copied_at != 0 && now.saturating_sub(self.copied_at) < 1600 && self.view == View::Rest {
            cx.notify();
        }
        // files: a drag that left without a drop, a send that ended, an offer's card that has had its time
        if self.view == View::Share
            && let Some(o) = &self.outgoing
        {
            // (a drag held still sends no moves: it has left when the pointer is off the island too)
            let drag_left = !o.has_any() && !o.only_folders && o.to.is_none() && now.saturating_sub(self.drag_at) > 600 && !self.pointer_on_island(now);
            let ended = o.result.is_some() && now.saturating_sub(o.ended_at) > 3500;
            let folders = o.only_folders && now.saturating_sub(self.drag_at) > 3000;
            if drag_left || ended || folders {
                self.outgoing = None;
                let v = self.rest_view();
                self.go(v, cx);
            }
        }
        if let Some(first) = self.incoming.first()
            && first.linger_ms().is_some_and(|l| now.saturating_sub(first.since) > l)
        {
            self.next_incoming(cx);
        }
        if !self.hidden && !self.incoming.is_empty() && self.view == View::Rest && self.press.is_none() {
            self.go(View::Offer, cx);
        }
        if self.sharing_moves() {
            cx.notify();
        }
        // the running timer and stopwatch on the pill
        if matches!(self.view, View::Rest | View::ClockMini) && (self.timer.running() || self.stopwatch.running()) {
            cx.notify();
        }
        // The fixed format has no seconds. Keep the system format live for
        // users with a custom clock, but format at most once per second.
        let stamp = clock_stamp(self.s.clock_24h, rf_win::dock::clock::local_time());
        if self.clock_stamp != stamp {
            self.clock_stamp = stamp;
            let lines = clock_lines(self.s.clock_24h);
            if lines.time != self.time || lines.date != self.date {
                self.time = lines.time;
                self.date = lines.date;
                cx.notify();
            }
        }
        self.check_visibility(cx);
        // Keep the hook until it has swallowed the release of a key it took before the switch went off.
        if !self.s.flash_volume && self.vol_keys.is_some() && !self.vol_shared.held.load(Ordering::Acquire) {
            self.vol_keys = None;
        }
        let share_holds = match self.view {
            View::Offer | View::Phone => true,
            View::Clock | View::Big => self.editing.is_some(),
            View::Share => self.outgoing.as_ref().is_none_or(|o| o.to.is_some() || o.files.is_empty()),
            _ => false,
        };
        if !matches!(self.view, View::Rest | View::Notice) && !share_holds && self.press.is_none() && self.seeking.is_none() && !self.devices_open {
            let on = self.pointer_on_island(now);
            let wait = if self.view == View::Clock { 2500 } else { 5000 };
            match (on, self.away_since) {
                (true, _) => self.away_since = None,
                (false, None) => self.away_since = Some(now),
                (false, Some(t)) if now.saturating_sub(t) >= wait => self.go(View::Rest, cx),
                _ => {}
            }
        }
    }

    /// Settings › Islet › "Show in screenshots and recordings": off keeps the island and its bubbles out of the picture.
    fn apply_capture(&self, cx: &mut Context<Self>) {
        // (while it records the island is never in the video)
        let exclude = !self.s.in_capture || self.rec.is_some() || self.rec_count.is_some();
        let all: Vec<isize> = std::iter::once(self.hwnd).chain(self.bubbles.iter().map(|b| b.hwnd)).collect();
        cx.foreground_executor()
            .spawn(async move {
                for h in all {
                    if !rf_win::window::exclude_from_capture(h, exclude) && exclude {
                        log::warn!("islet: Windows did not keep the island out of captures");
                    }
                }
            })
            .detach();
    }

    // Window inspection can involve other processes. Never hold up rendering
    // or the alarm/clipboard timer, and allow only one query in flight.
    fn check_visibility(&mut self, cx: &mut Context<Self>) {
        if self.visibility_pending {
            return;
        }
        self.visibility_pending = true;
        let monitor = self.mon.rect;
        cx.spawn(async move |this, cx| {
            let (full, fg) = cx.background_executor().spawn(async move {
                rf_win::dock::fullscreen::monitor_status(monitor)
            }).await;
            let _ = this.update(cx, |me, cx| {
                me.visibility_pending = false;
                if me.mon.rect == monitor {
                    me.apply_visibility(full, fg, cx);
                }
            });
        }).detach();
    }

    fn apply_visibility(&mut self, full: bool, fg: Option<rf_win::dock::fullscreen::Foreground>, cx: &mut Context<Self>) {
        let tucked = !full && self.tucks(backdrop::now_ms(), fg);
        if full != self.hidden || tucked != self.tucked {
            let was_out = !self.hidden && !self.tucked;
            self.hidden = full;
            self.tucked = tucked;
            self.sync_volume_keys();
            let out = !full && !tucked;
            if out != was_out {
                island::set_visible(self.hwnd, out);
            }
            if full && self.view != View::Rest {
                self.go(View::Rest, cx);
            }
            cx.notify();
        }
    }

    /// Whether the resting island makes room for the window in front now (`room.rs`).
    fn tucks(&mut self, now: u64, fg: Option<rf_win::dock::fullscreen::Foreground>) -> bool {
        if !self.s.yield_to_windows || self.view != View::Rest || self.press.is_some() {
            self.room.reset();
            return false;
        }
        let r = |b: Rect| [b.left, b.top, b.right, b.bottom];
        // (the island's own windows and the desktop make no one tuck; while one of ours is in front nothing changes)
        if fg.as_ref().is_some_and(|f| f.own) {
            return self.tucked;
        }
        let look = super::room::Look {
            now,
            monitor: r(self.mon.rect),
            pill: r(self.island_on_screen(now)),
            pointer: rf_win::dock::zoomwatch::pointer().map(|(x, y, _)| (x, y)),
            front: fg.filter(|f| !f.shell).map(|f| r(f.rect)),
            tucked: self.tucked,
        };
        self.room.step(look)
    }

    /// A card opened by a click takes the keyboard (Esc closes it); the window that had it gets it back when the island rests.
    fn take_keyboard(&mut self) {
        if self.front_before == 0 {
            self.front_before = rf_win::window::foreground();
            rf_win::window::bring_to_front_quietly(self.hwnd);
        }
    }

    fn give_keyboard_back(&mut self) {
        if self.front_before != 0 && self.front_before != self.hwnd && rf_win::window::is_foreground(self.hwnd) {
            rf_win::dock::panel::give_back(self.front_before);
        }
        self.front_before = 0;
    }

    /// Esc on an open card: the note being written is kept and closed, else the island goes back to its pill.
    pub(super) fn escape(&mut self, cx: &mut Context<Self>) {
        if self.editing.is_some() {
            self.close_note(cx);
            return;
        }
        if self.view != View::Rest {
            let v = self.rest_view();
            self.go(v, cx);
        }
    }

    /// Where the user left the island (a share of the monitor's width from its middle), kept across starts.
    fn save_place(&self) {
        let w = self.mon.rect.width().max(1) as f32;
        let Some(f) = crate::storage::app_dir().map(|d| d.join("islet-state.json")) else { return };
        let json = serde_json::json!({ "offset": self.offset as f32 / w, "monitor": self.kept_mon });
        if let Err(e) = std::fs::write(&f, json.to_string()) {
            log::warn!("islet: cannot keep the island's place: {e}");
        }
    }

    /// The place kept by [`save_place`], on this monitor.
    fn restore_place(&mut self) {
        let Some(json) = crate::storage::app_dir().and_then(|d| std::fs::read_to_string(d.join("islet-state.json")).ok()) else { return };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) else { return };
        // the monitor it was dragged to, when it is still there (and the setting does not put the island on the pointer's monitor)
        if let Some(name) = v.get("monitor").and_then(|m| m.as_str())
            && self.s.screen == IsletScreen::Primary
            && let Some(d) = rf_win::dock::monitors::displays().into_iter().find(|d| d.name == name)
        {
            self.kept_mon = Some(name.to_string());
            self.mon = d.info;
            self.dev = d.info.scale();
        }
        let Some(share) = v.get("offset").and_then(|o| o.as_f64()) else { return };
        self.offset = self.clamp_place((share as f32 * self.mon.rect.width() as f32).round() as i32);
    }

    /// The pinned clips and the notes, from disk.
    fn restore_clips(&mut self) {
        if let Some(json) = clips::file().and_then(|f| std::fs::read_to_string(f).ok()) {
            self.clips.restore(&json);
        }
    }

    /// A progress bar of files moves on the island.
    fn sharing_moves(&self) -> bool {
        (self.view == View::Share && self.outgoing.as_ref().is_some_and(|o| o.sending())) || (self.view == View::Offer && self.incoming.first().is_some_and(|i| matches!(i.state, InState::Receiving { .. })))
    }

    /// The settings were read again.
    fn apply(&mut self, s: IsletSettings, city: String, location: bool, cx: &mut Context<Self>) {
        if (self.s.record_area, self.s.record_fps, self.s.record_cursor, self.s.record_cursor_highlight, self.s.record_microphone, self.s.record_system_audio)
            != (s.record_area, s.record_fps, s.record_cursor, s.record_cursor_highlight, s.record_microphone, s.record_system_audio)
        {
            self.rec_cfg = RecCfg {
                screen: s.record_area == super::settings::RecordArea::Screen,
                fps: if s.record_fps >= 45 { 60 } else { 30 },
                cursor: s.record_cursor,
                highlight: s.record_cursor_highlight,
                mic: s.record_microphone,
                system: s.record_system_audio,
            };
        }
        let music_was = self.s.music;
        let lyrics_were = self.s.lyrics;
        self.k = shape::factor(s.scale);
        if let Some(mon) = monitor_for(s.screen, self.kept_mon.as_deref()) {
            if mon != self.mon {
                self.mon = mon;
                self.dev = mon.scale();
                self.offset = 0;
                (self.slide_from, self.slide_to, self.slide_now) = (0, 0, 0);
            }
        }
        self.glass.borrow_mut().sync(!s.light, self.dev, backdrop::now_ms());
        // the Dock's "Solid background", as the Dock's islands follow it (`dock::host::apply_opaque`)
        let plain = crate::glass::plain();
        self.glass.borrow_mut().set_plain(plain);
        for b in &mut self.bubbles {
            b.glass.borrow_mut().set_plain(plain);
            let v = b.view.downgrade();
            cx.spawn(async move |_, cx| {
                let _ = v.update(cx, |_, cx| cx.notify());
            })
            .detach();
            b.glass.borrow_mut().sync(!s.light, self.dev, backdrop::now_ms());
            b.placed = b.placed.map(|(r, shown)| (Rect::from_xywh(r.left, r.top, 0, 0), shown));
        }
        let capture_was = self.s.in_capture;
        self.dl_on.store(s.downloads, Ordering::Relaxed);
        self.rest_entries = s.rest_list();
        self.s = s;
        self.sync_audio();
        self.sync_volume_keys();
        self.sync_screens();
        if capture_was != self.s.in_capture {
            self.apply_capture(cx);
        }
        if !self.s.yield_to_windows && self.tucked {
            self.tucked = false;
            self.sync_volume_keys();
            if !self.hidden {
                island::set_visible(self.hwnd, true);
            }
        }
        match (music_was, self.s.music) {
            (false, true) => self.start_music(),
            (true, false) => self.stop_music(),
            _ => {}
        }
        if lyrics_were != self.s.lyrics {
            self.lyrics_key = None;
            self.want_lyrics(cx);
        }
        if !self.has_music() && matches!(self.view, View::Player | View::Big) {
            if self.editing.is_some() {
                self.close_note(cx);
            }
            self.view = View::Rest;
        }
        self.start_batteries();
        self.sync_quick_paste();
        if !self.s.clipboard {
            self.clips = History::default();
            self.pictures.clear();
            self.restore_clips();
        }
        if let Some(lan) = &self.lan {
            lan.set_receiving(self.s.lan_receive);
            lan.set_name(self.device_name());
        }
        self.follow_weather(city, location, cx);
        let apps = self.s.home_apps.clone();
        self.app_icons.retain(|p, _| apps.contains(p));
        self.want_app_icons(cx);
        self.place(cx);
        // the shapes are in the new size: start from there
        self.from = self.size_of(self.view);
        self.to = self.from;
        cx.notify();
    }
}

// SetWindowRgn clips both the glass and input, so the desktop stays usable between pills.
fn split_region(frames: &[[f32; 4]], d: f32, ww: f32, wh: f32) -> Vec<hit::Part> {
    frames.iter().flat_map(|frame| {
        hit::parts(frame.map(|v| v * d), frame[3] * d / 2., &[], (ww * d).round() as i32, (wh * d).round() as i32)
    }).collect()
}

#[cfg(test)]
mod split_tests {
    use super::{hit, split_region};

    #[test]
    fn desktop_receives_clicks_in_both_gaps_at_different_dpi() {
        let frames = crate::rest::pill_frames([10., 5., 290., 36.], &[80., 120., 72.], 9.);
        for d in [1., 1.25, 1.5, 2.] {
            let region = split_region(&frames, d, 320., 60.);
            for (x, expected) in [(50., true), (94., false), (150., true), (223., false), (260., true)] {
                assert_eq!(hit::takes_pointer(&region, (x * d) as i32, (23. * d) as i32), expected);
            }
        }
    }
}

// The music bubble has its own progress updates. Only the visible player,
// Home card and main music pill show a beat. Marquees request their own frames.
fn music_visible(view: View, tab: Tab, main: Option<Act>, overlay: bool) -> bool {
    match view {
        View::Rest => !overlay && main == Some(Act::Music),
        View::Player => true,
        View::Big | View::Clock => tab == Tab::Home,
        _ => false,
    }
}

impl Render for Island {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.s.surface_theme() == crate::settings::SurfaceTheme::System {
            let dark = matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
            if self.s.light == dark {
                self.s.light = !dark;
                let now = backdrop::now_ms();
                self.glass.borrow_mut().sync(dark, self.dev, now);
                for bubble in &self.bubbles {
                    bubble.glass.borrow_mut().sync(dark, self.dev, now);
                    bubble.view.update(cx, |_, cx| cx.notify());
                }
            }
        }
        let now = backdrop::now_ms();
        if self.hidden || self.tucked {
            self.hover_target = None;
            self.sync_bubbles(self.to, now, cx);
            return div();
        }
        // the clock card's wheels turn onto their values, frame by frame at the screen's rate
        if self.ease_wheels(now) {
            window.request_animation_frame();
        }
        let (f, t, moving) = self.current(now);
        // the pointer on the resting pill: it swells a little to say it is under the pointer (and sinks a little while pressed); the
        // check uses the swollen shape, so a pointer on its edge does not make it swell and shrink in turn
        self.hover_target = if self.view == View::Rest && !moving { self.hover_hit(now) } else { None };
        let want: f32 = if self.hover_target.is_some() {
            if self.press.as_ref().is_some_and(|p| !p.dragging) { -1.0 } else { 1.0 }
        } else {
            0.0
        };
        self.follow_slide(t, cx);
        // the bubbles flow into the island while it is dragged, and out again when it is let go
        let drag = if self.press.as_ref().is_some_and(|p| p.dragging) { 1.0 } else { 0.0 };
        let mdt = now.saturating_sub(self.merge_at).min(100) as f32;
        self.merge_at = now;
        let animations = self.host.animations();
        self.merge = if animations { self.merge + (drag - self.merge) * (1.0 - (-mdt / 70.0).exp()) } else { drag };
        if (drag - self.merge).abs() < 0.01 {
            self.merge = drag;
        } else {
            window.request_animation_frame();
        }
        let hover_ms = if animations {
            rf_win::dock::magnify::FADE_MS * 14 / u32::from(self.s.speed.clamp(5, 30))
        } else { 0 };
        let pointed = self.hover_target.and_then(|slot| slot.checked_sub(1));
        self.hover = self.hover_motion[0].update(want, now, hover_ms);
        for (i, amount) in self.pill_hover.iter_mut().enumerate() {
            let target = if pointed == Some(i) { want } else { 0. };
            *amount = self.hover_motion[i + 1].update(target, now, hover_ms);
        }
        if self.hover_motion.iter().any(|m| m.moving(now)) {
            window.request_animation_frame();
        }
        let rest_f = f;
        // The glass contains every pill, even when just one is being pressed.
        let amount = if self.region.as_ref().is_some_and(|r| r.len() > 1) {
            self.pill_hover.iter().copied().fold(0.0_f32, f32::max)
        } else { self.hover };
        let f = shape::swollen(f, amount, self.k);
        let neutral = self.black_desktop.is_some() && self.black_desktop == self.desktop_probe_area(now);
        let (pal, fallback, tone_moving) = if neutral {
            (backdrop::Palette::of(!self.s.light), true, false)
        } else {
            let g = self.glass.borrow();
            (g.palette(now), g.fallback() || g.plain(), !g.tone_settled(now))
        };
        if moving || tone_moving {
            window.request_animation_frame();
        }
        let k = self.k;
        let g = shape::in_window(f, k);
        // The glass follows the island at every frame, from here: it is one message to the glass engine's thread (no window message),
        // and sent in the same frame as the content it sits under, its edge never lags the island. Shape and radius go as one change.
        let d = self.dev;
        let shape_px = [g[0] * d, g[1] * d, g[2] * d, g[3] * d];
        self.glass.borrow_mut().set_frame(shape_px, f.r);
        // The region (what takes the pointer) is a window change Windows redraws for: while the island moves it is the biggest the move
        // makes it, and fitted to the island once it has settled.
        // (the resting pill's region is the swollen one all along: no window change at each frame of the swelling)
        let held = if moving {
            shape::envelope(self.from, self.to)
        } else if self.view == View::Rest {
            shape::swollen(rest_f, 1.0, self.k)
        } else {
            f
        };
        let hg = shape::in_window(held, k);
        let (ww, wh) = shape::window_size(k);
        let music = self.playing() && self.has_music() && music_visible(
            self.view, self.tab, self.main_act(),
            self.flash_now(now).is_some() || (self.copied_at != 0 && now.saturating_sub(self.copied_at) < 1500),
        );
        if music {
            window.request_animation_frame();
        }
        self.sync_bubbles(f, now, cx);
        // the beat: the output's peak, boosted for quiet music, and falling off smoothly between the peaks
        // (it falls off by time, not by frame: the same at any frame rate)
        let dt = now.saturating_sub(self.beat_at).min(200) as f32;
        self.beat_at = now;
        self.beat = if music {
            let level = rf_win::sysstatus::audio::output_level().sqrt();
            level.max(self.beat * 0.82f32.powf(dt / 33.0))
        } else {
            0.
        };
        let (out, frames) = super::views::island(self, pal, fallback, neutral, f, g, t, now, window, cx);
        let parts = if frames.is_empty() {
            hit::parts([hg[0] * d, hg[1] * d, hg[2] * d, hg[3] * d], held.r * d, &[], (ww * d).round() as i32, (wh * d).round() as i32)
        } else {
            split_region(&frames, d, ww, wh)
        };
        if self.region.as_ref() != Some(&parts) {
            self.region = Some(parts.clone());
            let hwnd = self.hwnd;
            // (from the message loop, outside this draw: setting a region sends the window messages)
            cx.foreground_executor()
                .spawn(async move {
                    hit::set_region(hwnd, &parts);
                })
                .detach();
        }
        let out = out.on_key_down(cx.listener(|me, e: &KeyDownEvent, _, cx| {
            if e.keystroke.key == "escape" {
                me.escape(cx);
                cx.stop_propagation();
            }
        }));
        // the pill was measured again as it was drawn: it moves to its width
        if self.view == View::Rest && !moving {
            self.retarget(cx);
        }
        out
    }
}

/// The picture GPUI draws from decoded BGRA pixels, and the cover's average colour (for the effects' "cover" colours).
fn art_image(a: &Artwork) -> Option<(Arc<RenderImage>, Hsla)> {
    let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
    for px in a.bgra.chunks_exact(4).step_by(7) {
        b += px[0] as u64;
        g += px[1] as u64;
        r += px[2] as u64;
        n += 1;
    }
    let avg = if n > 0 { ((r / n) << 16 | (g / n) << 8 | (b / n)) as u32 } else { 0x808080 };
    let mut color: Hsla = gpui_kit::rgb(avg).into();
    // a cover's average is often muddy: lifted so it reads as a colour on the glass
    color.s = (color.s * 1.4).min(1.0);
    color.l = color.l.clamp(0.45, 0.7);
    let buf = image::RgbaImage::from_raw(a.size, a.size, a.bgra.clone())?;
    Some((Arc::new(RenderImage::new(vec![image::Frame::new(buf)])), color))
}

/// Shows a file in rustyfiles (its folder, with it selected): the running rustyfiles is asked first, else one is started.
/// What the downloads' thread hands the island.
#[derive(Default)]
struct DlFeed {
    list: Vec<super::downloads::Dl>,
    ended: Vec<super::downloads::Ended>,
    /// Something new since the island last looked.
    fresh: bool,
}

/// The downloads' thread: asks HyperDownload (only when it runs: it is never started from here) what it downloads, twice a second
/// while something does, every two seconds otherwise; and how each download that left the list ended.
fn watch_downloads(host: Arc<dyn Host>, feed: Arc<std::sync::Mutex<DlFeed>>, on: Arc<std::sync::atomic::AtomicBool>) {
    use super::downloads as dl;
    use serde_json::json;
    std::thread::Builder::new()
        .name("islet-downloads".into())
        .spawn(move || {
            let mut rpc: Option<Box<dyn crate::host::DownloadsBridge>> = None;
            let mut last: Vec<dl::Dl> = Vec::new();
            let mut looked_for = Instant::now() - Duration::from_secs(60);
            loop {
                // (the island has gone: the thread ends with it)
                if Arc::strong_count(&feed) == 1 {
                    return;
                }
                if !on.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(dl::LOOK_IDLE_MS));
                    continue;
                }
                if rpc.is_none() && looked_for.elapsed() >= Duration::from_secs(3) {
                    looked_for = Instant::now();
                    rpc = host.downloads_bridge();
                }
                let now = match &rpc {
                    Some(r) => {
                        let keys = json!(dl::KEYS);
                        let active = r.call("aria2.tellActive", vec![keys.clone()]);
                        let waiting = r.call("aria2.tellWaiting", vec![json!(0), json!(dl::WAITING_MAX), keys]);
                        match (active, waiting) {
                            (Ok(a), Ok(w)) => Some(dl::list(&a, &w)),
                            _ => None,
                        }
                    }
                    None => None,
                };
                let Some(now) = now else {
                    // (the add-on closed: its downloads are gone from the island, without a notice)
                    rpc = None;
                    if !last.is_empty() {
                        last.clear();
                        if let Ok(mut f) = feed.lock() {
                            f.list.clear();
                            f.fresh = true;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(dl::LOOK_IDLE_MS));
                    continue;
                };
                let ended: Vec<dl::Ended> = dl::gone(&last, &now)
                    .into_iter()
                    .filter_map(|d| {
                        let status = rpc.as_ref().and_then(|r| r.call("aria2.tellStatus", vec![json!(d.gid), json!(dl::KEYS)]).ok());
                        dl::ended(d, status.as_ref())
                    })
                    .collect();
                if now != last || !ended.is_empty() {
                    if let Ok(mut f) = feed.lock() {
                        f.list = now.clone();
                        f.ended.extend(ended);
                        f.fresh = true;
                    }
                }
                let busy = !now.is_empty();
                last = now;
                std::thread::sleep(Duration::from_millis(if busy { dl::LOOK_BUSY_MS } else { dl::LOOK_IDLE_MS }));
            }
        })
        .ok();
}

fn start_tray(host: Arc<dyn Host>, cx: &mut App) {
    use rf_win::tray::{Labels, TrayEvent};
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<TrayEvent>();
    rf_win::tray::set_handler(move |e| {
        let _ = tx.unbounded_send(e);
    });
    let spec = host.tray_spec();
    let labels = Labels {
        tooltip: spec.tooltip,
        open: spec.open,
        new_window: String::new(),
        settings: spec.settings,
        quit: spec.quit,
    };
    let check_host = host.clone();
    cx.spawn(async move |cx| {
        let mut shown = None;
        loop {
            let h = check_host.clone();
            let main_has_one = cx.background_executor().spawn(async move { h.host_has_tray() }).await;
            if shown != Some(!main_has_one) {
                shown = Some(!main_has_one);
                if main_has_one { rf_win::tray::hide() } else { rf_win::tray::show(labels.clone()) }
            }
            cx.background_executor().timer(Duration::from_secs(2)).await;
        }
    })
    .detach();
    cx.spawn(async move |_| {
        while let Some(e) = rx.next().await {
            match e {
                TrayEvent::Open | TrayEvent::NewWindow => {
                    rf_win::look::win::allow_any_foreground();
                    host.on_tray_open();
                }
                TrayEvent::Settings => {
                    rf_win::look::win::allow_any_foreground();
                    host.open_settings();
                }
                TrayEvent::Quit => {
                    host.on_tray_quit();
                }
            }
        }
    })
    .detach();
}

/// Takes the icon away before the process ends (else it stays in the notification area until the pointer goes over it).
fn leave_tray() {
    rf_win::tray::hide();
    std::thread::sleep(Duration::from_millis(150));
}

/// The timer's chime (the user's sound scheme's "Notification" sound).
/// Removes the pictures of note `id` that it no longer holds (the folder too when none is left).
fn prune_pictures(id: u64, keep: &[String]) {
    let Some(dir) = notes::images_dir(id) else { return };
    let Ok(read) = std::fs::read_dir(&dir) else { return };
    for e in read.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !keep.contains(&name) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    if keep.is_empty() {
        let _ = std::fs::remove_dir(&dir);
    }
}

fn chime() {
    rf_win::sound::notify();
}

/// The monitor the island stands on: the primary one (or the one it was dragged to, `kept`, while it is connected), or the one under
/// the pointer.
fn monitor_for(screen: IsletScreen, kept: Option<&str>) -> Option<MonitorInfo> {
    if screen == IsletScreen::Primary
        && let Some(name) = kept
        && let Some(d) = rf_win::dock::monitors::displays().into_iter().find(|d| d.name == name)
    {
        return Some(d.info);
    }
    if screen == IsletScreen::Pointer {
        if let Some((x, y, _)) = rf_win::dock::zoomwatch::pointer() {
            let on = rf_win::dock::monitors::displays()
                .into_iter()
                .map(|d| d.info)
                .find(|m| x >= m.rect.left && x < m.rect.right && y >= m.rect.top && y < m.rect.bottom);
            if on.is_some() {
                return on;
            }
        }
    }
    rf_win::dock::primary_monitor()
}

/// The island's process (`rustyfiles.exe --islet`), with the settings loaded and the application running: opens the island and keeps it
/// up to date until it is told to stop or its switch goes off.
pub fn run(host: Arc<dyn Host>, messages: Option<UnboundedReceiver<String>>, cx: &mut App) {
    let initial = host.initial_settings(cx);
    let mut s = initial.islet.clone();
    if s.surface_theme() == crate::settings::SurfaceTheme::System {
        s.light = !matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
    }
    if !s.enabled {
        // started by hand with the switch off: nothing to show
        log::info!("islet: the switch is off; ending");
        cx.quit();
        return;
    }
    // this build's sign, while the process lives (the main rustyfiles replaces an island of another build)
    if let Some(sign) = host.build_sign()
        && let Some(here) = rf_win::single_instance::announce(&sign)
    {
        Box::leak(Box::new(here));
    }
    // Choose the material before constructing the island and its bubbles.
    backdrop::set_theme(s.surface_theme(), initial.plain_glass);
    let Some(mon) = monitor_for(s.screen, None) else {
        log::error!("islet: no monitor to stand on");
        cx.quit();
        return;
    };
    let dev = mon.scale();
    let k = shape::factor(s.scale);
    let stamp = clock_stamp(s.clock_24h, rf_win::dock::clock::local_time());
    let lines = clock_lines(s.clock_24h);
    let glass = Rc::new(RefCell::new(IslandGlass::new()));
    let (events_tx, mut events_rx) = futures::channel::mpsc::unbounded::<Event>();
    let pill = shape::PILL.at(k);
    let mut me = Island {
        host: host.clone(),
        glass: glass.clone(),
        hwnd: 0,
        mon,
        kept_mon: None,
        phone_from_share: false,
        dev,
        k,
        s: s.clone(),
        rest_entries: s.rest_list(),
        offset: 0,
        slide_from: 0,
        slide_to: 0,
        slide_now: 0,
        merge: 0.,
        merge_at: 0,
        view: View::Rest,
        prev_view: View::Rest,
        prev_tab: Tab::Home,
        from: pill,
        to: pill,
        since: 0,
        press: None,
        away_since: None,
        outside_watch: false,
        outside_down: false,
        hidden: false,
        tucked: false,
        visibility_pending: false,
        room: Default::default(),
        clock_stamp: stamp,
        time: lines.time,
        date: lines.date,
        region: None,
        events: events_tx,
        media: None,
        audio_sub: None,
        snap: MediaSnapshot::default(),
        music_pause: acts::MusicPause::default(),
        audio: AudioSnapshot::default(),
        art: None,
        lyrics_key: None,
        lyrics: Vec::new(),
        lyrics_loading: false,
        seeking: None,
        bar: None,
        devices_open: false,
        track_since: 0,
        timer: Timer::default(),
        stopwatch: Stopwatch::default(),
        laps: Vec::new(),
        alarms: alarms_file().and_then(|f| std::fs::read_to_string(f).ok()).map(|j| clock::alarms_from_json(&j)).unwrap_or_default(),
        alarm_edit: None,
        clock_mode: clock::ClockMode::Timer,
        wheels: [clock::Wheel::new(24, 0), clock::Wheel::new(60, 5), clock::Wheel::new(60, 0), clock::Wheel::new(24, 7), clock::Wheel::new(60, 0)],
        wheel_drag: None,
        wheel_acc: 0.,
        wheels_at: 0,
        timers: timers_file().and_then(|f| std::fs::read_to_string(f).ok()).map(|j| clock::timers_from_json(&j)).unwrap_or_else(clock::default_timers),
        notice: None,
        notice_since: 0,
        weather: None,
        weather_gen: 0,
        weather_src: (String::new(), false),
        weather_args: (String::new(), false),
        weather_more: None,
        weather_here: false,
        weather_busy: false,
        side: Side::Weather,
        app_icons: Default::default(),
        power_sub: None,
        net_sub: None,
        wifi_edges: Default::default(),
        bt_edges: Default::default(),
        bt_sub: None,
        battery: BatterySnapshot::default(),
        bt_batteries: Vec::new(),
        low_told: Default::default(),
        lan: None,
        peers: Vec::new(),
        rf_peers: Vec::new(),
        rf_out: None,
        outgoing: None,
        incoming: Vec::new(),
        drag_at: 0,
        tab: Tab::Home,
        clips: History::default(),
        pictures: Default::default(),
        alert_owner: messages.as_ref().and_then(|_| pipe::announce_owner(false)),
        clipboard_owner: None,
        clip_seq: rf_win::clipboard::sequence(),
        own_seq: 0,
        copied_at: 0,
        quick: None,
        vol_keys: None,
        vol_shared: Default::default(),
        vol_ctl: Default::default(),
        flash: Default::default(),
        screens: None,
        screen_snaps: Default::default(),
        wheel_rest: 0.,
        has_panel: false,
        panel_watch: None,
        panel_level: None,
        paste_at: None,
        notebook: notes::file().and_then(|f| std::fs::read_to_string(f).ok()).map(|j| Notebook::from_json(&j)).unwrap_or_default(),
        folders: super::folders::file().and_then(|f| std::fs::read_to_string(f).ok()).map(|j| super::folders::Folders::from_json(&j)).unwrap_or_default(),
        folder_filter: None,
        phone: None,
        editing: None,
        front_before: 0,
        picked: None,
        bubbles: Vec::new(),
        rest_w: 0.,
        black_desktop: None,
        note_windows: Vec::new(),
        beat: 0.,
        beat_at: 0,
        hover: 0.,
        hover_target: None,
        hover_motion: [shape::Hover::new(); 4],
        pill_hover: [0.; 3],
        shooting: false,
        rec: None,
        rec_count: None,
        rec_busy: false,
        rec_cfg: RecCfg {
            screen: s.record_area == super::settings::RecordArea::Screen,
            fps: if s.record_fps >= 45 { 60 } else { 30 },
            cursor: s.record_cursor,
            highlight: s.record_cursor_highlight,
            mic: s.record_microphone,
            system: s.record_system_audio,
        },
        downloads: Vec::new(),
        dl_feed: Default::default(),
        dl_on: Arc::new(std::sync::atomic::AtomicBool::new(s.downloads)),
    };
    me.restore_clips();
    me.restore_place();
    me.sync_quick_paste();
    me.sync_audio();
    me.sync_volume_keys();
    me.sync_screens();
    let tx = me.events.clone();
    cx.background_executor().spawn(async move {
        if brightness::has_panel() {
            let _ = tx.unbounded_send(Event::PanelAvailable);
        }
    }).detach();
    if s.music {
        me.start_music();
    }
    me.start_batteries();
    me.start_lan();
    watch_downloads(host.clone(), me.dl_feed.clone(), me.dl_on.clone());
    let (city, location) = (initial.weather_city, initial.weather_location);
    let rect = me.window_rect();
    let (x, y, w, h) = (rect.left as f32 / dev, rect.top as f32 / dev, rect.width() as f32 / dev, rect.height() as f32 / dev);
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(x), px(y)), size(px(w), px(h))))),
        titlebar: None,
        focus: false,
        // hidden until it is an island (no frame, its region, the glass): shown at once, Windows drew the plain window's border and
        // shadow for a moment, a flash at the start
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let slot: Rc<RefCell<Option<Entity<Island>>>> = Rc::new(RefCell::new(None));
    let put = slot.clone();
    if let Err(e) = cx.open_window_sync(opts, move |window, cx| {
        me.hwnd = crate::ui::hwnd_of(window);
        let view = cx.new(|_| me);
        *put.borrow_mut() = Some(view.clone());
        view
    }) {
        log::error!("islet: cannot open the island: {e:#}");
        cx.quit();
        return;
    }
    let Some(view) = slot.borrow_mut().take() else {
        cx.quit();
        return;
    };
    let hwnd = view.read(cx).hwnd;
    let wins: Vec<BubbleWin> = (0..acts::MAX_BUBBLES).filter_map(|i| bubble::open(view.downgrade(), i, dev, s.light, cx)).collect();
    view.update(cx, |me, cx| {
        me.bubbles = wins;
        me.apply_capture(cx);
    });
    start_tray(host.clone(), cx);
    // sending the rustyfiles way is hosted here while the island is on (one list of devices, one progress, one way to answer)
    {
        let tx = view.read(cx).events.clone();
        host.nearby_start(Box::new(move |news, _| {
            let _ = tx.unbounded_send(Event::Send(news));
        }), cx);
    }
    view.update(cx, |me, cx| {
        me.follow_weather(city, location, cx);
        me.want_app_icons(cx);
    });
    let g = shape::in_window(pill, k);
    let first_shape = [g[0] * dev, g[1] * dev, g[2] * dev, g[3] * dev];
    // style, place and region first, then the glass (as the Dock's `start_windows`), from the message loop
    {
        let glass = glass.clone();
        let light = s.light;
        cx.foreground_executor()
            .spawn(async move {
                if let Err(e) = island::make_island(hwnd) {
                    log::warn!("islet: island style: {e:#}");
                }
                island::place(hwnd, rect);
                hit::set_region(hwnd, &hit::parts(first_shape, pill.r * dev, &[], rect.width(), rect.height()));
                let mut g = glass.borrow_mut();
                g.set_frame(first_shape, pill.r);
                g.start(hwnd, !light, dev, backdrop::now_ms());
            })
            .detach();
    }
    log::info!("islet: the island is up ({}x{} device px at {},{})", rect.width(), rect.height(), rect.left, rect.top);

    // the glass: looked at often until it runs, then now and then (a glass lost later is noticed)
    {
        let glass = glass.clone();
        let view = view.downgrade();
        cx.spawn(async move |cx| {
            // the island is shown once its glass runs (or a moment has passed: a glass that fails, or no glass at all), a frame after
            // it was drawn with it: not first as a plain window, nor in the solid fill for a moment before the glass
            let born = backdrop::now_ms();
            let mut ready = false;
            let mut shown = false;
            loop {
                let (changed, settled, glass_up) = {
                    let mut g = glass.borrow_mut();
                    let now = backdrop::now_ms();
                    (g.tick(now) | g.poll_tone(now), g.settled(), !g.fallback() || g.plain())
                };
                if changed && view.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
                if shown && settled {
                    let Ok(area) = view.update(cx, |me, _| me.desktop_probe_area(backdrop::now_ms())) else { break };
                    let verified = if let Some(r) = area
                        && backdrop::suspect_on_black(rf_win::glass::backdrop_luma(hwnd))
                        && cx.background_executor().spawn(async move { rf_win::desktop_colour::black_desktop_behind(hwnd, r) }).await
                    {
                        Some(r)
                    } else {
                        None
                    };
                    if view.update(cx, |me, cx| {
                        let verified = verified.filter(|r| Some(*r) == me.desktop_probe_area(backdrop::now_ms()));
                        if me.black_desktop != verified {
                            // Ask for one fresh capture. Leave the engine running under the
                            // neutral fill so a corrected frame restores normal glass.
                            if verified.is_some() {
                                rf_win::glass::shown(hwnd);
                            }
                            me.black_desktop = verified;
                            cx.notify();
                        }
                    }).is_err() {
                        break;
                    }
                }
                if !shown {
                    if ready {
                        shown = true;
                        // (not over a full-screen app or tucked away: `housekeeping` shows it when that ends)
                        let Ok(out) = view.update(cx, |me, _| !me.hidden && !me.tucked) else { break };
                        if out {
                            island::set_visible(hwnd, true);
                        }
                    } else if glass_up || backdrop::now_ms().saturating_sub(born) >= 600 {
                        ready = true;
                        if view.update(cx, |_, cx| cx.notify()).is_err() {
                            break;
                        }
                    }
                }
                cx.background_executor().timer(Duration::from_millis(if !shown { 40 } else if settled { 1000 } else { 100 })).await;
            }
        })
        .detach();
    }

    // the clock, full-screen programs, an open card closing by itself
    {
        let view = view.downgrade();
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                if view.update(cx, |me, cx| me.housekeeping(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    // the music and the sound devices, from their threads
    {
        let view = view.downgrade();
        cx.spawn(async move |cx| {
            while let Some(e) = events_rx.next().await {
                if view.update(cx, |me, cx| me.on_event(e, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    // These shortcuts belong to the live island, whether integrated or standalone.
    if let Some(rx) = messages {
        let (hotkey_tx, hotkey_rx) = futures::channel::mpsc::unbounded();
        let mut commands = futures::stream::select(rx.map(|line| pipe::parse_command(&line)), hotkey_rx);
        let mut capture_keys = (String::new(), String::new());
        let glass = glass.clone();
        cx.spawn(async move |cx| {
            let keys = (initial.islet.screenshot_hotkey, initial.islet.recording_hotkey);
            if keys != capture_keys {
                let failed = apply_capture_hotkeys(&keys, hotkey_tx.clone(), cx.background_executor()).await;
                cx.update(|cx| view.update(cx, |me, cx| me.report_capture_hotkeys(failed, cx)));
                capture_keys = keys;
            }
            while let Some(command) = commands.next().await {
                match command {
                    Command::Stop => {
                        log::info!("islet: told to stop");
                        cx.update(|cx| view.update(cx, |me, cx| {
                            me.close_note(cx);
                            me.stop_lan();
                            me.release_bubbles();
                            leave_tray();
                        }));
                        glass.borrow_mut().release();
                        cx.update(|cx| cx.quit());
                        break;
                    }
                    Command::Reload => {
                        let h = host.clone();
                        let fresh = cx.background_executor().spawn(async move { h.reload_settings() }).await;
                        let keys = (fresh.islet.screenshot_hotkey.clone(), fresh.islet.recording_hotkey.clone());
                        if fresh.islet.enabled && keys != capture_keys {
                            let failed = apply_capture_hotkeys(&keys, hotkey_tx.clone(), cx.background_executor()).await;
                            cx.update(|cx| view.update(cx, |me, cx| me.report_capture_hotkeys(failed, cx)));
                            capture_keys = keys;
                        }
                        let off = cx.update(|cx| {
                            host.after_reload(&fresh, cx);
                            backdrop::set_theme(fresh.islet.surface_theme(), fresh.plain_glass);
                            let mut islet = fresh.islet;
                            if islet.surface_theme() == crate::settings::SurfaceTheme::System {
                                islet.light = !matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
                            }
                            let (city, location) = (fresh.weather_city, fresh.weather_location);
                            if !islet.enabled {
                                return true;
                            }
                            view.update(cx, |me, cx| me.apply(islet, city, location, cx));
                            false
                        });
                        if off {
                            log::info!("islet: the switch went off");
                            cx.update(|cx| view.update(cx, |me, cx| {
                            me.close_note(cx);
                            me.stop_lan();
                            me.release_bubbles();
                            leave_tray();
                        }));
                            glass.borrow_mut().release();
                            cx.update(|cx| cx.quit());
                            break;
                        }
                    }
                    Command::Clipboard => cx.update(|cx| view.update(cx, |me, cx| {
                        if me.s.clipboard && !me.hidden && me.editing.is_none()
                            && matches!(me.view, View::Rest | View::Big | View::Clock | View::Player | View::ClockMini)
                        {
                            if matches!(me.view, View::Clock | View::Big) && me.tab == Tab::Clipboard {
                                me.go(me.rest_view(), cx);
                            } else {
                                me.go(View::Clock, cx);
                                me.set_tab(Tab::Clipboard, cx);
                            }
                        } else {
                            // Do not close a note, recording or file transfer to handle Win+V.
                            cx.background_executor().spawn(async move {
                                use rf_win::shellhost::input_panel;
                                let _ = input_panel::show(input_panel::View::Clipboard);
                            }).detach();
                        }
                    })),
                    Command::Language(_) | Command::Ejected(_) | Command::DockVolume { .. } => cx.update(|cx| view.update(cx, |me, cx| {
                        use super::flash::Flash;
                        let flash = match command {
                            Command::Language(code) => Flash::Language(code),
                            Command::Ejected(letter) => Flash::Ejected(letter),
                            Command::DockVolume { percent, muted } if me.s.flash_volume => Flash::Volume { percent, muted },
                            _ => return,
                        };
                        me.flash.push(flash, backdrop::now_ms());
                        me.retarget(cx);
                        cx.notify();
                    })),
                    Command::Screenshot => cx.update(|cx| view.update(cx, |me, cx| { if me.s.screenshot { me.shoot(cx); } })),
                    Command::Recording => cx.update(|cx| view.update(cx, |me, cx| {
                        if me.rec.is_some() || me.rec_count.is_some() { me.record_stop(cx); } else if me.s.recording { me.record_go(cx); }
                    })),
                    Command::Share(paths) => cx.update(|cx| view.update(cx, |me, cx| me.dropped(paths, cx))),
                    Command::Tools(paths) => cx.update(|cx| view.update(cx, |me, cx| me.open_tools(None, paths, cx))),
                    Command::ToolDone { title, result } => cx.update(|cx| view.update(cx, |me, cx| me.tool_done(title, result, cx))),
                    Command::Nothing => {}
                }
            }
        })
        .detach();
    }
}

async fn apply_capture_hotkeys(keys: &(String, String), sender: UnboundedSender<Command>, executor: &BackgroundExecutor) -> Vec<String> {
    use rf_win::hotkey::{self, Slot};
    let keys = keys.clone();
    executor.spawn(async move {
        let bindings = [(Slot::Screenshot, keys.0, Command::Screenshot), (Slot::Recording, keys.1, Command::Recording)];
        // Drop both old bindings first so a shortcut can move from one action to the other.
        for (slot, _, _) in &bindings { let _ = hotkey::set_for(*slot, None); }
        let mut failed = Vec::new();
        for (slot, keys, action) in bindings {
            if keys.is_empty() { continue; }
            let sender = sender.clone();
            let command = action.clone();
            hotkey::set_handler_for(slot, move || { let _ = sender.unbounded_send(command.clone()); });
            if let Err(e) = hotkey::set_for(slot, Some(&keys)) {
                log::warn!("islet: cannot register {action:?} ({keys}): {e:?}");
                failed.push(keys);
            }
        }
        failed
    }).await
}

/// The time and date the island shows: 24 hours and day/month/year (as Islet), or as Windows writes them.
fn clock_stamp(h24: bool, mut time: rf_win::dock::clock::ClockTime) -> (bool, rf_win::dock::clock::ClockTime) {
    time.millisecond = 0;
    if h24 {
        time.second = 0;
    }
    (h24, time)
}

fn clock_lines(h24: bool) -> rf_win::dock::clock::ClockLines {
    use rf_win::dock::clock;
    if !h24 {
        return clock::system_lines(false);
    }
    let f = clock::ClockFormats { time: "HH:mm".into(), date: "dd/MM/yyyy".into(), ..Default::default() };
    clock::lines(&clock::local_time(), &f)
}

#[cfg(test)]
mod tests {
    // (not `super::*`: it brings GPUI's `test` attribute, which `#[test]` would then mean)
    use super::{Tab, View, phone_back};

    #[test]
    fn clock_formatting_skips_unchanged_ticks_but_tracks_time_and_setting_changes() {
        use super::clock_stamp;
        use rf_win::dock::clock::ClockTime;
        let t = ClockTime { year: 2026, month: 1, day: 1, hour: 0, minute: 0, second: 0, millisecond: 0 };
        let later = ClockTime { second: 59, millisecond: 999, ..t };
        assert_eq!(clock_stamp(true, t), clock_stamp(true, later));
        assert_ne!(clock_stamp(false, t), clock_stamp(false, later));
        assert_ne!(clock_stamp(true, t), clock_stamp(false, t));
        assert_ne!(clock_stamp(true, t), clock_stamp(true, ClockTime { minute: 1, ..t }));
        assert_ne!(clock_stamp(true, t), clock_stamp(true, ClockTime { day: 2, ..t }));
    }

    #[test]
    fn only_visible_music_needs_continuous_beat_frames() {
        use super::{Act, music_visible};
        let music = Some(Act::Music);
        assert!(music_visible(View::Rest, Tab::Clock, music, false));
        assert!(!music_visible(View::Rest, Tab::Home, music, true));
        assert!(!music_visible(View::Rest, Tab::Home, Some(Act::Timer), false));
        assert!(music_visible(View::Player, Tab::Notes, music, false));
        for view in [View::Clock, View::Big] {
            assert!(music_visible(view, Tab::Home, music, false));
            for tab in [Tab::Clipboard, Tab::Notes, Tab::Clock, Tab::Batteries] {
                assert!(!music_visible(view, tab, music, false));
            }
        }
        assert!(!music_visible(View::Notice, Tab::Home, music, false));
    }

    #[test]
    fn the_phone_cards_x_goes_back_to_where_it_was_opened() {
        // from the island's card with tabs: the same card and tab
        assert_eq!(phone_back(View::Clock, Tab::Notes), (View::Clock, Tab::Notes));
        assert_eq!(phone_back(View::Big, Tab::Clipboard), (View::Big, Tab::Clipboard));
        // from anywhere else (a drop, a send, the pill): the island's Home, not the pill
        for v in [View::Rest, View::Share, View::Offer, View::Player, View::Notice] {
            assert_eq!(phone_back(v, Tab::Batteries), (View::Clock, Tab::Home), "{v:?}");
        }
    }
}

fn panel_changed(last: &mut Option<u32>, v: u32) -> bool {
    last.replace(v).is_some_and(|old| old != v)
}

#[cfg(test)]
mod panel_tests {
    use super::panel_changed;

    #[test]
    fn panel_skips_initial_and_duplicate_levels() {
        let mut last = None;
        assert!(!panel_changed(&mut last, 50));
        assert!(!panel_changed(&mut last, 50));
        assert!(panel_changed(&mut last, 55));
    }
}
