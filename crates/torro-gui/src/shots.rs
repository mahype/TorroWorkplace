//! The visual check without a window (#492): `--demo --shots <dir>` renders the app's view in memory
//! at each size class and writes one PNG per size, instead of opening a window.
//!
//! The old way (`shoot.sh` under Hyprland, `screencapture -l` on macOS) needed a real window, and
//! macOS brings such a window to the front and takes the focus while someone works. Here the program
//! runs in [`iced_test::Emulator`], the headless runtime of Iced: its tasks and subscriptions run as in
//! the real window, its view is drawn by the same renderer (wgpu, or tiny-skia without a GPU) into
//! a buffer. No window, no Dock icon, no focus change.
//!
//! What the picture does not hold: the window's frame (traffic lights, title bar), hover states unless
//! `--hover <x>,<y>` puts the pointer there (issue #1054), fonts switched while running (the emulator does not load fonts later) and the system's light or
//! dark appearance (pass `--appearance`). Every app wires it in its `main` through [`Shots::from_args`]
//! and [`run`]; `.claude/skills/torro-design/shots.sh` builds an app and calls it for several states.
//!
//! Pictures given as bytes or a path (the senders' logos, #453) are decoded and uploaded by iced_wgpu
//! on a thread of its own; a window draws again when one is in, the emulator does not (#519). [`run`]
//! therefore lays a marker picture out after the view and lays the window out again until the marker
//! has arrived: the thread works in order, so every picture asked for before it is in, too.
//!
//! Files: `<dir>/<prefix>-<size>-<W>x<H>.png` for the [`SIZES`] (W×H in logical pixels, the picture
//! at [`SCALE`] times that), `<dir>/<prefix>-<W>x<H>.png` for sizes of `--shot-size WxH`. The prefix
//! is the program's name and the values of the flags that pick a view ([`Shots::from_args`]).

use std::ffi::OsString;
use std::fmt;
use std::fs::File;
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use iced::Size;
use iced::advanced::image as raster;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use iced_test::emulator::{self, Emulator};
use iced_test::futures::futures::channel::mpsc::{self, TryRecvError};
use iced_test::instruction::{self, Instruction, Interaction};

/// The size classes of the visual check, one example each, in logical pixels: the sizes
/// `crate::layout` sorts into its classes (torro-design, section 6), and two common screens within them
/// (issue #1054, the designer's review of #791): a phone (390, narrow) and a laptop (1280, wide).
pub const SIZES: [(&str, Size); 8] = [
    ("mini", Size::new(240.0, 160.0)),
    ("mini-tall", Size::new(320.0, 480.0)),
    ("strip", Size::new(1200.0, 200.0)),
    ("phone", Size::new(390.0, 844.0)),
    ("narrow", Size::new(480.0, 900.0)),
    ("medium", Size::new(800.0, 600.0)),
    ("laptop", Size::new(1280.0, 800.0)),
    ("wide", Size::new(1600.0, 1000.0)),
];

/// How long the pointer of `--hover` rests before the picture: longer than a tooltip waits
/// (`widgets::with_tooltip`, 500 ms), so it is open in the picture.
const HOVER_REST: Duration = Duration::from_millis(650);

/// The pictures are drawn at twice the logical size, like a Retina screen, so small text and hairlines
/// can be judged.
pub const SCALE: f32 = 2.0;

/// The flags whose values name the view in a file, in this order.
const NAMING_FLAGS: [&str; 26] = [
    "--view",
    "--section",
    "--settings",
    "--open",
    "--design",
    "--font",
    "--color-scheme",
    "--appearance",
    // Flags that pick another window or item: without them in the name its pictures would replace
    // those of the main window.
    "--chat",
    "--bot",
    "--lane",
    "--source",
    "--template",
    "--task",
    "--message",
    "--reply",
    "--reply-all",
    "--forward",
    "--draft",
    "--account",
    "--step",
    "--mail-view",
    "--mail-colors",
    "--density",
    "--now",
    // Where the pointer rests: the picture of a tooltip must not replace the one without.
    "--hover",
];

/// Switches without a value that pick a view of their own; given, they add their name to the file's.
const NAMING_SWITCHES: [&str; 3] = ["--setup", "--setup-if-open", "--saved"];

/// The largest edge `--shot-size` takes, in logical pixels.
/// At [`SCALE`] that is a picture of 8192 pixels, the largest texture wgpu guarantees.
const MAX_EDGE: u32 = 4096;

/// How long the program must stay quiet after it booted before its picture is taken.
const QUIET: Duration = Duration::from_millis(300);

/// How long the program gets at most; a view that never settles is taken as it is then.
const LIMIT: Duration = Duration::from_secs(10);

/// How long to wait between two layouts for the pictures still being uploaded ([`wait_for_pictures`]).
const PICTURE_PAUSE: Duration = Duration::from_millis(10);

/// How many layouts the pictures get at most (with [`PICTURE_PAUSE`] between them, a few seconds); a
/// picture still missing then is left out and a note goes to stderr.
const PICTURE_PASSES: usize = 300;

/// Layouts with a pause for [`write`] without the marker of [`run`]: time for small pictures, no
/// guarantee.
const UNMARKED_PASSES: usize = 3;

