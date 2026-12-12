//! Port of `core/templates/pass_func.h`: the `PASS*` macros, which define methods that
//! forward their arguments to the same method of `PASSBASE` (a macro the user defines; the
//! engine's only user, renderer_scene_cull.h, forwards to its `scene_render` member).
//!
//! Rust: the macro names are the C++ ones in lower case (ADR-0014 §1), invoked inside an
//! `impl` block; `PASSBASE` is their first argument, the field to forward to:
//! `pass1!(scene_render => voxel_gi_set_quality, VoxelGIQuality);` defines
//! `pub fn voxel_gi_set_quality(&mut self, arg1: VoxelGIQuality)` calling
//! `self.scene_render.voxel_gi_set_quality(arg1)`. A `C` suffix gives a `&self` method (C++
//! `const`), an `R` one returns the result of the forwarded call, its return type first as
//! in C++: `pass0r!(scene_render => RID, sky_allocate);`.
// @godot-unit: core/templates/pass_func

/// `#define PASS0R(m_r, m_name)`.
// @godot-symbol: #define PASS0R
#[macro_export]
macro_rules! pass0r {
    ($base:ident => $r:ty, $name:ident $(,)?) => {
        pub fn $name(&mut self) -> $r {
            self.$base.$name()
        }
    };
}

/// `#define PASS0RC(m_r, m_name)`.
// @godot-symbol: #define PASS0RC
#[macro_export]
macro_rules! pass0rc {
    ($base:ident => $r:ty, $name:ident $(,)?) => {
        pub fn $name(&self) -> $r {
            self.$base.$name()
        }
    };
}

/// `#define PASS1R(m_r, m_name, m_type1)`.
// @godot-symbol: #define PASS1R
#[macro_export]
macro_rules! pass1r {
    ($base:ident => $r:ty, $name:ident, $t1:ty $(,)?) => {
        pub fn $name(&mut self, arg1: $t1) -> $r {
            self.$base.$name(arg1)
        }
    };
}

/// `#define PASS1RC(m_r, m_name, m_type1)`.
// @godot-symbol: #define PASS1RC
#[macro_export]
macro_rules! pass1rc {
    ($base:ident => $r:ty, $name:ident, $t1:ty $(,)?) => {
        pub fn $name(&self, arg1: $t1) -> $r {
            self.$base.$name(arg1)
        }
    };
}

/// `#define PASS2R(m_r, m_name, m_type1, m_type2)`.
// @godot-symbol: #define PASS2R
#[macro_export]
macro_rules! pass2r {
    ($base:ident => $r:ty, $name:ident, $t1:ty, $t2:ty $(,)?) => {
        pub fn $name(&mut self, arg1: $t1, arg2: $t2) -> $r {
            self.$base.$name(arg1, arg2)
        }
    };
}

/// `#define PASS2RC(m_r, m_name, m_type1, m_type2)`.
// @godot-symbol: #define PASS2RC
#[macro_export]
macro_rules! pass2rc {
    ($base:ident => $r:ty, $name:ident, $t1:ty, $t2:ty $(,)?) => {
        pub fn $name(&self, arg1: $t1, arg2: $t2) -> $r {
            self.$base.$name(arg1, arg2)
        }
    };
}

/// `#define PASS3R(m_r, m_name, m_type1, m_type2, m_type3)`.
// @godot-symbol: #define PASS3R
#[macro_export]
macro_rules! pass3r {
    ($base:ident => $r:ty, $name:ident, $t1:ty, $t2:ty, $t3:ty $(,)?) => {
        pub fn $name(&mut self, arg1: $t1, arg2: $t2, arg3: $t3) -> $r {
            self.$base.$name(arg1, arg2, arg3)
        }
    };
}

/// `#define PASS3RC(m_r, m_name, m_type1, m_type2, m_type3)`.
// @godot-symbol: #define PASS3RC
#[macro_export]
macro_rules! pass3rc {
    ($base:ident => $r:ty, $name:ident, $t1:ty, $t2:ty, $t3:ty $(,)?) => {
        pub fn $name(&self, arg1: $t1, arg2: $t2, arg3: $t3) -> $r {
            self.$base.$name(arg1, arg2, arg3)
        }
    };
}

/// `#define PASS4R(m_r, m_name, m_type1, m_type2, m_type3, m_type4)`.
// @godot-symbol: #define PASS4R
#[macro_export]
macro_rules! pass4r {
    ($base:ident => $r:ty, $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty $(,)?) => {
        pub fn $name(&mut self, arg1: $t1, arg2: $t2, arg3: $t3, arg4: $t4) -> $r {
            self.$base.$name(arg1, arg2, arg3, arg4)
        }
    };
}

