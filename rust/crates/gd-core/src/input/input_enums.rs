//! Port of `core/input/input_enums.h`: the input enums (event types, joypad axes and
//! buttons, hats, MIDI messages, mouse buttons and masks).
//!
//! A C++ `enum class` holds any value of its underlying `int`, not only its enumerators:
//! combined masks (`MouseButtonMask::LEFT | MouseButtonMask::RIGHT`), button indices up to
//! `JoyButton::MAX`, MIDI status nibbles... So each enum is a `#[repr(transparent)]` `i32`
//! newtype with associated constants (as `InlineAlignment`, core/math/math_defs), named
//! after ADR-0005 (`MouseButton::MB_XBUTTON1` → `MouseButton::MbXbutton1`). The default
//! value is 0, as for a value-initialized enum.
// @godot-unit: core/input/input_enums

/// `enum class InputEventType`.
// @godot-symbol: InputEventType
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InputEventType(pub i32);

impl InputEventType {
    // @godot-symbol: InputEventType::INVALID
    pub const Invalid: Self = Self(-1);
    // @godot-symbol: InputEventType::KEY
    pub const Key: Self = Self(Self::Invalid.0 + 1);
    // @godot-symbol: InputEventType::MOUSE_BUTTON
    pub const MouseButton: Self = Self(Self::Key.0 + 1);
    // @godot-symbol: InputEventType::MOUSE_MOTION
    pub const MouseMotion: Self = Self(Self::MouseButton.0 + 1);
    // @godot-symbol: InputEventType::JOY_MOTION
    pub const JoyMotion: Self = Self(Self::MouseMotion.0 + 1);
    // @godot-symbol: InputEventType::JOY_BUTTON
    pub const JoyButton: Self = Self(Self::JoyMotion.0 + 1);
    // @godot-symbol: InputEventType::SCREEN_TOUCH
    pub const ScreenTouch: Self = Self(Self::JoyButton.0 + 1);
    // @godot-symbol: InputEventType::SCREEN_DRAG
    pub const ScreenDrag: Self = Self(Self::ScreenTouch.0 + 1);
    // @godot-symbol: InputEventType::MAGNIFY_GESTURE
    pub const MagnifyGesture: Self = Self(Self::ScreenDrag.0 + 1);
    // @godot-symbol: InputEventType::PAN_GESTURE
    pub const PanGesture: Self = Self(Self::MagnifyGesture.0 + 1);
    // @godot-symbol: InputEventType::MIDI
    pub const Midi: Self = Self(Self::PanGesture.0 + 1);
    // @godot-symbol: InputEventType::SHORTCUT
    pub const Shortcut: Self = Self(Self::Midi.0 + 1);
    // @godot-symbol: InputEventType::ACTION
    pub const Action: Self = Self(Self::Shortcut.0 + 1);
    // @godot-symbol: InputEventType::MAX
    pub const Max: Self = Self(Self::Action.0 + 1);
}

/// `enum class HatDir`.
// @godot-symbol: HatDir
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HatDir(pub i32);

impl HatDir {
    // @godot-symbol: HatDir::UP
    pub const Up: Self = Self(0);
    // @godot-symbol: HatDir::RIGHT
    pub const Right: Self = Self(1);
    // @godot-symbol: HatDir::DOWN
    pub const Down: Self = Self(2);
    // @godot-symbol: HatDir::LEFT
    pub const Left: Self = Self(3);
    // @godot-symbol: HatDir::MAX
    pub const Max: Self = Self(4);
}

/// `enum class HatMask`.
// @godot-symbol: HatMask
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HatMask(pub i32);

impl HatMask {
    // @godot-symbol: HatMask::CENTER
    pub const Center: Self = Self(0);
    // @godot-symbol: HatMask::UP
    pub const Up: Self = Self(1);
    // @godot-symbol: HatMask::RIGHT
    pub const Right: Self = Self(2);
    // @godot-symbol: HatMask::DOWN
    pub const Down: Self = Self(4);
    // @godot-symbol: HatMask::LEFT
    pub const Left: Self = Self(8);
}

/// `enum class JoyAxis`.
// @godot-symbol: JoyAxis
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JoyAxis(pub i32);

impl JoyAxis {
    // @godot-symbol: JoyAxis::INVALID
    pub const Invalid: Self = Self(-1);
    // @godot-symbol: JoyAxis::LEFT_X
    pub const LeftX: Self = Self(0);
    // @godot-symbol: JoyAxis::LEFT_Y
    pub const LeftY: Self = Self(1);
    // @godot-symbol: JoyAxis::RIGHT_X
    pub const RightX: Self = Self(2);
    // @godot-symbol: JoyAxis::RIGHT_Y
    pub const RightY: Self = Self(3);
    // @godot-symbol: JoyAxis::TRIGGER_LEFT
    pub const TriggerLeft: Self = Self(4);
    // @godot-symbol: JoyAxis::TRIGGER_RIGHT
    pub const TriggerRight: Self = Self(5);
    // @godot-symbol: JoyAxis::SDL_MAX
    pub const SdlMax: Self = Self(6);
    // OpenVR supports up to 5 Joysticks making a total of 10 axes.
    // @godot-symbol: JoyAxis::MAX
    pub const Max: Self = Self(10);
}

