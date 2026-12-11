//! Parity tests for unit core/input/input_enums.
//! Goldens: port/golden/core__input__input_enums/ from the standalone C++ oracle
//! port/oracle/standalone/core__input__input_enums.cpp.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/input/input_enums

use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::input::input_enums::*;
use gd_parity::{Value, as_int, as_list, as_string, as_u64, golden};
use std::sync::Mutex;

const UNIT: &str = "core/input/input_enums";

fn rows(case: &str) -> Vec<Value> {
    as_list(&golden(UNIT, case)["value"]).clone()
}

#[test]
fn enumerators_match_cpp() {
    let got: Vec<(&str, i32)> = vec![
        ("InputEventType::INVALID", InputEventType::Invalid.0),
        ("InputEventType::KEY", InputEventType::Key.0),
        (
            "InputEventType::MOUSE_BUTTON",
            InputEventType::MouseButton.0,
        ),
        (
            "InputEventType::MOUSE_MOTION",
            InputEventType::MouseMotion.0,
        ),
        ("InputEventType::JOY_MOTION", InputEventType::JoyMotion.0),
        ("InputEventType::JOY_BUTTON", InputEventType::JoyButton.0),
        (
            "InputEventType::SCREEN_TOUCH",
            InputEventType::ScreenTouch.0,
        ),
        ("InputEventType::SCREEN_DRAG", InputEventType::ScreenDrag.0),
        (
            "InputEventType::MAGNIFY_GESTURE",
            InputEventType::MagnifyGesture.0,
        ),
        ("InputEventType::PAN_GESTURE", InputEventType::PanGesture.0),
        ("InputEventType::MIDI", InputEventType::Midi.0),
        ("InputEventType::SHORTCUT", InputEventType::Shortcut.0),
        ("InputEventType::ACTION", InputEventType::Action.0),
        ("InputEventType::MAX", InputEventType::Max.0),
        ("HatDir::UP", HatDir::Up.0),
        ("HatDir::RIGHT", HatDir::Right.0),
        ("HatDir::DOWN", HatDir::Down.0),
        ("HatDir::LEFT", HatDir::Left.0),
        ("HatDir::MAX", HatDir::Max.0),
        ("HatMask::CENTER", HatMask::Center.0),
        ("HatMask::UP", HatMask::Up.0),
        ("HatMask::RIGHT", HatMask::Right.0),
        ("HatMask::DOWN", HatMask::Down.0),
        ("HatMask::LEFT", HatMask::Left.0),
        ("JoyAxis::INVALID", JoyAxis::Invalid.0),
        ("JoyAxis::LEFT_X", JoyAxis::LeftX.0),
        ("JoyAxis::LEFT_Y", JoyAxis::LeftY.0),
        ("JoyAxis::RIGHT_X", JoyAxis::RightX.0),
        ("JoyAxis::RIGHT_Y", JoyAxis::RightY.0),
        ("JoyAxis::TRIGGER_LEFT", JoyAxis::TriggerLeft.0),
        ("JoyAxis::TRIGGER_RIGHT", JoyAxis::TriggerRight.0),
        ("JoyAxis::SDL_MAX", JoyAxis::SdlMax.0),
        ("JoyAxis::MAX", JoyAxis::Max.0),
        ("JoyButton::INVALID", JoyButton::Invalid.0),
        ("JoyButton::A", JoyButton::A.0),
        ("JoyButton::B", JoyButton::B.0),
        ("JoyButton::X", JoyButton::X.0),
        ("JoyButton::Y", JoyButton::Y.0),
        ("JoyButton::BACK", JoyButton::Back.0),
        ("JoyButton::GUIDE", JoyButton::Guide.0),
        ("JoyButton::START", JoyButton::Start.0),
        ("JoyButton::LEFT_STICK", JoyButton::LeftStick.0),
        ("JoyButton::RIGHT_STICK", JoyButton::RightStick.0),
        ("JoyButton::LEFT_SHOULDER", JoyButton::LeftShoulder.0),
        ("JoyButton::RIGHT_SHOULDER", JoyButton::RightShoulder.0),
        ("JoyButton::DPAD_UP", JoyButton::DpadUp.0),
        ("JoyButton::DPAD_DOWN", JoyButton::DpadDown.0),
        ("JoyButton::DPAD_LEFT", JoyButton::DpadLeft.0),
        ("JoyButton::DPAD_RIGHT", JoyButton::DpadRight.0),
        ("JoyButton::MISC1", JoyButton::Misc1.0),
        ("JoyButton::PADDLE1", JoyButton::Paddle1.0),
        ("JoyButton::PADDLE2", JoyButton::Paddle2.0),
        ("JoyButton::PADDLE3", JoyButton::Paddle3.0),
        ("JoyButton::PADDLE4", JoyButton::Paddle4.0),
        ("JoyButton::TOUCHPAD", JoyButton::Touchpad.0),
        ("JoyButton::MISC2", JoyButton::Misc2.0),
        ("JoyButton::MISC3", JoyButton::Misc3.0),
        ("JoyButton::MISC4", JoyButton::Misc4.0),
        ("JoyButton::MISC5", JoyButton::Misc5.0),
        ("JoyButton::MISC6", JoyButton::Misc6.0),
        ("JoyButton::SDL_MAX", JoyButton::SdlMax.0),
        ("JoyButton::MAX", JoyButton::Max.0),
        ("MIDIMessage::NONE", MIDIMessage::None.0),
        ("MIDIMessage::NOTE_OFF", MIDIMessage::NoteOff.0),
        ("MIDIMessage::NOTE_ON", MIDIMessage::NoteOn.0),
        ("MIDIMessage::AFTERTOUCH", MIDIMessage::Aftertouch.0),
        ("MIDIMessage::CONTROL_CHANGE", MIDIMessage::ControlChange.0),
        ("MIDIMessage::PROGRAM_CHANGE", MIDIMessage::ProgramChange.0),
        (
            "MIDIMessage::CHANNEL_PRESSURE",
            MIDIMessage::ChannelPressure.0,
        ),
        ("MIDIMessage::PITCH_BEND", MIDIMessage::PitchBend.0),
        (
            "MIDIMessage::SYSTEM_EXCLUSIVE",
            MIDIMessage::SystemExclusive.0,
        ),
        ("MIDIMessage::QUARTER_FRAME", MIDIMessage::QuarterFrame.0),
        (
            "MIDIMessage::SONG_POSITION_POINTER",
            MIDIMessage::SongPositionPointer.0,
        ),
        ("MIDIMessage::SONG_SELECT", MIDIMessage::SongSelect.0),
        ("MIDIMessage::TUNE_REQUEST", MIDIMessage::TuneRequest.0),
        ("MIDIMessage::TIMING_CLOCK", MIDIMessage::TimingClock.0),
        ("MIDIMessage::START", MIDIMessage::Start.0),
        ("MIDIMessage::CONTINUE", MIDIMessage::Continue.0),
        ("MIDIMessage::STOP", MIDIMessage::Stop.0),
        ("MIDIMessage::ACTIVE_SENSING", MIDIMessage::ActiveSensing.0),
        ("MIDIMessage::SYSTEM_RESET", MIDIMessage::SystemReset.0),
        ("MouseButton::NONE", MouseButton::None.0),
        ("MouseButton::LEFT", MouseButton::Left.0),
        ("MouseButton::RIGHT", MouseButton::Right.0),
        ("MouseButton::MIDDLE", MouseButton::Middle.0),
        ("MouseButton::WHEEL_UP", MouseButton::WheelUp.0),
        ("MouseButton::WHEEL_DOWN", MouseButton::WheelDown.0),
        ("MouseButton::WHEEL_LEFT", MouseButton::WheelLeft.0),
        ("MouseButton::WHEEL_RIGHT", MouseButton::WheelRight.0),
        ("MouseButton::MB_XBUTTON1", MouseButton::MbXbutton1.0),
        ("MouseButton::MB_XBUTTON2", MouseButton::MbXbutton2.0),
        ("MouseButtonMask::NONE", MouseButtonMask::None.0),
        ("MouseButtonMask::LEFT", MouseButtonMask::Left.0),
        ("MouseButtonMask::RIGHT", MouseButtonMask::Right.0),
        ("MouseButtonMask::MIDDLE", MouseButtonMask::Middle.0),
        (
            "MouseButtonMask::MB_XBUTTON1",
            MouseButtonMask::MbXbutton1.0,
        ),
        (
            "MouseButtonMask::MB_XBUTTON2",
            MouseButtonMask::MbXbutton2.0,
        ),
    ];
    let exp: Vec<(String, i64)> = rows("enumerators")
        .iter()
        .map(|r| {
            let r = as_list(r);
            (as_string(&r[0]), as_int(&r[1]))
        })
        .collect();
    let got: Vec<(String, i64)> = got
        .into_iter()
        .map(|(n, v)| (n.to_owned(), v as i64))
        .collect();
    assert_eq!(got, exp);
}