/// `#define PASS4RC(m_r, m_name, m_type1, m_type2, m_type3, m_type4)`.
// @godot-symbol: #define PASS4RC
#[macro_export]
macro_rules! pass4rc {
    ($base:ident => $r:ty, $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty $(,)?) => {
        pub fn $name(&self, arg1: $t1, arg2: $t2, arg3: $t3, arg4: $t4) -> $r {
            self.$base.$name(arg1, arg2, arg3, arg4)
        }
    };
}

/// `#define PASS5R(m_r, m_name, m_type1, m_type2, m_type3, m_type4, m_type5)`.
// @godot-symbol: #define PASS5R
#[macro_export]
macro_rules! pass5r {
    ($base:ident => $r:ty, $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty $(,)?) => {
        pub fn $name(&mut self, arg1: $t1, arg2: $t2, arg3: $t3, arg4: $t4, arg5: $t5) -> $r {
            self.$base.$name(arg1, arg2, arg3, arg4, arg5)
        }
    };
}

/// `#define PASS5RC(m_r, m_name, m_type1, m_type2, m_type3, m_type4, m_type5)`.
// @godot-symbol: #define PASS5RC
#[macro_export]
macro_rules! pass5rc {
    ($base:ident => $r:ty, $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty $(,)?) => {
        pub fn $name(&self, arg1: $t1, arg2: $t2, arg3: $t3, arg4: $t4, arg5: $t5) -> $r {
            self.$base.$name(arg1, arg2, arg3, arg4, arg5)
        }
    };
}

/// `#define PASS6R(m_r, m_name, m_type1, m_type2, m_type3, m_type4, m_type5, m_type6)`.
// @godot-symbol: #define PASS6R
#[macro_export]
macro_rules! pass6r {
    ($base:ident => $r:ty, $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty, $t6:ty $(,)?) => {
        pub fn $name(
            &mut self,
            arg1: $t1,
            arg2: $t2,
            arg3: $t3,
            arg4: $t4,
            arg5: $t5,
            arg6: $t6,
        ) -> $r {
            self.$base.$name(arg1, arg2, arg3, arg4, arg5, arg6)
        }
    };
}

/// `#define PASS6RC(m_r, m_name, m_type1, m_type2, m_type3, m_type4, m_type5, m_type6)`.
// @godot-symbol: #define PASS6RC
#[macro_export]
macro_rules! pass6rc {
    ($base:ident => $r:ty, $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty, $t6:ty $(,)?) => {
        pub fn $name(
            &self,
            arg1: $t1,
            arg2: $t2,
            arg3: $t3,
            arg4: $t4,
            arg5: $t5,
            arg6: $t6,
        ) -> $r {
            self.$base.$name(arg1, arg2, arg3, arg4, arg5, arg6)
        }
    };
}

/// `#define PASS0(m_name)`.
// @godot-symbol: #define PASS0
#[macro_export]
macro_rules! pass0 {
    ($base:ident => $name:ident $(,)?) => {
        pub fn $name(&mut self) {
            self.$base.$name();
        }
    };
}

/// `#define PASS1(m_name, m_type1)`.
// @godot-symbol: #define PASS1
#[macro_export]
macro_rules! pass1 {
    ($base:ident => $name:ident, $t1:ty $(,)?) => {
        pub fn $name(&mut self, arg1: $t1) {
            self.$base.$name(arg1);
        }
    };
}

/// `#define PASS2(m_name, m_type1, m_type2)`.
// @godot-symbol: #define PASS2
#[macro_export]
macro_rules! pass2 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty $(,)?) => {
        pub fn $name(&mut self, arg1: $t1, arg2: $t2) {
            self.$base.$name(arg1, arg2);
        }
    };
}

/// `#define PASS3(m_name, m_type1, m_type2, m_type3)`.
// @godot-symbol: #define PASS3
#[macro_export]
macro_rules! pass3 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty $(,)?) => {
        pub fn $name(&mut self, arg1: $t1, arg2: $t2, arg3: $t3) {
            self.$base.$name(arg1, arg2, arg3);
        }
    };
}

/// `#define PASS4(m_name, m_type1, m_type2, m_type3, m_type4)`.
// @godot-symbol: #define PASS4
#[macro_export]
macro_rules! pass4 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty $(,)?) => {
        pub fn $name(&mut self, arg1: $t1, arg2: $t2, arg3: $t3, arg4: $t4) {
            self.$base.$name(arg1, arg2, arg3, arg4);
        }
    };
}

