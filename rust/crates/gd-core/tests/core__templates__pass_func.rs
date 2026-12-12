//! Parity tests for unit core/templates/pass_func.
//! Golden: port/golden/core__templates__pass_func/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__pass_func.cpp, generated together with this file by
//! port/tools/gen/pass_func_tests.py:
//! every PASS macro forwards to a base that logs its call and arguments.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/templates/pass_func
#![allow(
    clippy::too_many_arguments,
    clippy::useless_format,
    clippy::vec_init_then_push
)]

use gd_parity::{as_int, as_list, as_string, golden, tag};
use std::cell::RefCell;

#[derive(Default)]
struct Base {
    log: RefCell<Vec<String>>,
}

#[allow(clippy::identity_op, clippy::erasing_op)]
impl Base {
    fn pass0r(&mut self) -> i32 {
        self.log.borrow_mut().push(format!("pass0r()"));
        1000 + 0
    }
    fn pass0rc(&self) -> i32 {
        self.log.borrow_mut().push(format!("pass0rc()"));
        1000 + 0
    }
    fn pass1r(&mut self, a1: i32) -> i32 {
        self.log.borrow_mut().push(format!("pass1r({})", a1));
        2000 + a1 * 1
    }
    fn pass1rc(&self, a1: i32) -> i32 {
        self.log.borrow_mut().push(format!("pass1rc({})", a1));
        2000 + a1 * 1
    }
    fn pass2r(&mut self, a1: i32, a2: i32) -> i32 {
        self.log.borrow_mut().push(format!("pass2r({},{})", a1, a2));
        3000 + a1 * 1 + a2 * 2
    }
    fn pass2rc(&self, a1: i32, a2: i32) -> i32 {
        self.log
            .borrow_mut()
            .push(format!("pass2rc({},{})", a1, a2));
        3000 + a1 * 1 + a2 * 2
    }
    fn pass3r(&mut self, a1: i32, a2: i32, a3: i32) -> i32 {
        self.log
            .borrow_mut()
            .push(format!("pass3r({},{},{})", a1, a2, a3));
        4000 + a1 * 1 + a2 * 2 + a3 * 3
    }
    fn pass3rc(&self, a1: i32, a2: i32, a3: i32) -> i32 {
        self.log
            .borrow_mut()
            .push(format!("pass3rc({},{},{})", a1, a2, a3));
        4000 + a1 * 1 + a2 * 2 + a3 * 3
    }
    fn pass4r(&mut self, a1: i32, a2: i32, a3: i32, a4: i32) -> i32 {
        self.log
            .borrow_mut()
            .push(format!("pass4r({},{},{},{})", a1, a2, a3, a4));
        5000 + a1 * 1 + a2 * 2 + a3 * 3 + a4 * 4
    }
    fn pass4rc(&self, a1: i32, a2: i32, a3: i32, a4: i32) -> i32 {
        self.log
            .borrow_mut()
            .push(format!("pass4rc({},{},{},{})", a1, a2, a3, a4));
        5000 + a1 * 1 + a2 * 2 + a3 * 3 + a4 * 4
    }
    fn pass5r(&mut self, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32) -> i32 {
        self.log
            .borrow_mut()
            .push(format!("pass5r({},{},{},{},{})", a1, a2, a3, a4, a5));
        6000 + a1 * 1 + a2 * 2 + a3 * 3 + a4 * 4 + a5 * 5
    }
    fn pass5rc(&self, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32) -> i32 {
        self.log
            .borrow_mut()
            .push(format!("pass5rc({},{},{},{},{})", a1, a2, a3, a4, a5));
        6000 + a1 * 1 + a2 * 2 + a3 * 3 + a4 * 4 + a5 * 5
    }
    fn pass6r(&mut self, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32) -> i32 {
        self.log
            .borrow_mut()
            .push(format!("pass6r({},{},{},{},{},{})", a1, a2, a3, a4, a5, a6));
        7000 + a1 * 1 + a2 * 2 + a3 * 3 + a4 * 4 + a5 * 5 + a6 * 6
    }
    fn pass6rc(&self, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32) -> i32 {
        self.log.borrow_mut().push(format!(
            "pass6rc({},{},{},{},{},{})",
            a1, a2, a3, a4, a5, a6
        ));
        7000 + a1 * 1 + a2 * 2 + a3 * 3 + a4 * 4 + a5 * 5 + a6 * 6
    }
    fn pass0(&mut self) {
        self.log.borrow_mut().push(format!("pass0()"));
    }
    fn pass1(&mut self, a1: i32) {
        self.log.borrow_mut().push(format!("pass1({})", a1));
    }
    fn pass2(&mut self, a1: i32, a2: i32) {
        self.log.borrow_mut().push(format!("pass2({},{})", a1, a2));
    }
    fn pass3(&mut self, a1: i32, a2: i32, a3: i32) {
        self.log
            .borrow_mut()
            .push(format!("pass3({},{},{})", a1, a2, a3));
    }
    fn pass4(&mut self, a1: i32, a2: i32, a3: i32, a4: i32) {
        self.log
            .borrow_mut()
            .push(format!("pass4({},{},{},{})", a1, a2, a3, a4));
    }
    fn pass5(&mut self, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32) {
        self.log
            .borrow_mut()
            .push(format!("pass5({},{},{},{},{})", a1, a2, a3, a4, a5));
    }
    fn pass6(&mut self, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32) {
        self.log
            .borrow_mut()
            .push(format!("pass6({},{},{},{},{},{})", a1, a2, a3, a4, a5, a6));
    }
    fn pass7(&mut self, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32, a7: i32) {
        self.log.borrow_mut().push(format!(
            "pass7({},{},{},{},{},{},{})",
            a1, a2, a3, a4, a5, a6, a7
        ));
    }
    fn pass8(&mut self, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32, a7: i32, a8: i32) {
        self.log.borrow_mut().push(format!(
            "pass8({},{},{},{},{},{},{},{})",
            a1, a2, a3, a4, a5, a6, a7, a8
        ));
    }
    fn pass9(
        &mut self,
        a1: i32,
        a2: i32,
        a3: i32,
        a4: i32,
        a5: i32,
        a6: i32,
        a7: i32,
        a8: i32,
        a9: i32,
    ) {
        self.log.borrow_mut().push(format!(
            "pass9({},{},{},{},{},{},{},{},{})",
            a1, a2, a3, a4, a5, a6, a7, a8, a9
        ));
    }
    fn pass10(
        &mut self,
        a1: i32,
        a2: i32,
        a3: i32,
        a4: i32,
        a5: i32,
        a6: i32,
        a7: i32,
        a8: i32,
        a9: i32,
        a10: i32,
    ) {
        self.log.borrow_mut().push(format!(
            "pass10({},{},{},{},{},{},{},{},{},{})",
            a1, a2, a3, a4, a5, a6, a7, a8, a9, a10
        ));
    }
    fn pass11(
        &mut self,
        a1: i32,
        a2: i32,
        a3: i32,
        a4: i32,
        a5: i32,
        a6: i32,
        a7: i32,
        a8: i32,
        a9: i32,
        a10: i32,
        a11: i32,
    ) {
        self.log.borrow_mut().push(format!(
            "pass11({},{},{},{},{},{},{},{},{},{},{})",
            a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11
        ));
    }
    fn pass12(
        &mut self,
        a1: i32,
        a2: i32,
        a3: i32,
        a4: i32,
        a5: i32,
        a6: i32,
        a7: i32,
        a8: i32,
        a9: i32,
        a10: i32,
        a11: i32,
        a12: i32,
    ) {
        self.log.borrow_mut().push(format!(
            "pass12({},{},{},{},{},{},{},{},{},{},{},{})",
            a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12
        ));
    }
    fn pass13(
        &mut self,
        a1: i32,
        a2: i32,
        a3: i32,
        a4: i32,
        a5: i32,
        a6: i32,
        a7: i32,
        a8: i32,
        a9: i32,
        a10: i32,
        a11: i32,
        a12: i32,
        a13: i32,
    ) {
        self.log.borrow_mut().push(format!(
            "pass13({},{},{},{},{},{},{},{},{},{},{},{},{})",
            a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13
        ));
    }
    fn pass14(
        &mut self,
        a1: i32,
        a2: i32,
        a3: i32,
        a4: i32,
        a5: i32,
        a6: i32,
        a7: i32,
        a8: i32,
        a9: i32,
        a10: i32,
        a11: i32,
        a12: i32,
        a13: i32,
        a14: i32,
    ) {
        self.log.borrow_mut().push(format!(
            "pass14({},{},{},{},{},{},{},{},{},{},{},{},{},{})",
            a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14
        ));
    }
    fn pass15(
        &mut self,
        a1: i32,
        a2: i32,
        a3: i32,
        a4: i32,
        a5: i32,
        a6: i32,
        a7: i32,
        a8: i32,
        a9: i32,
        a10: i32,
        a11: i32,
        a12: i32,
        a13: i32,
        a14: i32,
        a15: i32,
    ) {
        self.log.borrow_mut().push(format!(
            "pass15({},{},{},{},{},{},{},{},{},{},{},{},{},{},{})",
            a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15
        ));
    }
    fn pass1c(&self, a1: i32) {
        self.log.borrow_mut().push(format!("pass1c({})", a1));
    }
    fn pass2c(&self, a1: i32, a2: i32) {
        self.log.borrow_mut().push(format!("pass2c({},{})", a1, a2));
    }
}

