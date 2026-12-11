//! Parity tests for unit core/math/random_pcg and thirdparty/misc/pcg (ADR-0022).
//! Goldens: port/golden/core__math__random_pcg/ from the standalone C++ oracle
//! port/oracle/standalone/core__math__random_pcg.cpp, which compiles random_pcg.cpp and
//! pcg.cpp unchanged. Floats are compared bit for bit.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/math/random_pcg

use gd_core::math::random_pcg::{CLZ32, RandomPCG};
use gd_core::thirdparty::misc::pcg::{
    PCG_DEFAULT_INC_64, pcg32_boundedrand_r, pcg32_random_r, pcg32_random_t, pcg32_srandom_r,
};
use gd_parity::{Value, as_float, as_int, as_list, as_string, as_u64, golden, tag};

const UNIT: &str = "core/math/random_pcg";
/// The oracle's seeds and bounds (in the same order).
const SEEDS: [u64; 6] = [
    0,
    1,
    42,
    RandomPCG::DEFAULT_SEED,
    u64::MAX,
    0x0123456789abcdef,
];
const BOUNDS: [u32; 13] = [
    1, 2, 3, 7, 10, 100, 1000, 65537, 0x7FFFFFFF, 0x80000000, 0x80000001, 0xFFFFFFFE, 0xFFFFFFFF,
];

fn rows(case: &str) -> Vec<Value> {
    as_list(&golden(UNIT, case)["value"]).clone()
}

fn us(v: &Value) -> Vec<u64> {
    as_list(v).iter().map(as_u64).collect()
}

fn f32_of(v: &Value) -> f32 {
    f32::from_bits(as_u64(v) as u32)
}

// --- thirdparty/misc/pcg ----------------------------------------------------------------

#[test]
fn pcg32_sequences_match_cpp() {
    let rows = rows("pcg32_sequences");
    assert_eq!(rows.len(), 7);
    for r in &rows {
        let r = as_list(r);
        let (initstate, initseq) = (as_u64(&r[0]), as_u64(&r[1]));
        let mut rng = pcg32_random_t::default();
        pcg32_srandom_r(&mut rng, initstate, initseq);
        assert_eq!(
            vec![rng.state, rng.inc],
            us(&r[2]),
            "srandom({initstate}, {initseq})"
        );
        let out: Vec<u64> = (0..16).map(|_| pcg32_random_r(&mut rng) as u64).collect();
        assert_eq!(out, us(&r[3]), "outputs of ({initstate}, {initseq})");
        assert_eq!(rng.state, as_u64(&r[4]));
    }
}

#[test]
fn pcg32_raw_states_match_cpp() {
    let rows = rows("pcg32_raw");
    assert_eq!(rows.len(), 5);
    for r in &rows {
        let r = as_list(r);
        let mut rng = pcg32_random_t {
            state: as_u64(&r[0]),
            inc: as_u64(&r[1]),
        };
        let out: Vec<u64> = (0..4).map(|_| pcg32_random_r(&mut rng) as u64).collect();
        assert_eq!(out, us(&r[2]), "raw {r:?}");
        assert_eq!(rng.state, as_u64(&r[3]));
    }
}

#[test]
fn pcg32_bounded_matches_cpp() {
    let rows = rows("pcg32_bounded");
    assert_eq!(rows.len(), BOUNDS.len());
    for (r, b) in rows.iter().zip(BOUNDS) {
        let r = as_list(r);
        assert_eq!(as_u64(&r[0]), b as u64);
        let mut rng = pcg32_random_t::default();
        pcg32_srandom_r(&mut rng, 42, 54);
        let out: Vec<u64> = (0..12)
            .map(|_| pcg32_boundedrand_r(&mut rng, b) as u64)
            .collect();
        assert_eq!(out, us(&r[1]), "bound {b}");
        assert_eq!(rng.state, as_u64(&r[2]), "bound {b}: state");
    }
}

/// `pcg32_boundedrand_r(rng, 0)` divides by zero (UB in C, never done by the engine):
/// a Rust panic (ADR-0022).
#[test]
#[should_panic]
fn pcg32_bounded_zero_panics() {
    let mut rng = pcg32_random_t::default();
    pcg32_boundedrand_r(&mut rng, 0);
}

// --- RandomPCG ------------------------------------------------------------------------