// --- errors of mouse_button_to_mask ---------------------------------------------------------

static ERRORS: Mutex<Vec<(std::thread::ThreadId, String)>> = Mutex::new(Vec::new());

#[allow(clippy::too_many_arguments)]
fn handler(
    _ud: *mut std::ffi::c_void,
    function: &str,
    _file: &str,
    _line: i32,
    error: &str,
    message: &str,
    ed: bool,
    t: ErrorHandlerType,
) {
    ERRORS.lock().unwrap().push((
        std::thread::current().id(),
        format!("{function}|{error}|{message}|{ed}|{}", t as i64),
    ));
}

fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        CoreGlobals::print_ready.store(true, std::sync::atomic::Ordering::Relaxed);
        let h = Box::leak(Box::new(ErrorHandlerList {
            errfunc: Some(handler),
            ..Default::default()
        }));
        // SAFETY: the handler entry is leaked, so it outlives its registration.
        unsafe { add_error_handler(h) };
    });
}

/// This thread's errors since the last call.
fn take_errors() -> Vec<String> {
    let me = std::thread::current().id();
    let mut log = ERRORS.lock().unwrap();
    let (mine, rest): (Vec<_>, Vec<_>) = log.drain(..).partition(|(t, _)| *t == me);
    *log = rest;
    mine.into_iter().map(|(_, e)| e).collect()
}