struct Wrapper {
    base: Base,
}

impl Wrapper {
    gd_core::pass0r!(base => i32, pass0r);
    gd_core::pass0rc!(base => i32, pass0rc);
    gd_core::pass1r!(base => i32, pass1r, i32);
    gd_core::pass1rc!(base => i32, pass1rc, i32);
    gd_core::pass2r!(base => i32, pass2r, i32, i32);
    gd_core::pass2rc!(base => i32, pass2rc, i32, i32);
    gd_core::pass3r!(base => i32, pass3r, i32, i32, i32);
    gd_core::pass3rc!(base => i32, pass3rc, i32, i32, i32);
    gd_core::pass4r!(base => i32, pass4r, i32, i32, i32, i32);
    gd_core::pass4rc!(base => i32, pass4rc, i32, i32, i32, i32);
    gd_core::pass5r!(base => i32, pass5r, i32, i32, i32, i32, i32);
    gd_core::pass5rc!(base => i32, pass5rc, i32, i32, i32, i32, i32);
    gd_core::pass6r!(base => i32, pass6r, i32, i32, i32, i32, i32, i32);
    gd_core::pass6rc!(base => i32, pass6rc, i32, i32, i32, i32, i32, i32);
    gd_core::pass0!(base => pass0);
    gd_core::pass1!(base => pass1, i32);
    gd_core::pass2!(base => pass2, i32, i32);
    gd_core::pass3!(base => pass3, i32, i32, i32);
    gd_core::pass4!(base => pass4, i32, i32, i32, i32);
    gd_core::pass5!(base => pass5, i32, i32, i32, i32, i32);
    gd_core::pass6!(base => pass6, i32, i32, i32, i32, i32, i32);
    gd_core::pass7!(base => pass7, i32, i32, i32, i32, i32, i32, i32);
    gd_core::pass8!(base => pass8, i32, i32, i32, i32, i32, i32, i32, i32);
    gd_core::pass9!(base => pass9, i32, i32, i32, i32, i32, i32, i32, i32, i32);
    gd_core::pass10!(base => pass10, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32);
    gd_core::pass11!(base => pass11, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32);
    gd_core::pass12!(base => pass12, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32);
    gd_core::pass13!(base => pass13, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32);
    gd_core::pass14!(base => pass14, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32);
    gd_core::pass15!(base => pass15, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32);
    gd_core::pass1c!(base => pass1c, i32);
    gd_core::pass2c!(base => pass2c, i32, i32);
}