/// `enum class JoyButton`.
// @godot-symbol: JoyButton
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JoyButton(pub i32);

impl JoyButton {
    // @godot-symbol: JoyButton::INVALID
    pub const Invalid: Self = Self(-1);
    // @godot-symbol: JoyButton::A
    pub const A: Self = Self(0);
    // @godot-symbol: JoyButton::B
    pub const B: Self = Self(1);
    // @godot-symbol: JoyButton::X
    pub const X: Self = Self(2);
    // @godot-symbol: JoyButton::Y
    pub const Y: Self = Self(3);
    // @godot-symbol: JoyButton::BACK
    pub const Back: Self = Self(4);
    // @godot-symbol: JoyButton::GUIDE
    pub const Guide: Self = Self(5);
    // @godot-symbol: JoyButton::START
    pub const Start: Self = Self(6);
    // @godot-symbol: JoyButton::LEFT_STICK
    pub const LeftStick: Self = Self(7);
    // @godot-symbol: JoyButton::RIGHT_STICK
    pub const RightStick: Self = Self(8);
    // @godot-symbol: JoyButton::LEFT_SHOULDER
    pub const LeftShoulder: Self = Self(9);
    // @godot-symbol: JoyButton::RIGHT_SHOULDER
    pub const RightShoulder: Self = Self(10);
    // @godot-symbol: JoyButton::DPAD_UP
    pub const DpadUp: Self = Self(11);
    // @godot-symbol: JoyButton::DPAD_DOWN
    pub const DpadDown: Self = Self(12);
    // @godot-symbol: JoyButton::DPAD_LEFT
    pub const DpadLeft: Self = Self(13);
    // @godot-symbol: JoyButton::DPAD_RIGHT
    pub const DpadRight: Self = Self(14);
    // @godot-symbol: JoyButton::MISC1
    pub const Misc1: Self = Self(15);
    // @godot-symbol: JoyButton::PADDLE1
    pub const Paddle1: Self = Self(16);
    // @godot-symbol: JoyButton::PADDLE2
    pub const Paddle2: Self = Self(17);
    // @godot-symbol: JoyButton::PADDLE3
    pub const Paddle3: Self = Self(18);
    // @godot-symbol: JoyButton::PADDLE4
    pub const Paddle4: Self = Self(19);
    // @godot-symbol: JoyButton::TOUCHPAD
    pub const Touchpad: Self = Self(20);
    // @godot-symbol: JoyButton::MISC2
    pub const Misc2: Self = Self(21);
    // @godot-symbol: JoyButton::MISC3
    pub const Misc3: Self = Self(22);
    // @godot-symbol: JoyButton::MISC4
    pub const Misc4: Self = Self(23);
    // @godot-symbol: JoyButton::MISC5
    pub const Misc5: Self = Self(24);
    // @godot-symbol: JoyButton::MISC6
    pub const Misc6: Self = Self(25);
    // @godot-symbol: JoyButton::SDL_MAX
    pub const SdlMax: Self = Self(26);
    // Android supports up to 36 buttons. DirectInput supports up to 128 buttons.
    // @godot-symbol: JoyButton::MAX
    pub const Max: Self = Self(128);
}

/// `enum class MIDIMessage`.
// @godot-symbol: MIDIMessage
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MIDIMessage(pub i32);

impl MIDIMessage {
    // @godot-symbol: MIDIMessage::NONE
    pub const None: Self = Self(0);
    // @godot-symbol: MIDIMessage::NOTE_OFF
    pub const NoteOff: Self = Self(0x8);
    // @godot-symbol: MIDIMessage::NOTE_ON
    pub const NoteOn: Self = Self(0x9);
    // @godot-symbol: MIDIMessage::AFTERTOUCH
    pub const Aftertouch: Self = Self(0xA);
    // @godot-symbol: MIDIMessage::CONTROL_CHANGE
    pub const ControlChange: Self = Self(0xB);
    // @godot-symbol: MIDIMessage::PROGRAM_CHANGE
    pub const ProgramChange: Self = Self(0xC);
    // @godot-symbol: MIDIMessage::CHANNEL_PRESSURE
    pub const ChannelPressure: Self = Self(0xD);
    // @godot-symbol: MIDIMessage::PITCH_BEND
    pub const PitchBend: Self = Self(0xE);
    // @godot-symbol: MIDIMessage::SYSTEM_EXCLUSIVE
    pub const SystemExclusive: Self = Self(0xF0);
    // @godot-symbol: MIDIMessage::QUARTER_FRAME
    pub const QuarterFrame: Self = Self(0xF1);
    // @godot-symbol: MIDIMessage::SONG_POSITION_POINTER
    pub const SongPositionPointer: Self = Self(0xF2);
    // @godot-symbol: MIDIMessage::SONG_SELECT
    pub const SongSelect: Self = Self(0xF3);
    // @godot-symbol: MIDIMessage::TUNE_REQUEST
    pub const TuneRequest: Self = Self(0xF6);
    // @godot-symbol: MIDIMessage::TIMING_CLOCK
    pub const TimingClock: Self = Self(0xF8);
    // @godot-symbol: MIDIMessage::START
    pub const Start: Self = Self(0xFA);
    // @godot-symbol: MIDIMessage::CONTINUE
    pub const Continue: Self = Self(0xFB);
    // @godot-symbol: MIDIMessage::STOP
    pub const Stop: Self = Self(0xFC);
    // @godot-symbol: MIDIMessage::ACTIVE_SENSING
    pub const ActiveSensing: Self = Self(0xFE);
    // @godot-symbol: MIDIMessage::SYSTEM_RESET
    pub const SystemReset: Self = Self(0xFF);
}