#[test]
fn construction_matches_cpp() {
    let v = rows("construction");
    assert_eq!(
        (as_u64(&v[0]), as_u64(&v[1]), as_u64(&v[2])),
        (
            RandomPCG::DEFAULT_SEED,
            RandomPCG::DEFAULT_INC,
            PCG_DEFAULT_INC_64
        )
    );
    let mut got = Vec::new();
    let mut row = |name: &str, r: &mut RandomPCG| {
        let (seed, state) = (r.get_seed(), r.get_state());
        let out: Vec<u64> = (0..8).map(|_| r.rand() as u64).collect();
        got.push((name.to_owned(), seed, state, out));
    };
    row("RandomPCG()", &mut RandomPCG::default());
    for s in SEEDS {
        row(
            "RandomPCG(seed)",
            &mut RandomPCG::new(s, RandomPCG::DEFAULT_INC),
        );
    }
    for s in SEEDS {
        row("RandomPCG(seed, 7)", &mut RandomPCG::new(s, 7));
    }
    row("RandomPCG(5, 0)", &mut RandomPCG::new(5, 0));
    // seed() keeps the stream (current_inc) of the constructor.
    let mut c = RandomPCG::new(1, 99);
    c.rand();
    c.seed(42);
    row("RandomPCG(1, 99).seed(42)", &mut c);
    // set_state() only replaces the state.
    let mut st = RandomPCG::new(3, RandomPCG::DEFAULT_INC);
    st.set_state(0x0123456789abcdef);
    row("RandomPCG(3).set_state", &mut st);
    let mut s0 = RandomPCG::new(3, RandomPCG::DEFAULT_INC);
    s0.set_state(0);
    row("RandomPCG(3).set_state(0)", &mut s0);

    let exp: Vec<(String, u64, u64, Vec<u64>)> = as_list(&v[3])
        .iter()
        .map(|r| {
            let r = as_list(r);
            (as_string(&r[0]), as_u64(&r[1]), as_u64(&r[2]), us(&r[3]))
        })
        .collect();
    assert_eq!(got, exp);

    // `static RandomPCG default_rand` (math_funcs.cpp) is constant-initialized here.
    const R: RandomPCG = RandomPCG::new(RandomPCG::DEFAULT_SEED, RandomPCG::DEFAULT_INC);
    assert_eq!(R.get_state(), RandomPCG::default().get_state());
}

#[test]
fn rand_bounds_match_cpp() {
    let rows = rows("rand_bounds");
    assert_eq!(rows.len(), BOUNDS.len());
    for (r, b) in rows.iter().zip(BOUNDS) {
        let r = as_list(r);
        assert_eq!(as_u64(&r[0]), b as u64);
        let mut g = RandomPCG::new(42, RandomPCG::DEFAULT_INC);
        let out: Vec<u64> = (0..12).map(|_| g.rand_u32(b) as u64).collect();
        assert_eq!(out, us(&r[1]), "rand({b})");
        assert_eq!(g.get_state(), as_u64(&r[2]));
    }
}

/// The generators of the rows of `randd` / `randf` / `randfn_*`: one per seed, then
/// `set_state(0)` (whose first `rand()` is 0) when `with_zero`.
fn generators(with_zero: bool) -> Vec<(String, RandomPCG)> {
    let mut v: Vec<(String, RandomPCG)> = SEEDS
        .iter()
        .map(|&s| (s.to_string(), RandomPCG::new(s, RandomPCG::DEFAULT_INC)))
        .collect();
    if with_zero {
        let mut z = RandomPCG::default();
        z.set_state(0);
        v.push(("set_state(0)".into(), z));
    }
    v
}

#[test]
fn randd_matches_cpp() {
    let rows = rows("randd");
    let gens = generators(true);
    assert_eq!(rows.len(), gens.len());
    for (r, (name, mut g)) in rows.iter().zip(gens) {
        let r = as_list(r);
        if tag(&r[0]) == "int" {
            assert_eq!(as_u64(&r[0]).to_string(), name);
        } else {
            assert_eq!(as_string(&r[0]), name);
        }
        let vals = as_list(&r[1]);
        assert_eq!(vals.len(), if name == "set_state(0)" { 8 } else { 48 });
        for (k, e) in vals.iter().enumerate() {
            let got = g.randd();
            assert_eq!(got.to_bits(), as_float(e).to_bits(), "{name} #{k}: {got:?}");
        }
        assert_eq!(g.get_state(), as_u64(&r[2]), "{name}: state");
    }
}

#[test]
fn randf_matches_cpp() {
    let rows = rows("randf");
    let gens = generators(true);
    assert_eq!(rows.len(), gens.len());
    for (r, (name, mut g)) in rows.iter().zip(gens) {
        let r = as_list(r);
        let vals = as_list(&r[1]);
        assert_eq!(vals.len(), if name == "set_state(0)" { 8 } else { 48 });
        for (k, e) in vals.iter().enumerate() {
            let got = g.randf();
            assert_eq!(got.to_bits(), f32_of(e).to_bits(), "{name} #{k}: {got:?}");
        }
        assert_eq!(g.get_state(), as_u64(&r[2]), "{name}: state");
    }
}