/// What `--shots` asked for: where the pictures go, how they are named and at which sizes.
#[derive(Debug, Clone, PartialEq)]
pub struct Shots {
    dir: PathBuf,
    prefix: String,
    /// The sizes with their class name; `None` for a size of `--shot-size`.
    sizes: Vec<(Option<&'static str>, Size)>,
    /// `--shot-index <n>`: only the size at `n`, in a process that [`run`] started for it.
    index: Option<usize>,
    /// `--hover <x>,<y>`: where the pointer rests in the picture, in logical pixels; `None` keeps it outside.
    hover: Option<iced::Point>,
}

/// Why `--shots` was refused, or its pictures could not be written.
#[derive(Debug)]
pub enum ShotError {
    /// `--shots` or `--shot-size` without a value.
    MissingValue(&'static str),
    /// `--shots` without `--demo`: pictures are of sample data only.
    NeedsDemo,
    /// A `--shot-size` that is not `WxH` with whole numbers from 1 to 4096.
    BadSize(String),
    /// A `--shot-index` that names none of the sizes.
    BadIndex(String),
    /// A `--hover` that is not `<x>,<y>` with two numbers from 0 to 4096.
    BadHover(String),
    /// The process for one size could not be started.
    Spawn(io::Error),
    /// The process for the size at `index` failed, with its exit code if it has one.
    Size { index: usize, code: Option<i32> },
    /// The renderer's font store could not be reached (a thread panicked while holding it).
    Fonts,
    /// The folder or a picture could not be written.
    Write { path: PathBuf, source: io::Error },
    /// A picture could not be encoded as PNG.
    Encode { path: PathBuf, source: png::EncodingError },
}

impl fmt::Display for ShotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShotError::MissingValue(flag) => write!(f, "{flag} needs a value"),
            ShotError::NeedsDemo => write!(f, "--shots only works together with --demo"),
            ShotError::BadSize(value) => {
                write!(
                    f,
                    "--shot-size expects WxH with whole numbers from 1 to {MAX_EDGE}, e.g. 800x600; got {value:?}"
                )
            }
            ShotError::BadIndex(value) => write!(f, "--shot-index names no size; got {value:?}"),
            ShotError::BadHover(value) => {
                write!(f, "--hover expects <x>,<y> with numbers from 0 to {MAX_EDGE}, e.g. 1500,20; got {value:?}")
            }
            ShotError::Spawn(err) => write!(f, "cannot start the process for a picture: {err}"),
            ShotError::Size { index, code: Some(code) } => {
                write!(f, "the picture of size {index} failed with exit code {code}")
            }
            ShotError::Size { index, code: None } => write!(f, "the picture of size {index} failed"),
            ShotError::Fonts => write!(f, "the fonts could not be loaded for the pictures"),
            ShotError::Write { path, source } => write!(f, "cannot write {}: {source}", path.display()),
            ShotError::Encode { path, source } => write!(f, "cannot encode {}: {source}", path.display()),
        }
    }
}

impl std::error::Error for ShotError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ShotError::Write { source, .. } => Some(source),
            ShotError::Encode { source, .. } => Some(source),
            ShotError::Spawn(source) => Some(source),
            _ => None,
        }
    }
}