/// `enum class MouseButton`.
// @godot-symbol: MouseButton
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MouseButton(pub i32);

impl MouseButton {
    // @godot-symbol: MouseButton::NONE
    pub const None: Self = Self(0);
    // @godot-symbol: MouseButton::LEFT
    pub const Left: Self = Self(1);
    // @godot-symbol: MouseButton::RIGHT
    pub const Right: Self = Self(2);
    // @godot-symbol: MouseButton::MIDDLE
    pub const Middle: Self = Self(3);
    // @godot-symbol: MouseButton::WHEEL_UP
    pub const WheelUp: Self = Self(4);
    // @godot-symbol: MouseButton::WHEEL_DOWN
    pub const WheelDown: Self = Self(5);
    // @godot-symbol: MouseButton::WHEEL_LEFT
    pub const WheelLeft: Self = Self(6);
    // @godot-symbol: MouseButton::WHEEL_RIGHT
    pub const WheelRight: Self = Self(7);
    // "XBUTTON1" is a reserved word on Windows.
    // @godot-symbol: MouseButton::MB_XBUTTON1
    pub const MbXbutton1: Self = Self(8);
    // "XBUTTON2" is a reserved word on Windows.
    // @godot-symbol: MouseButton::MB_XBUTTON2
    pub const MbXbutton2: Self = Self(9);
}

/// `enum class MouseButtonMask`.
// @godot-symbol: MouseButtonMask
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MouseButtonMask(pub i32);

impl MouseButtonMask {
    // @godot-symbol: MouseButtonMask::NONE
    pub const None: Self = Self(0);
    // @godot-symbol: MouseButtonMask::LEFT
    pub const Left: Self = Self(1 << (MouseButton::Left.0 - 1));
    // @godot-symbol: MouseButtonMask::RIGHT
    pub const Right: Self = Self(1 << (MouseButton::Right.0 - 1));
    // @godot-symbol: MouseButtonMask::MIDDLE
    pub const Middle: Self = Self(1 << (MouseButton::Middle.0 - 1));
    // @godot-symbol: MouseButtonMask::MB_XBUTTON1
    pub const MbXbutton1: Self = Self(1 << (MouseButton::MbXbutton1.0 - 1));
    // @godot-symbol: MouseButtonMask::MB_XBUTTON2
    pub const MbXbutton2: Self = Self(1 << (MouseButton::MbXbutton2.0 - 1));
}
/// `1 << ((int)p_button - 1)`, or `MouseButtonMask::NONE` with an error for
/// `MouseButton::NONE`. The shift is done as the reference build does (`wrapping_shl`,
/// ADR-0016: an `int` shifted out of range).
// @godot-symbol: mouse_button_to_mask(MouseButton)
#[inline]
pub fn mouse_button_to_mask(button: MouseButton) -> MouseButtonMask {
    crate::err_fail_cond_v!(
        button == MouseButton::None => "p_button == MouseButton::NONE",
        MouseButtonMask::None => "MouseButtonMask::NONE"
    );

    MouseButtonMask(1i32.wrapping_shl(button.0.wrapping_sub(1) as u32))
}

impl core::ops::BitOr for MouseButtonMask {
    type Output = MouseButtonMask;
    /// `static_cast<MouseButtonMask>(static_cast<int>(p_a) | static_cast<int>(p_b))`.
    // @godot-symbol: operator|(MouseButtonMask, MouseButtonMask)
    #[inline]
    fn bitor(self, b: MouseButtonMask) -> MouseButtonMask {
        MouseButtonMask(self.0 | b.0)
    }
}

impl core::ops::BitOrAssign for MouseButtonMask {
    /// `p_a = p_a | p_b` (the C++ operator also returns `p_a`; a Rust compound assignment
    /// has no value).
    // @godot-symbol: operator|=(MouseButtonMask &, MouseButtonMask)
    #[inline]
    fn bitor_assign(&mut self, b: MouseButtonMask) {
        *self = *self | b;
    }
}