#[test]
fn randfn_double_matches_cpp() {
    let rows = rows("randfn_double");
    let params = [
        (0.0, 1.0),
        (5.0, 2.5),
        (-3.0, 0.0),
        (1e10, 1e-3),
        (-0.5, -4.0),
    ];
    assert_eq!(rows.len(), params.len() + 1);
    for (r, (mean, dev)) in rows.iter().zip(params) {
        let r = as_list(r);
        assert_eq!((as_float(&r[0]), as_float(&r[1])), (mean, dev));
        let mut g = RandomPCG::new(42, RandomPCG::DEFAULT_INC);
        for (k, e) in as_list(&r[2]).iter().enumerate() {
            let got = g.randfn(mean, dev);
            assert_eq!(
                got.to_bits(),
                as_float(e).to_bits(),
                "randfn({mean}, {dev}) #{k}"
            );
        }
        assert_eq!(g.get_state(), as_u64(&r[3]));
    }
    // `temp < CMP_EPSILON`: the first randd() is 0.
    let last = as_list(&rows[params.len()]);
    let mut z = RandomPCG::default();
    z.set_state(0);
    assert_eq!(z.randfn(0.0, 1.0).to_bits(), as_float(&last[1]).to_bits());
    assert_eq!(z.get_state(), as_u64(&last[2]));
}

#[test]
fn randfn_float_matches_cpp() {
    let rows = rows("randfn_float");
    let params = [
        (0.0f32, 1.0f32),
        (5.0, 2.5),
        (-3.0, 0.0),
        (1e10, 1e-3),
        (-0.5, -4.0),
    ];
    assert_eq!(rows.len(), params.len() + 1);
    for (r, (mean, dev)) in rows.iter().zip(params) {
        let r = as_list(r);
        assert_eq!(
            (f32_of(&r[0]).to_bits(), f32_of(&r[1]).to_bits()),
            (mean.to_bits(), dev.to_bits())
        );
        let mut g = RandomPCG::new(42, RandomPCG::DEFAULT_INC);
        for (k, e) in as_list(&r[2]).iter().enumerate() {
            let got = g.randfn_f(mean, dev);
            assert_eq!(
                got.to_bits(),
                f32_of(e).to_bits(),
                "randfn({mean}f, {dev}f) #{k}"
            );
        }
        assert_eq!(g.get_state(), as_u64(&r[3]));
    }
    let last = as_list(&rows[params.len()]);
    let mut z = RandomPCG::default();
    z.set_state(0);
    assert_eq!(z.randfn_f(0.0, 1.0).to_bits(), f32_of(&last[1]).to_bits());
    assert_eq!(z.get_state(), as_u64(&last[2]));
}

#[test]
fn random_double_matches_cpp() {
    let rows = rows("random_double");
    assert_eq!(rows.len(), 6);
    for r in &rows {
        let r = as_list(r);
        let (from, to) = (as_float(&r[0]), as_float(&r[1]));
        let mut g = RandomPCG::new(42, RandomPCG::DEFAULT_INC);
        for (k, e) in as_list(&r[2]).iter().enumerate() {
            let got = g.random(from, to);
            assert_eq!(
                got.to_bits(),
                as_float(e).to_bits(),
                "random({from}, {to}) #{k}"
            );
        }
        assert_eq!(g.get_state(), as_u64(&r[3]));
    }
}

#[test]
fn random_float_matches_cpp() {
    let rows = rows("random_float");
    assert_eq!(rows.len(), 6);
    for r in &rows {
        let r = as_list(r);
        let (from, to) = (f32_of(&r[0]), f32_of(&r[1]));
        let mut g = RandomPCG::new(42, RandomPCG::DEFAULT_INC);
        for (k, e) in as_list(&r[2]).iter().enumerate() {
            let got = g.random_f(from, to);
            assert_eq!(
                got.to_bits(),
                f32_of(e).to_bits(),
                "random({from}f, {to}f) #{k}"
            );
        }
        assert_eq!(g.get_state(), as_u64(&r[3]));
    }
}

#[test]
fn random_int_matches_cpp() {
    let rows = rows("random_int");
    assert_eq!(rows.len(), 12);
    for r in &rows {
        let r = as_list(r);
        let (from, to) = (as_int(&r[0]) as i32, as_int(&r[1]) as i32);
        let mut g = RandomPCG::new(42, RandomPCG::DEFAULT_INC);
        let out: Vec<i64> = (0..16).map(|_| g.random_i(from, to) as i64).collect();
        let exp: Vec<i64> = as_list(&r[2]).iter().map(as_int).collect();
        assert_eq!(out, exp, "random({from}, {to})");
        assert_eq!(g.get_state(), as_u64(&r[3]));
    }
}

#[test]
fn clz32_matches_cpp() {
    let rows = rows("clz32");
    assert_eq!(rows.len(), 11);
    for r in &rows {
        let r = as_list(r);
        let x = as_u64(&r[0]) as u32;
        assert_eq!(CLZ32(x) as i64, as_int(&r[1]), "CLZ32({x:#x})");
    }
}

#[test]
#[cfg(target_arch = "x86_64")]
fn layout_matches_cpp() {
    let v = rows("layout");
    assert_eq!(
        vec![
            size_of::<pcg32_random_t>() as u64,
            align_of::<pcg32_random_t>() as u64
        ],
        us(&v[0])
    );
    assert_eq!(
        vec![
            size_of::<RandomPCG>() as u64,
            align_of::<RandomPCG>() as u64
        ],
        us(&v[1])
    );
}