/// Why [`run`] failed: the window, or the pictures instead of it.
#[derive(Debug)]
pub enum RunError {
    Window(iced::Error),
    Shots(ShotError),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Window(err) => err.fmt(f),
            RunError::Shots(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for RunError {}

impl From<iced::Error> for RunError {
    fn from(err: iced::Error) -> Self {
        RunError::Window(err)
    }
}

impl From<ShotError> for RunError {
    fn from(err: ShotError) -> Self {
        RunError::Shots(err)
    }
}

/// The values of `--flag value` and `--flag=value` in `args`, in order; `Err` for a flag without a value.
fn values<'a>(args: &'a [String], flag: &'static str) -> Result<Vec<&'a str>, ShotError> {
    let mut found = Vec::new();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        if word == flag {
            found.push(words.next().ok_or(ShotError::MissingValue(flag))?.as_str());
        } else if let Some(value) = word.strip_prefix(flag).and_then(|rest| rest.strip_prefix('=')) {
            found.push(value);
        }
    }
    Ok(found)
}

/// `WxH` with whole numbers from 1 to [`MAX_EDGE`].
fn parse_size(value: &str) -> Result<Size, ShotError> {
    let edge = |part: &str| part.parse::<u32>().ok().filter(|n| (1..=MAX_EDGE).contains(n));
    let (width, height) = value.split_once('x').ok_or_else(|| ShotError::BadSize(value.to_owned()))?;
    match (edge(width), edge(height)) {
        // Both at most 4096, so exact as f32.
        (Some(width), Some(height)) => Ok(Size::new(width as f32, height as f32)),
        _ => Err(ShotError::BadSize(value.to_owned())),
    }
}

/// `<x>,<y>` with numbers from 0 to [`MAX_EDGE`], in logical pixels.
fn parse_point(value: &str) -> Result<iced::Point, ShotError> {
    let coordinate =
        |part: &str| part.trim().parse::<f32>().ok().filter(|n| n.is_finite() && (0.0..=MAX_EDGE as f32).contains(n));
    let (x, y) = value.split_once(',').ok_or_else(|| ShotError::BadHover(value.to_owned()))?;
    match (coordinate(x), coordinate(y)) {
        (Some(x), Some(y)) => Ok(iced::Point::new(x, y)),
        _ => Err(ShotError::BadHover(value.to_owned())),
    }
}

/// `text` with every character outside `[a-z0-9-]` turned into `-`, safe in a file name.
fn file_safe(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' { c } else { '-' }).collect()
}

impl Shots {
    /// Reads `--shots <dir>` (or `--shots=<dir>`) from `args`, the words after the program name;
    /// `Ok(None)` without it. It needs `--demo`. `--shot-size WxH` (several times) replaces the
    /// [`SIZES`]. The files start with `name` and the value of each of `--view`, `--section`,
    /// `--settings`, `--open`, `--design`, `--font`, `--color-scheme`, `--appearance`, `--chat`, `--bot`,
    /// `--lane`, `--source`, `--template` and `--task` that is given, in this order, e.g.
    /// `torrocalendar-week-dark`, and further flags that pick a window, an item or a look (`NAMING_FLAGS`),
    /// and the switches of `NAMING_SWITCHES` by their name.
    /// A flag given twice counts with its first value, as in most of the apps' parsers. `--shot-index <n>`
    /// keeps only the size at `n` (what [`run`] starts a process with). `--hover <x>,<y>` rests the pointer
    /// there before the picture, long enough for a tooltip to open (only through [`run`]).
    pub fn from_args(name: &str, args: &[String]) -> Result<Option<Shots>, ShotError> {
        let Some(dir) = values(args, "--shots")?.first().copied() else {
            return Ok(None);
        };
        // An empty folder would put the pictures in the working directory.
        if dir.is_empty() {
            return Err(ShotError::MissingValue("--shots"));
        }
        if !args.iter().any(|arg| arg == "--demo") {
            return Err(ShotError::NeedsDemo);
        }
        let own = values(args, "--shot-size")?.into_iter().map(parse_size).collect::<Result<Vec<_>, _>>()?;
        let sizes: Vec<(Option<&'static str>, Size)> = if own.is_empty() {
            SIZES.iter().map(|&(class, size)| (Some(class), size)).collect()
        } else {
            own.into_iter().map(|size| (None, size)).collect()
        };
        let index = match values(args, "--shot-index")?.first() {
            None => None,
            Some(value) => match value.parse::<usize>() {
                Ok(index) if index < sizes.len() => Some(index),
                _ => return Err(ShotError::BadIndex((*value).to_owned())),
            },
        };
        let hover = values(args, "--hover")?.first().map(|value| parse_point(value)).transpose()?;
        let mut prefix = name.to_owned();
        for flag in NAMING_FLAGS {
            if let Some(value) = values(args, flag)?.first() {
                prefix.push('-');
                prefix.push_str(value);
            }
        }
        // Switches without a value that pick a view of their own: the setup of the control centre, the
        // template dialog in the mode "Save", the setup only while something is open.
        for switch in NAMING_SWITCHES {
            if args.iter().any(|arg| arg == switch) {
                prefix.push('-');
                prefix.push_str(switch.trim_start_matches('-'));
            }
        }
        Ok(Some(Shots { dir: PathBuf::from(dir), prefix: file_safe(&prefix), sizes, index, hover }))
    }