#[test]
fn mouse_button_to_mask_matches_cpp() {
    install();
    let rows = rows("masks");
    assert_eq!(rows.len(), 24);
    for r in &rows {
        let r = as_list(r);
        let b = as_int(&r[0]) as i32;
        let m = mouse_button_to_mask(MouseButton(b));
        let errors = take_errors();
        let exp: Vec<String> = as_list(&r[2])
            .iter()
            .map(|c| {
                let c = as_list(c);
                format!(
                    "{}|{}|{}|{}|{}",
                    as_string(&c[1]),
                    as_string(&c[2]),
                    as_string(&c[3]),
                    gd_parity::as_bool(&c[4]),
                    as_int(&c[5])
                )
            })
            .collect();
        assert_eq!((m.0 as i64, errors), (as_int(&r[1]), exp), "button {b}");
    }
}

#[test]
fn operators_match_cpp() {
    let rows = rows("operators");
    assert_eq!(rows.len(), 81);
    for r in &rows {
        let r = as_list(r);
        let (a, b) = (
            MouseButtonMask(as_int(&r[0]) as i32),
            MouseButtonMask(as_int(&r[1]) as i32),
        );
        let mut c = a;
        c |= b;
        c |= b;
        assert_eq!(
            ((a | b).0 as i64, c.0 as i64),
            (as_int(&r[2]), as_int(&r[3])),
            "{a:?} | {b:?}"
        );
    }
}

#[test]
fn layout_matches_cpp() {
    fn row<T: Default + Copy + Into<i64>>(name: &str) -> (String, u64, u64, i64) {
        (
            name.to_owned(),
            size_of::<T>() as u64,
            align_of::<T>() as u64,
            T::default().into(),
        )
    }
    let got = vec![
        row::<W<InputEventType>>("InputEventType"),
        row::<W<HatDir>>("HatDir"),
        row::<W<HatMask>>("HatMask"),
        row::<W<JoyAxis>>("JoyAxis"),
        row::<W<JoyButton>>("JoyButton"),
        row::<W<MIDIMessage>>("MIDIMessage"),
        row::<W<MouseButton>>("MouseButton"),
        row::<W<MouseButtonMask>>("MouseButtonMask"),
    ];
    let exp: Vec<(String, u64, u64, i64)> = rows("layout")
        .iter()
        .map(|r| {
            let r = as_list(r);
            (
                as_string(&r[0]),
                as_u64(&r[1]),
                as_u64(&r[2]),
                as_int(&r[3]),
            )
        })
        .collect();
    assert_eq!(got, exp);
}

/// One of the enum newtypes, read as its `int` (`(int)m_enum()` in the oracle).
#[derive(Clone, Copy, Default)]
#[repr(transparent)]
struct W<T>(T);
macro_rules! w_into {
    ($($t:ty),*) => { $(impl From<W<$t>> for i64 { fn from(w: W<$t>) -> i64 { w.0.0 as i64 } })* };
}
w_into!(
    InputEventType,
    HatDir,
    HatMask,
    JoyAxis,
    JoyButton,
    MIDIMessage,
    MouseButton,
    MouseButtonMask
);
