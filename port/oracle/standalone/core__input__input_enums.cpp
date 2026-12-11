// Standalone C++ oracle for core/input/input_enums.
// Run: python3 port/oracle/run.py --cpp-standalone core/input/input_enums
//
// The value of every enumerator, mouse_button_to_mask() over a range of buttons (with its
// error for MouseButton::NONE; shift counts outside [0, 31] are what the reference build
// computes at run time: the buttons go through a volatile), the | and |= operators, and
// the size of the enums.

#include "port_oracle_sa.h"

#include "core/input/input_enums.h"

using namespace PortOracleSA;

static const char *U = "core/input/input_enums";

static std::vector<Val> calls;

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(""), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}

static Val take_calls() {
	Val v = enc_list(calls);
	calls.clear();
	return v;
}

#define E(m_enum, m_value) enc_list({ enc_string(#m_enum "::" #m_value), enc_int((int)m_enum::m_value) })

// Rows ["Enum::ENUMERATOR", value], in declaration order.
static Val enumerators() {
	return enc_list({
		E(InputEventType, INVALID),
		E(InputEventType, KEY),
		E(InputEventType, MOUSE_BUTTON),
		E(InputEventType, MOUSE_MOTION),
		E(InputEventType, JOY_MOTION),
		E(InputEventType, JOY_BUTTON),
		E(InputEventType, SCREEN_TOUCH),
		E(InputEventType, SCREEN_DRAG),
		E(InputEventType, MAGNIFY_GESTURE),
		E(InputEventType, PAN_GESTURE),
		E(InputEventType, MIDI),
		E(InputEventType, SHORTCUT),
		E(InputEventType, ACTION),
		E(InputEventType, MAX),
		E(HatDir, UP),
		E(HatDir, RIGHT),
		E(HatDir, DOWN),
		E(HatDir, LEFT),
		E(HatDir, MAX),
		E(HatMask, CENTER),
		E(HatMask, UP),
		E(HatMask, RIGHT),
		E(HatMask, DOWN),
		E(HatMask, LEFT),
		E(JoyAxis, INVALID),
		E(JoyAxis, LEFT_X),
		E(JoyAxis, LEFT_Y),
		E(JoyAxis, RIGHT_X),
		E(JoyAxis, RIGHT_Y),
		E(JoyAxis, TRIGGER_LEFT),
		E(JoyAxis, TRIGGER_RIGHT),
		E(JoyAxis, SDL_MAX),
		E(JoyAxis, MAX),
		E(JoyButton, INVALID),
		E(JoyButton, A),
		E(JoyButton, B),
		E(JoyButton, X),
		E(JoyButton, Y),
		E(JoyButton, BACK),
		E(JoyButton, GUIDE),
		E(JoyButton, START),
		E(JoyButton, LEFT_STICK),
		E(JoyButton, RIGHT_STICK),
		E(JoyButton, LEFT_SHOULDER),
		E(JoyButton, RIGHT_SHOULDER),
		E(JoyButton, DPAD_UP),
		E(JoyButton, DPAD_DOWN),
		E(JoyButton, DPAD_LEFT),
		E(JoyButton, DPAD_RIGHT),
		E(JoyButton, MISC1),
		E(JoyButton, PADDLE1),
		E(JoyButton, PADDLE2),
		E(JoyButton, PADDLE3),
		E(JoyButton, PADDLE4),
		E(JoyButton, TOUCHPAD),
		E(JoyButton, MISC2),
		E(JoyButton, MISC3),
		E(JoyButton, MISC4),
		E(JoyButton, MISC5),
		E(JoyButton, MISC6),
		E(JoyButton, SDL_MAX),
		E(JoyButton, MAX),
		E(MIDIMessage, NONE),
		E(MIDIMessage, NOTE_OFF),
		E(MIDIMessage, NOTE_ON),
		E(MIDIMessage, AFTERTOUCH),
		E(MIDIMessage, CONTROL_CHANGE),
		E(MIDIMessage, PROGRAM_CHANGE),
		E(MIDIMessage, CHANNEL_PRESSURE),
		E(MIDIMessage, PITCH_BEND),
		E(MIDIMessage, SYSTEM_EXCLUSIVE),
		E(MIDIMessage, QUARTER_FRAME),
		E(MIDIMessage, SONG_POSITION_POINTER),
		E(MIDIMessage, SONG_SELECT),
		E(MIDIMessage, TUNE_REQUEST),
		E(MIDIMessage, TIMING_CLOCK),
		E(MIDIMessage, START),
		E(MIDIMessage, CONTINUE),
		E(MIDIMessage, STOP),
		E(MIDIMessage, ACTIVE_SENSING),
		E(MIDIMessage, SYSTEM_RESET),
		E(MouseButton, NONE),
		E(MouseButton, LEFT),
		E(MouseButton, RIGHT),
		E(MouseButton, MIDDLE),
		E(MouseButton, WHEEL_UP),
		E(MouseButton, WHEEL_DOWN),
		E(MouseButton, WHEEL_LEFT),
		E(MouseButton, WHEEL_RIGHT),
		E(MouseButton, MB_XBUTTON1),
		E(MouseButton, MB_XBUTTON2),
		E(MouseButtonMask, NONE),
		E(MouseButtonMask, LEFT),
		E(MouseButtonMask, RIGHT),
		E(MouseButtonMask, MIDDLE),
		E(MouseButtonMask, MB_XBUTTON1),
		E(MouseButtonMask, MB_XBUTTON2),	});
}

// Rows [button, mask, errors] for buttons -2..40 and the int limits.
static Val masks() {
	volatile int buttons[] = { INT32_MIN, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 15, 16, 30, 31, 32, 33, 34, 40, 64, INT32_MAX };
	std::vector<Val> rows;
	for (size_t i = 0; i < sizeof(buttons) / sizeof(buttons[0]); i++) {
		const int b = buttons[i];
		const MouseButtonMask m = mouse_button_to_mask(MouseButton(b));
		rows.push_back(enc_list({ enc_int(b), enc_int((int)m), take_calls() }));
	}
	return enc_list(rows);
}

// Rows [a, b, a | b, a after a |= b then a |= b again].
static Val operators() {
	const int vals[] = { 0, 1, 2, 4, 3, 16, -1, INT32_MIN, INT32_MAX };
	std::vector<Val> rows;
	for (int a : vals) {
		for (int b : vals) {
			const MouseButtonMask r = MouseButtonMask(a) | MouseButtonMask(b);
			MouseButtonMask c = MouseButtonMask(a);
			c |= MouseButtonMask(b);
			c |= MouseButtonMask(b);
			rows.push_back(enc_list({ enc_int(a), enc_int(b), enc_int((int)r), enc_int((int)c) }));
		}
	}
	return enc_list(rows);
}

#define L(m_enum) enc_list({ enc_string(#m_enum), enc_uint(sizeof(m_enum)), enc_uint(alignof(m_enum)), enc_int((int)m_enum()) })

// Rows [enum, sizeof, alignof, value-initialized value].
static Val layout() {
	return enc_list({ L(InputEventType), L(HatDir), L(HatMask), L(JoyAxis), L(JoyButton), L(MIDIMessage), L(MouseButton), L(MouseButtonMask) });
}

int main() {
	write(U, "enumerators", enumerators());
	write(U, "masks", masks());
	write(U, "operators", operators());
	write(U, "layout", layout());
	return 0;
}