    /// The folder the pictures go to.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The file of the picture at `size` with the class name `class`.
    fn file(&self, class: Option<&str>, size: Size) -> PathBuf {
        let (width, height) = (size.width.round(), size.height.round());
        let name = match class {
            Some(class) => format!("{}-{class}-{width}x{height}.png", self.prefix),
            None => format!("{}-{width}x{height}.png", self.prefix),
        };
        self.dir.join(name)
    }
}

/// Runs `application` as a window, or with `shots` renders it to pictures instead ([`write()`]).
///
/// With more than one size each size gets a process of its own: this program again, with the same
/// words and `--shot-index <n>`. A demo source lives in the process, and what one boot changes in it
/// (a mail marked read when it opens) would otherwise show in the pictures of the next sizes.
///
/// The pictures wait for the raster pictures of the view (#519): the application is wrapped in a
/// [`Marked`] program, see [`wait_for_pictures`].
pub fn run<P>(application: iced::Application<P>, shots: Option<&Shots>) -> Result<(), RunError>
where
    P: iced::Program<Theme = iced::Theme> + 'static,
    P::Message: iced::message::MaybeDebug + iced::message::MaybeClone,
{
    match shots {
        None => Ok(application.run()?),
        Some(shots) if shots.index.is_none() && shots.sizes.len() > 1 => Ok(each_size(shots.sizes.len())?),
        Some(shots) => {
            let marked = Marked::new(application, shots.hover);
            let arrived = Arc::clone(&marked.arrived);
            shoot(&marked, shots, Some(&arrived)).map(|_| ()).map_err(RunError::from)
        }
    }
}

/// Starts this program once per size, one after the other, with the words it got and
/// `--shot-index <n>`; stops at the first that fails.
fn each_size(count: usize) -> Result<(), ShotError> {
    let program = std::env::current_exe().map_err(ShotError::Spawn)?;
    let words: Vec<OsString> = std::env::args_os().skip(1).collect();
    each_size_with(count, &words, |words| {
        let status = std::process::Command::new(&program).args(words).status()?;
        Ok(if status.success() { Ok(()) } else { Err(status.code()) })
    })
}

/// [`each_size`] with the way a process is started given as `start`: it gets the words of one size and
/// answers `Ok(())` for a process that succeeded, `Err(exit code)` for one that failed.
fn each_size_with(
    count: usize,
    words: &[OsString],
    mut start: impl FnMut(&[OsString]) -> io::Result<Result<(), Option<i32>>>,
) -> Result<(), ShotError> {
    for index in 0..count {
        let mut line = words.to_vec();
        line.push(format!("--shot-index={index}").into());
        if let Err(code) = start(&line).map_err(ShotError::Spawn)? {
            return Err(ShotError::Size { index, code });
        }
    }
    Ok(())
}

/// The fonts of the program's settings are loaded once per process into the renderer's font store.
static FONTS_LOADED: AtomicBool = AtomicBool::new(false);

/// Renders `program` at each size of `shots` and writes the pictures, replacing older ones; prints
/// each file on its own line on stdout and returns them.
///
/// Each size boots the program afresh, runs its tasks and subscriptions until it has been quiet for
/// `QUIET` (300 ms) after booting (at most `LIMIT`, 10 s; then a note goes to stderr and the picture is taken
/// anyway) and draws it in the theme it asks for (dark if it names none).
///
/// Raster pictures the renderer loads on a thread of its own get a few layouts' time
/// (`UNMARKED_PASSES`) but no guarantee; [`run`] waits for them ([`wait_for_pictures`]).
pub fn write<P>(program: &P, shots: &Shots) -> Result<Vec<PathBuf>, ShotError>
where
    P: iced::Program<Theme = iced::Theme> + 'static,
{
    shoot(program, shots, None)
}

/// [`write`], waiting for the raster pictures until `arrived` is set by the [`Marked`] program, or for
/// `UNMARKED_PASSES` layouts without it.
fn shoot<P>(program: &P, shots: &Shots, arrived: Option<&AtomicBool>) -> Result<Vec<PathBuf>, ShotError>
where
    P: iced::Program<Theme = iced::Theme> + 'static,
{
    std::fs::create_dir_all(&shots.dir).map_err(|source| ShotError::Write { path: shots.dir.clone(), source })?;
    // The emulator draws with the settings' default font but does not load the settings' fonts the way
    // a window does; without this every text would be Fira Sans.
    if !FONTS_LOADED.swap(true, Ordering::SeqCst) {
        let mut fonts = iced_test::renderer::graphics::text::font_system().write().map_err(|_| ShotError::Fonts)?;
        for font in program.settings().fonts {
            fonts.load_font(font);
        }
    }
    let mut written = Vec::with_capacity(shots.sizes.len());
    let sizes = shots.sizes.iter().enumerate().filter(|(index, _)| shots.index.is_none_or(|only| only == *index));
    for (_, &(class, size)) in sizes {
        let path = shots.file(class, size);
        let (sender, mut receiver) = mpsc::channel(100);
        let mut emulator = Emulator::new(sender, program, emulator::Mode::Patient, size);
        settle(program, &mut emulator, &mut receiver, &path);
        // Passes over the window before the picture, with an event nothing answers (the pointer
        // moving outside the window):
        // a layer that hangs at a widget learns where it is while the window is laid out and its
        // layers asked (`widgets::anchored`), and a submenu that is only as high as its room needs
        // that place before it is laid out itself (issue #906). A window passes again on every move
        // of the pointer; the picture shows what it shows then.
        // One pass per level of a cascading menu and the menu itself: each level hangs at the one
        // above it (`widgets::CASCADE_DEPTH`).
        let mut pass = || {
            let outside = instruction::Target::Point(iced::Point::new(-1.0, -1.0));
            emulator.run(program, Instruction::Interact(Interaction::Mouse(instruction::Mouse::Move(outside))));
        };
        for _ in 0..=crate::widgets::CASCADE_DEPTH {
            pass();
        }
        // With `--hover` the view sees the pointer resting there ([`Marker`]); a tooltip opens only after it
        // waited, at the next pass after that.
        if shots.hover.is_some() {
            std::thread::sleep(HOVER_REST);
            pass();
        }
        // Each size has a renderer of its own, which has not met the marker yet.
        let pause = || std::thread::sleep(PICTURE_PAUSE);
        match arrived {
            Some(arrived) => {
                arrived.store(false, Ordering::SeqCst);
                if !wait_for_pictures(pass, || arrived.load(Ordering::SeqCst), pause, PICTURE_PASSES) {
                    eprintln!("{}: pictures still loading after {PICTURE_PASSES} layouts", path.display());
                }
            }
            None => {
                wait_for_pictures(pass, || false, pause, UNMARKED_PASSES);
            }
        }
        let theme = emulator.theme(program).unwrap_or(iced::Theme::Dark);
        let screenshot = emulator.screenshot(program, &theme, SCALE);
        save(&path, screenshot.size.width, screenshot.size.height, &screenshot.rgba)?;
        println!("{}", path.display());
        written.push(path);
    }
    Ok(written)
}

/// Lays the window out (`pass`) until the raster pictures are in (`arrived`), with a `pause` between
/// two layouts, at most `passes` times; `false` if they were not in by then (#519).
///
/// iced_wgpu decodes and uploads a picture given as bytes or a path on a thread of its own when a
/// layout first measures it, and takes it in at a later layout; the draw before leaves its place empty.
/// In a window the finished upload asks for another draw, but the emulator's renderer has a headless
/// shell that drops the request, and the emulator offers no other way to learn of it. What it does
/// offer is the order: the thread works through its jobs one after another, so once the marker
/// picture of [`Marked`], measured after the whole view, has arrived, every picture of the view has.
/// The picture's own layout then takes them all in. tiny-skia loads pictures at once: the marker is
/// there at the first layout.
fn wait_for_pictures(
    mut pass: impl FnMut(),
    arrived: impl Fn() -> bool,
    mut pause: impl FnMut(),
    passes: usize,
) -> bool {
    for done in 1..=passes {
        pass();
        if arrived() {
            return true;
        }
        if done < passes {
            pause();
        }
    }
    false
}

/// A 1×1 PNG, the marker picture of [`Marked`]: bytes, so the renderer loads it on its thread like the
/// logos.
fn marker_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    // Writing four bytes into memory cannot fail; if it did, the marker would be no picture and arrive
    // as an error, which counts as arrived as well.
    if let Ok(mut writer) = encoder.write_header() {
        let _ = writer.write_image_data(&[0, 0, 0, 0]);
        let _ = writer.finish();
    }
    bytes
}