/// `#define PASS5(m_name, m_type1, m_type2, m_type3, m_type4, m_type5)`.
// @godot-symbol: #define PASS5
#[macro_export]
macro_rules! pass5 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty $(,)?) => {
        pub fn $name(&mut self, arg1: $t1, arg2: $t2, arg3: $t3, arg4: $t4, arg5: $t5) {
            self.$base.$name(arg1, arg2, arg3, arg4, arg5);
        }
    };
}

/// `#define PASS6(m_name, m_type1, m_type2, m_type3, m_type4, m_type5, m_type6)`.
// @godot-symbol: #define PASS6
#[macro_export]
macro_rules! pass6 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty, $t6:ty $(,)?) => {
        pub fn $name(&mut self, arg1: $t1, arg2: $t2, arg3: $t3, arg4: $t4, arg5: $t5, arg6: $t6) {
            self.$base.$name(arg1, arg2, arg3, arg4, arg5, arg6);
        }
    };
}

/// `#define PASS7(m_name, m_type1, m_type2, m_type3, m_type4, m_type5, m_type6, m_type7)`.
// @godot-symbol: #define PASS7
#[macro_export]
macro_rules! pass7 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty, $t6:ty, $t7:ty $(,)?) => {
        pub fn $name(
            &mut self,
            arg1: $t1,
            arg2: $t2,
            arg3: $t3,
            arg4: $t4,
            arg5: $t5,
            arg6: $t6,
            arg7: $t7,
        ) {
            self.$base.$name(arg1, arg2, arg3, arg4, arg5, arg6, arg7);
        }
    };
}

/// `#define PASS8(m_name, m_type1, m_type2, m_type3, m_type4, m_type5, m_type6, m_type7, m_type8)`.
// @godot-symbol: #define PASS8
#[macro_export]
macro_rules! pass8 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty, $t6:ty, $t7:ty, $t8:ty $(,)?) => {
        pub fn $name(
            &mut self,
            arg1: $t1,
            arg2: $t2,
            arg3: $t3,
            arg4: $t4,
            arg5: $t5,
            arg6: $t6,
            arg7: $t7,
            arg8: $t8,
        ) {
            self.$base
                .$name(arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8);
        }
    };
}

/// `#define PASS9(m_name, m_type1, m_type2, m_type3, m_type4, m_type5, m_type6, m_type7, m_type8, m_type9)`.
// @godot-symbol: #define PASS9
#[macro_export]
macro_rules! pass9 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty, $t6:ty, $t7:ty, $t8:ty, $t9:ty $(,)?) => {
        pub fn $name(
            &mut self,
            arg1: $t1,
            arg2: $t2,
            arg3: $t3,
            arg4: $t4,
            arg5: $t5,
            arg6: $t6,
            arg7: $t7,
            arg8: $t8,
            arg9: $t9,
        ) {
            self.$base
                .$name(arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9);
        }
    };
}

/// `#define PASS10(m_name, m_type1, m_type2, m_type3, m_type4, m_type5, m_type6, m_type7, m_type8, m_type9, m_type10)`.
// @godot-symbol: #define PASS10
#[macro_export]
macro_rules! pass10 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty, $t6:ty, $t7:ty, $t8:ty, $t9:ty, $t10:ty $(,)?) => {
        pub fn $name(
            &mut self,
            arg1: $t1,
            arg2: $t2,
            arg3: $t3,
            arg4: $t4,
            arg5: $t5,
            arg6: $t6,
            arg7: $t7,
            arg8: $t8,
            arg9: $t9,
            arg10: $t10,
        ) {
            self.$base
                .$name(arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10);
        }
    };
}

/// `#define PASS11(m_name, m_type1, m_type2, m_type3, m_type4, m_type5, m_type6, m_type7, m_type8, m_type9, m_type10, m_type11)`.
// @godot-symbol: #define PASS11
#[macro_export]
macro_rules! pass11 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty, $t6:ty, $t7:ty, $t8:ty, $t9:ty, $t10:ty, $t11:ty $(,)?) => {
        pub fn $name(
            &mut self,
            arg1: $t1,
            arg2: $t2,
            arg3: $t3,
            arg4: $t4,
            arg5: $t5,
            arg6: $t6,
            arg7: $t7,
            arg8: $t8,
            arg9: $t9,
            arg10: $t10,
            arg11: $t11,
        ) {
            self.$base.$name(
                arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11,
            );
        }
    };
}