#[test]
fn forward_matches_cpp() {
    let mut w = Wrapper {
        base: Base::default(),
    };
    let mut rows: Vec<String> = Vec::new();
    rows.push(w.pass0r().to_string());
    rows.push(w.pass0rc().to_string());
    rows.push(w.pass1r(8).to_string());
    rows.push(w.pass1rc(8).to_string());
    rows.push(w.pass2r(8, 16).to_string());
    rows.push(w.pass2rc(8, 16).to_string());
    rows.push(w.pass3r(8, 16, 24).to_string());
    rows.push(w.pass3rc(8, 16, 24).to_string());
    rows.push(w.pass4r(8, 16, 24, 9).to_string());
    rows.push(w.pass4rc(8, 16, 24, 9).to_string());
    rows.push(w.pass5r(8, 16, 24, 9, 17).to_string());
    rows.push(w.pass5rc(8, 16, 24, 9, 17).to_string());
    rows.push(w.pass6r(8, 16, 24, 9, 17, 25).to_string());
    rows.push(w.pass6rc(8, 16, 24, 9, 17, 25).to_string());
    w.pass0();
    rows.push("void".to_owned());
    w.pass1(8);
    rows.push("void".to_owned());
    w.pass2(8, 16);
    rows.push("void".to_owned());
    w.pass3(8, 16, 24);
    rows.push("void".to_owned());
    w.pass4(8, 16, 24, 9);
    rows.push("void".to_owned());
    w.pass5(8, 16, 24, 9, 17);
    rows.push("void".to_owned());
    w.pass6(8, 16, 24, 9, 17, 25);
    rows.push("void".to_owned());
    w.pass7(8, 16, 24, 9, 17, 25, 10);
    rows.push("void".to_owned());
    w.pass8(8, 16, 24, 9, 17, 25, 10, 18);
    rows.push("void".to_owned());
    w.pass9(8, 16, 24, 9, 17, 25, 10, 18, 26);
    rows.push("void".to_owned());
    w.pass10(8, 16, 24, 9, 17, 25, 10, 18, 26, 11);
    rows.push("void".to_owned());
    w.pass11(8, 16, 24, 9, 17, 25, 10, 18, 26, 11, 19);
    rows.push("void".to_owned());
    w.pass12(8, 16, 24, 9, 17, 25, 10, 18, 26, 11, 19, 27);
    rows.push("void".to_owned());
    w.pass13(8, 16, 24, 9, 17, 25, 10, 18, 26, 11, 19, 27, 35);
    rows.push("void".to_owned());
    w.pass14(8, 16, 24, 9, 17, 25, 10, 18, 26, 11, 19, 27, 35, 20);
    rows.push("void".to_owned());
    w.pass15(8, 16, 24, 9, 17, 25, 10, 18, 26, 11, 19, 27, 35, 20, 28);
    rows.push("void".to_owned());
    w.pass1c(8);
    rows.push("void".to_owned());
    w.pass2c(8, 16);
    rows.push("void".to_owned());
    let v = as_list(&golden("core/templates/pass_func", "forward")["value"]).clone();
    let exp: Vec<String> = as_list(&v[0])
        .iter()
        .map(|x| {
            if tag(x) == "String" {
                as_string(x)
            } else {
                as_int(x).to_string()
            }
        })
        .collect();
    assert_eq!(rows, exp);
    let log: Vec<String> = as_list(&v[1]).iter().map(as_string).collect();
    assert_eq!(*w.base.log.borrow(), log);
}