/// The program `P` for the pictures, its view wrapped in [`Marker`] (#519): everything as `P` does,
/// and `arrived` set once the renderer holds the marker picture.
struct Marked<P> {
    program: P,
    marker: raster::Handle,
    arrived: Arc<AtomicBool>,
    /// Where the pointer rests for the view (`--hover`), whatever the emulator says.
    hover: Option<iced::Point>,
}

impl<P> Marked<P> {
    fn new(program: P, hover: Option<iced::Point>) -> Self {
        let marker = raster::Handle::from_bytes(marker_png());
        Marked { program, marker, arrived: Arc::new(AtomicBool::new(false)), hover }
    }
}

impl<P> iced::Program for Marked<P>
where
    P: iced::Program,
    P::Theme: 'static,
    P::Renderer: 'static,
{
    type State = P::State;
    type Message = P::Message;
    type Theme = P::Theme;
    type Renderer = P::Renderer;
    type Executor = P::Executor;

    fn name() -> &'static str {
        P::name()
    }

    fn settings(&self) -> iced::Settings {
        self.program.settings()
    }

    fn window(&self) -> Option<iced::window::Settings> {
        self.program.window()
    }

    fn boot(&self) -> (Self::State, iced::Task<Self::Message>) {
        self.program.boot()
    }

    fn update(&self, state: &mut Self::State, message: Self::Message) -> iced::Task<Self::Message> {
        self.program.update(state, message)
    }

    fn view<'a>(
        &self,
        state: &'a Self::State,
        window: iced::window::Id,
    ) -> iced::Element<'a, Self::Message, Self::Theme, Self::Renderer> {
        let content = self.program.view(state, window);
        let (marker, arrived) = (self.marker.clone(), Arc::clone(&self.arrived));
        iced::Element::new(Marker { content, marker, arrived, hover: self.hover })
    }

    fn title(&self, state: &Self::State, window: iced::window::Id) -> String {
        self.program.title(state, window)
    }

    fn subscription(&self, state: &Self::State) -> iced::Subscription<Self::Message> {
        self.program.subscription(state)
    }

    fn theme(&self, state: &Self::State, window: iced::window::Id) -> Option<Self::Theme> {
        self.program.theme(state, window)
    }

    fn style(&self, state: &Self::State, theme: &Self::Theme) -> iced::theme::Style {
        self.program.style(state, theme)
    }

    fn scale_factor(&self, state: &Self::State, window: iced::window::Id) -> f32 {
        self.program.scale_factor(state, window)
    }

    fn presets(&self) -> &[iced::Preset<Self::State, Self::Message>] {
        self.program.presets()
    }
}

/// Whether `renderer` holds the picture `marker`; asking makes it load the picture. The programs of
/// `iced::application` do not name their renderer, so it is asked as the one the apps draw with,
/// `iced::Renderer`; another renderer cannot be asked and counts as holding it (no waiting).
fn marker_arrived<Renderer: 'static>(renderer: &Renderer, marker: &raster::Handle) -> bool {
    use raster::Renderer as _;
    let renderer: &dyn std::any::Any = renderer;
    let Some(renderer) = renderer.downcast_ref::<iced::Renderer>() else { return true };
    #[cfg(test)]
    tests::drawn_by(renderer);
    renderer.measure_image(marker).is_some()
}

/// The view of [`Marked`]: `content` as it is – same size, layout, state and tree, every call passed
/// on – and after its layout the question whether the renderer holds the `marker` picture yet. The
/// first question asks the renderer to load it, after the pictures the content's layout asked for. With
/// `hover` the content sees the pointer resting there in every update and draw (issue #1054): the emulator
/// draws its picture without a pointer, so a tooltip or a hover surface would never show.
struct Marker<'a, Message, Theme, Renderer> {
    content: iced::Element<'a, Message, Theme, Renderer>,
    marker: raster::Handle,
    arrived: Arc<AtomicBool>,
    hover: Option<iced::Point>,
}