/// `#define PASS12(m_name, m_type1, m_type2, m_type3, m_type4, m_type5, m_type6, m_type7, m_type8, m_type9, m_type10, m_type11, m_type12)`.
// @godot-symbol: #define PASS12
#[macro_export]
macro_rules! pass12 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty, $t6:ty, $t7:ty, $t8:ty, $t9:ty, $t10:ty, $t11:ty, $t12:ty $(,)?) => {
        pub fn $name(
            &mut self,
            arg1: $t1,
            arg2: $t2,
            arg3: $t3,
            arg4: $t4,
            arg5: $t5,
            arg6: $t6,
            arg7: $t7,
            arg8: $t8,
            arg9: $t9,
            arg10: $t10,
            arg11: $t11,
            arg12: $t12,
        ) {
            self.$base.$name(
                arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11, arg12,
            );
        }
    };
}

/// `#define PASS13(m_name, m_type1, m_type2, m_type3, m_type4, m_type5, m_type6, m_type7, m_type8, m_type9, m_type10, m_type11, m_type12, m_type13)`.
// @godot-symbol: #define PASS13
#[macro_export]
macro_rules! pass13 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty, $t6:ty, $t7:ty, $t8:ty, $t9:ty, $t10:ty, $t11:ty, $t12:ty, $t13:ty $(,)?) => {
        pub fn $name(
            &mut self,
            arg1: $t1,
            arg2: $t2,
            arg3: $t3,
            arg4: $t4,
            arg5: $t5,
            arg6: $t6,
            arg7: $t7,
            arg8: $t8,
            arg9: $t9,
            arg10: $t10,
            arg11: $t11,
            arg12: $t12,
            arg13: $t13,
        ) {
            self.$base.$name(
                arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11, arg12, arg13,
            );
        }
    };
}

/// `#define PASS14(m_name, m_type1, m_type2, m_type3, m_type4, m_type5, m_type6, m_type7, m_type8, m_type9, m_type10, m_type11, m_type12, m_type13, m_type14)`.
// @godot-symbol: #define PASS14
#[macro_export]
macro_rules! pass14 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty, $t6:ty, $t7:ty, $t8:ty, $t9:ty, $t10:ty, $t11:ty, $t12:ty, $t13:ty, $t14:ty $(,)?) => {
        pub fn $name(
            &mut self,
            arg1: $t1,
            arg2: $t2,
            arg3: $t3,
            arg4: $t4,
            arg5: $t5,
            arg6: $t6,
            arg7: $t7,
            arg8: $t8,
            arg9: $t9,
            arg10: $t10,
            arg11: $t11,
            arg12: $t12,
            arg13: $t13,
            arg14: $t14,
        ) {
            self.$base.$name(
                arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11, arg12, arg13,
                arg14,
            );
        }
    };
}

/// `#define PASS15(m_name, m_type1, m_type2, m_type3, m_type4, m_type5, m_type6, m_type7, m_type8, m_type9, m_type10, m_type11, m_type12, m_type13, m_type14, m_type15)`.
// @godot-symbol: #define PASS15
#[macro_export]
macro_rules! pass15 {
    ($base:ident => $name:ident, $t1:ty, $t2:ty, $t3:ty, $t4:ty, $t5:ty, $t6:ty, $t7:ty, $t8:ty, $t9:ty, $t10:ty, $t11:ty, $t12:ty, $t13:ty, $t14:ty, $t15:ty $(,)?) => {
        pub fn $name(
            &mut self,
            arg1: $t1,
            arg2: $t2,
            arg3: $t3,
            arg4: $t4,
            arg5: $t5,
            arg6: $t6,
            arg7: $t7,
            arg8: $t8,
            arg9: $t9,
            arg10: $t10,
            arg11: $t11,
            arg12: $t12,
            arg13: $t13,
            arg14: $t14,
            arg15: $t15,
        ) {
            self.$base.$name(
                arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11, arg12, arg13,
                arg14, arg15,
            );
        }
    };
}

/// `#define PASS1C(m_name, m_type1)`.
// @godot-symbol: #define PASS1C
#[macro_export]
macro_rules! pass1c {
    ($base:ident => $name:ident, $t1:ty $(,)?) => {
        pub fn $name(&self, arg1: $t1) {
            self.$base.$name(arg1);
        }
    };
}

/// `#define PASS2C(m_name, m_type1, m_type2)`.
// @godot-symbol: #define PASS2C
#[macro_export]
macro_rules! pass2c {
    ($base:ident => $name:ident, $t1:ty, $t2:ty $(,)?) => {
        pub fn $name(&self, arg1: $t1, arg2: $t2) {
            self.$base.$name(arg1, arg2);
        }
    };
}