impl<Message, Theme, Renderer> Marker<'_, Message, Theme, Renderer> {
    /// The pointer as the content sees it: resting at `hover` when one is given.
    fn cursor(&self, cursor: mouse::Cursor) -> mouse::Cursor {
        self.hover.map_or(cursor, mouse::Cursor::Available)
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Marker<'_, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer + 'static,
{
    fn size(&self) -> Size<iced::Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<iced::Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let node = self.content.as_widget_mut().layout(tree, renderer, limits);
        if marker_arrived(renderer, &self.marker) {
            self.arrived.store(true, Ordering::SeqCst);
        }
        node
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        let cursor = self.cursor(cursor);
        self.content.as_widget().draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &iced::Rectangle,
    ) {
        let cursor = self.cursor(cursor);
        self.content.as_widget_mut().update(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &iced::Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let cursor = self.cursor(cursor);
        self.content.as_widget().mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &iced::Rectangle,
        translation: iced::Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(tree, layout, renderer, viewport, translation)
    }
}

/// Runs the emulator's events until the program has been quiet for `QUIET` (300 ms) after booting, or
/// `LIMIT`, 10 s has passed (noted on stderr for the picture `path`).
fn settle<P>(program: &P, emulator: &mut Emulator<P>, receiver: &mut mpsc::Receiver<emulator::Event<P>>, path: &Path)
where
    P: iced::Program + 'static,
{
    let started = Instant::now();
    let mut ready = false;
    let mut last = Instant::now();
    loop {
        if started.elapsed() >= LIMIT {
            eprintln!("{}: not settled after {} s", path.display(), LIMIT.as_secs());
            return;
        }
        match receiver.try_recv() {
            Ok(event) => {
                match event {
                    emulator::Event::Action(action) => emulator.perform(program, action),
                    emulator::Event::Ready => ready = true,
                    // No instructions are run, so none can fail.
                    emulator::Event::Failed(_) => {}
                }
                last = Instant::now();
            }
            // The runtime is gone: nothing more will come.
            Err(TryRecvError::Closed) => return,
            Err(TryRecvError::Empty) if ready && last.elapsed() >= QUIET => return,
            Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(2)),
        }
    }
}

/// Writes the RGBA pixels `rgba` of a `width` × `height` picture as a PNG at `path`.
fn save(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), ShotError> {
    let file = File::create(path).map_err(|source| ShotError::Write { path: path.to_owned(), source })?;
    let encode = |source| ShotError::Encode { path: path.to_owned(), source };
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(encode)?;
    writer.write_image_data(rgba).map_err(encode)?;
    writer.finish().map_err(encode)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &[&str]) -> Vec<String> {
        line.iter().map(|word| (*word).to_string()).collect()
    }

    fn shots(line: &[&str]) -> Result<Option<Shots>, ShotError> {
        Shots::from_args("torrocalendar", &args(line))
    }

    #[test]
    fn without_the_flag_there_are_no_pictures() {
        assert!(matches!(shots(&["--demo", "--open", "week"]), Ok(None)));
        assert!(matches!(shots(&[]), Ok(None)));
    }

    #[test]
    fn the_flag_needs_a_folder_and_the_demo() {
        assert!(matches!(shots(&["--demo", "--shots"]), Err(ShotError::MissingValue("--shots"))));
        assert!(matches!(shots(&["--shots", "/tmp/x"]), Err(ShotError::NeedsDemo)));
        assert!(matches!(shots(&["--shots=/tmp/x"]), Err(ShotError::NeedsDemo)));
        assert!(matches!(shots(&["--demo", "--shots", "/tmp/x", "--shot-size"]), Err(ShotError::MissingValue(_))));
    }

    #[test]
    fn both_spellings_give_the_folder_and_the_eight_classes() {
        for line in [&["--demo", "--shots", "/tmp/x"][..], &["--shots=/tmp/x", "--demo"]] {
            let shots = shots(line).expect("valid").expect("asked for");
            assert_eq!(shots.dir(), Path::new("/tmp/x"));
            assert_eq!(shots.prefix, "torrocalendar");
            let classes: Vec<_> = shots.sizes.iter().map(|(class, _)| class.expect("a class")).collect();
            assert_eq!(classes, ["mini", "mini-tall", "strip", "phone", "narrow", "medium", "laptop", "wide"]);
            assert_eq!(shots.hover, None);
        }
    }

    #[test]
    fn own_sizes_replace_the_classes() {
        let shots = shots(&["--demo", "--shots", "d", "--shot-size", "40x30", "--shot-size=4096x1"])
            .expect("valid")
            .expect("asked for");
        assert_eq!(shots.sizes, [(None, Size::new(40.0, 30.0)), (None, Size::new(4096.0, 1.0))]);
        assert_eq!(shots.file(None, Size::new(40.0, 30.0)), Path::new("d/torrocalendar-40x30.png"));
    }

    /// Issue #1054: `--hover` rests the pointer for a tooltip's picture, and the file says where.
    #[test]
    fn hover_takes_a_point_and_names_the_file() {
        let hovered = shots(&["--demo", "--shots", "d", "--hover", "1500,20.5"]).expect("valid").expect("asked for");
        assert_eq!(hovered.hover, Some(iced::Point::new(1500.0, 20.5)));
        assert_eq!(hovered.prefix, "torrocalendar-1500-20-5");
        for bad in ["1500", "1500;20", "-1,2", "a,b", "5000,1", ",", "1,NaN"] {
            let result = shots(&["--demo", "--shots", "d", "--hover", bad]);
            assert!(matches!(&result, Err(ShotError::BadHover(value)) if value == bad), "{bad}: {result:?}");
        }
    }

    #[test]
    fn bad_sizes_are_refused() {
        for bad in ["0x10", "10x0", "4097x10", "10", "10x", "x10", "1.5x2", "-1x2", "10X10", "axb"] {
            let result = shots(&["--demo", "--shots", "d", "--shot-size", bad]);
            assert!(matches!(&result, Err(ShotError::BadSize(value)) if value == bad), "{bad}: {result:?}");
        }
    }

    #[test]
    fn the_prefix_names_the_view_in_a_fixed_order() {
        let line = [
            "--appearance",
            "dark",
            "--demo",
            "--open=week",
            "--color-scheme",
            "nord",
            "--font",
            "inter",
            "--design",
            "linear",
            "--settings",
            "night",
            "--section=accounts",
            "--view",
            "mail",
            "--shots",
            "d",
        ];
        let shots = shots(&line).expect("valid").expect("asked for");
        assert_eq!(shots.prefix, "torrocalendar-mail-accounts-night-week-linear-inter-nord-dark");
        assert_eq!(shots.file(Some("wide"), Size::new(1600.0, 1000.0)), {
            Path::new("d/torrocalendar-mail-accounts-night-week-linear-inter-nord-dark-wide-1600x1000.png")
        });
    }

    /// Review of #492: the first value counts, as for the apps; windows of their own are named apart.
    #[test]
    fn the_first_value_and_the_window_name_the_files() {
        let line = ["--demo", "--shots", "a", "--open", "detail", "--shots", "b", "--open", "pr", "--chat=new"];
        let shots = Shots::from_args("torroassistant", &args(&line)).expect("valid").expect("asked for");
        assert_eq!((shots.dir(), shots.prefix.as_str()), (Path::new("a"), "torroassistant-detail-new"));
    }

    /// PR review of #492: `--setup` of the control centre is a switch without a value; it is named as
    /// one and must not take the next word as its value.
    #[test]
    fn a_switch_is_no_naming_flag() {
        for line in [&["--demo", "--shots", "d", "--setup"][..], &["--demo", "--setup", "--shots", "d"]] {
            let named = Shots::from_args("torroworkplace", &args(line)).expect("valid").expect("asked for");
            assert_eq!((named.dir(), named.prefix.as_str()), (Path::new("d"), "torroworkplace-setup"), "{line:?}");
        }
        // PR review of #492: the template dialog in the mode "Save" and the setup only while something is open.
        let saved =
            Shots::from_args("torroworkplace-template", &args(&["--demo", "--template=t", "--saved", "--shots=d"]))
                .expect("valid")
                .expect("asked for");
        assert_eq!(saved.prefix, "torroworkplace-template-t-saved");
        let open = Shots::from_args("torroworkplace", &args(&["--demo", "--setup-if-open", "--shots=d"]))
            .expect("valid")
            .expect("asked for");
        assert_eq!(open.prefix, "torroworkplace-setup-if-open");
    }

    /// PR review of #492: each size gets a process with the same words and its index; the first that
    /// fails stops the rest with its exit code.
    #[test]
    fn each_size_runs_in_a_process_of_its_own() {
        let words: Vec<OsString> = ["ui", "--demo", "--shots", "d"].into_iter().map(OsString::from).collect();
        let mut started = Vec::new();
        each_size_with(3, &words, |line| {
            started.push(line.to_vec());
            Ok(Ok(()))
        })
        .expect("all succeed");
        let want = |index: usize| {
            let mut line = words.clone();
            line.push(format!("--shot-index={index}").into());
            line
        };
        assert_eq!(started, [want(0), want(1), want(2)]);

        let mut count = 0;
        let failed = each_size_with(3, &words, |_| {
            count += 1;
            Ok(if count == 2 { Err(Some(3)) } else { Ok(()) })
        });
        assert!(matches!(failed, Err(ShotError::Size { index: 1, code: Some(3) })), "{failed:?}");
        assert_eq!(count, 2, "the third size is not started");
    }

    /// Review of #492: one size per process, an empty folder is no folder.
    #[test]
    fn an_index_keeps_one_size_and_an_empty_folder_is_refused() {
        let one = shots(&["--demo", "--shots", "d", "--shot-index=2"]).expect("valid").expect("asked for");
        assert_eq!(one.index, Some(2));
        for bad in ["8", "-1", "x"] {
            let result = shots(&["--demo", "--shots", "d", "--shot-index", bad]);
            assert!(matches!(&result, Err(ShotError::BadIndex(value)) if value == bad), "{bad}: {result:?}");
        }
        assert!(matches!(shots(&["--demo", "--shots="]), Err(ShotError::MissingValue("--shots"))));
    }

    #[test]
    fn the_prefix_is_safe_in_a_file_name() {
        let shots = Shots::from_args("torroassistant", &args(&["--demo", "--shots", "d", "--open", "bot:Ab/c d"]))
            .expect("valid")
            .expect("asked for");
        assert_eq!(shots.prefix, "torroassistant-bot--b-c-d");
    }

    #[derive(Debug, Clone)]
    enum Never {}

    /// #519: the layouts stop once the pictures are in, with a pause between two, and give up after
    /// the limit.
    #[test]
    fn the_layouts_wait_for_the_pictures_and_give_up_at_the_limit() {
        use std::cell::Cell;
        let (passes, pauses) = (Cell::new(0), Cell::new(0));
        let arrived = wait_for_pictures(
            || passes.set(passes.get() + 1),
            || passes.get() >= 3,
            || pauses.set(pauses.get() + 1),
            10,
        );
        assert!(arrived);
        assert_eq!((passes.get(), pauses.get()), (3, 2));

        let (passes, pauses) = (Cell::new(0), Cell::new(0));
        let arrived = wait_for_pictures(|| passes.set(passes.get() + 1), || false, || pauses.set(pauses.get() + 1), 4);
        assert!(!arrived);
        assert_eq!((passes.get(), pauses.get()), (4, 3), "no pause after the last layout");
    }

    /// #519: the marker is a picture the renderer can load, so it arrives instead of failing.
    #[test]
    fn the_marker_is_a_picture_of_one_pixel() {
        let decoder = png::Decoder::new(io::Cursor::new(marker_png()));
        let reader = decoder.read_info().expect("a png");
        assert_eq!((reader.info().width, reader.info().height), (1, 1));
    }

    /// The renderer the last [`Marked`] view was laid out with, by its name (`wgpu`, `tiny-skia`).
    static DRAWN_BY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

    /// Notes the renderer for [`DRAWN_BY`]; called by [`marker_arrived`], so the test needs no
    /// renderer – and no GPU set up – of its own.
    pub(super) fn drawn_by(renderer: &iced::Renderer) {
        use iced::advanced::renderer::Headless as _;
        let mut name = DRAWN_BY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if name.is_none() {
            *name = Some(renderer.name());
        }
    }

    /// A program rendered without a window (#492): one picture at twice the size. #519: a picture given
    /// as bytes – loaded by iced_wgpu on a thread of its own, like the senders' logos – is in it, and
    /// cut round with wgpu (tiny-skia, without a GPU, ignores `border_radius` on pictures). One test,
    /// so the test binary sets up no more GPUs than before: the Vulkan loader can crash when threads
    /// set them up at the same moment.
    #[test]
    fn a_program_is_rendered_to_a_picture_without_a_window() {
        use iced::widget::{container, image};

        const FILL: iced::Color = iced::Color::from_rgb8(0x33, 0x99, 0xcc);
        const DOT: [u8; 3] = [0xe0, 0x40, 0x30];
        // Large enough that decoding takes a moment: without waiting, the picture is missed.
        let edge = 600;
        let mut png_bytes = Vec::new();
        ::image::RgbImage::from_pixel(edge, edge, ::image::Rgb(DOT))
            .write_to(&mut io::Cursor::new(&mut png_bytes), ::image::ImageFormat::Png)
            .expect("a png");
        let picture = image::Handle::from_bytes(png_bytes);
        fn view(picture: &image::Handle) -> iced::Element<'_, Never> {
            container(image(picture.clone()).width(40).height(40).border_radius(20))
                .center(iced::Fill)
                .style(|_| container::Style::default().background(FILL))
                .into()
        }
        let application =
            iced::application(move || picture.clone(), |_: &mut image::Handle, _: Never| iced::Task::none(), view);
        let dir = std::env::temp_dir().join(format!("torro-gui-shots-{}", std::process::id()));
        let line = args(&["--demo", "--shots", dir.to_str().expect("utf-8 temp dir"), "--shot-size", "60x60"]);
        let shots = Shots::from_args("test", &line).expect("valid").expect("asked for");

        run(application, Some(&shots)).expect("written");

        let decoder = png::Decoder::new(io::BufReader::new(File::open(dir.join("test-60x60.png")).expect("open")));
        let mut reader = decoder.read_info().expect("a png");
        let mut pixels = vec![0; reader.output_buffer_size().expect("a size")];
        let info = reader.next_frame(&mut pixels).expect("a frame");
        assert_eq!((info.width, info.height, info.color_type), (120, 120, png::ColorType::Rgba));
        let at = |x: usize, y: usize| {
            let start = (y * 120 + x) * 4;
            [pixels[start], pixels[start + 1], pixels[start + 2], pixels[start + 3]]
        };
        let near = |got: [u8; 4], want: [u8; 3]| {
            got.iter().zip(want.iter().chain(&[0xff])).all(|(got, want)| got.abs_diff(*want) <= 3)
        };
        let back = [0x33, 0x99, 0xcc];
        assert!(near(at(5, 5), back), "the background: {:?}", at(5, 5));
        assert!(near(at(60, 60), DOT), "the picture is in the middle: {:?}", at(60, 60));
        let renderer = DRAWN_BY.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        if renderer.as_deref().is_some_and(|name| name.starts_with("wgpu")) {
            // The picture spans 20..100; its corner lies outside the circle, the middle of its edge not.
            assert!(near(at(23, 23), back), "the corner is cut away: {:?}", at(23, 23));
            assert!(near(at(60, 22), DOT), "the edge's middle stays: {:?}", at(60, 22));
        }
        std::fs::remove_dir_all(&dir).expect("clean up");
    }
}
