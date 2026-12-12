//! Port of `core/templates/tuple.h`: the variadic `Tuple<Types...>` is Rust's native tuple
//! `(T1, …, Tn)` (ADR-0014 §4): built by a tuple literal (the forwarding constructor),
//! `Default` for the defaulted constructor (standard library, arity ≤ 12). `tuple_get<I>` is
//! the trait [`TupleGet<I>`] with [`tuple_get`] / [`tuple_get_mut`], for arities 1 to 16 (the
//! engine forwards up to 15 arguments, `FUNC15`); `is_zero_constructible` of a tuple is the
//! conjunction of its elements (arities 0 to 16).
// @godot-unit: core/templates/tuple

// @godot-na: Tuple -- the native Rust tuple (T1, …, Tn) (ADR-0014 §4)
// @godot-na: Tuple<> -- the unit tuple () (ADR-0014 §4)
// @godot-na: Tuple<T, Rest...> -- a non-empty native Rust tuple; its recursive class hierarchy has no runtime behavior (ADR-0014 §3-4)
// @godot-na: Tuple<T, Rest...>::value -- the elements of a Rust tuple are its fields .0, .1… (ADR-0014 §4)
// @godot-na: Tuple<T, Rest...>::Tuple<type-parameter-0-0, type-parameter-0-1...>() -- std Default of the Rust tuple (ADR-0014 §4)
// @godot-na: Tuple<T, Rest...>::Tuple<type-parameter-0-0, type-parameter-0-1...>(F &&, R &&...) -- a Rust tuple literal, which moves its elements (ADR-0014 §4)

use crate::typedefs::is_zero_constructible;

/// `template <size_t I, typename Tuple> struct TupleGet`: the `I`-th element of a tuple.
// @godot-symbol: TupleGet
pub trait TupleGet<const I: usize> {
    type Output;
    fn tuple_get(&self) -> &Self::Output;
    fn tuple_get_mut(&mut self) -> &mut Self::Output;
}

/// `const auto &tuple_get<I>(const Tuple<Types...> &p_tuple)`. In C++ this overload does
/// not compile once instantiated (it passes the `const` tuple to the non-`const`
/// `TupleGet::tuple_get`; measured with the oracle) and the engine never uses it: here it
/// works, which no C++ program can observe.
// @godot-symbol: tuple_get(const Tuple<Types...> &)
#[inline(always)]
pub fn tuple_get<const I: usize, T: TupleGet<I>>(tuple: &T) -> &T::Output {
    tuple.tuple_get()
}

/// `auto &tuple_get<I>(Tuple<Types...> &p_tuple)`.
// @godot-symbol: tuple_get(Tuple<Types...> &)
#[inline(always)]
pub fn tuple_get_mut<const I: usize, T: TupleGet<I>>(tuple: &mut T) -> &mut T::Output {
    tuple.tuple_get_mut()
}

/// One `TupleGet<I>` per element of a tuple type. In C++, `TupleGet<0, …>` returns `value`
/// and `TupleGet<I, …>` recurses into the base `Tuple<Rest...>`; a Rust tuple reaches its
/// field `.I` directly.
// @godot-symbol: TupleGet<0, Tuple<First, Rest...>>
// @godot-symbol: TupleGet<0, Tuple<First, Rest...>>::tuple_get(Tuple<First, Rest...> &)
// @godot-symbol: TupleGet<I, Tuple<First, Rest...>>
// @godot-symbol: TupleGet<I, Tuple<First, Rest...>>::tuple_get(Tuple<First, Rest...> &)
macro_rules! impl_tuple_get {
    ($gens:tt $tuple:ty => $($i:tt : $ti:ident),+) => {
        $( impl_tuple_get!(@one $gens $tuple, $i, $ti); )+
    };
    (@one [$($g:ident),+] $tuple:ty, $i:tt, $ti:ident) => {
        impl<$($g),+> TupleGet<$i> for $tuple {
            type Output = $ti;
            #[inline(always)]
            fn tuple_get(&self) -> &$ti {
                &self.$i
            }
            #[inline(always)]
            fn tuple_get_mut(&mut self) -> &mut $ti {
                &mut self.$i
            }
        }
    };
}

/// `is_zero_constructible<Tuple<Types...>> : std::conjunction<is_zero_constructible<Types>...>`.
// @godot-symbol: is_zero_constructible<Tuple<Types...>>
macro_rules! impl_tuple_zero {
    ($($t:ident),*) => {
        // SAFETY: an all-zero tuple is all-zero elements, each valid when all are.
        unsafe impl<$($t: is_zero_constructible),*> is_zero_constructible for ($($t,)*) {
            const VALUE: bool = true $(&& $t::VALUE)*;
        }
    };
}

impl_tuple_get!([T0] (T0,) => 0: T0);
impl_tuple_get!([T0, T1] (T0, T1) => 0: T0, 1: T1);
impl_tuple_get!([T0, T1, T2] (T0, T1, T2) => 0: T0, 1: T1, 2: T2);
impl_tuple_get!([T0, T1, T2, T3] (T0, T1, T2, T3) => 0: T0, 1: T1, 2: T2, 3: T3);
impl_tuple_get!([T0, T1, T2, T3, T4] (T0, T1, T2, T3, T4) => 0: T0, 1: T1, 2: T2, 3: T3, 4: T4);
impl_tuple_get!([T0, T1, T2, T3, T4, T5] (T0, T1, T2, T3, T4, T5) => 0: T0, 1: T1, 2: T2, 3: T3, 4: T4, 5: T5);
impl_tuple_get!([T0, T1, T2, T3, T4, T5, T6] (T0, T1, T2, T3, T4, T5, T6) => 0: T0, 1: T1, 2: T2, 3: T3, 4: T4, 5: T5, 6: T6);
impl_tuple_get!([T0, T1, T2, T3, T4, T5, T6, T7] (T0, T1, T2, T3, T4, T5, T6, T7) => 0: T0, 1: T1, 2: T2, 3: T3, 4: T4, 5: T5, 6: T6, 7: T7);
impl_tuple_get!([T0, T1, T2, T3, T4, T5, T6, T7, T8] (T0, T1, T2, T3, T4, T5, T6, T7, T8) => 0: T0, 1: T1, 2: T2, 3: T3, 4: T4, 5: T5, 6: T6, 7: T7, 8: T8);
impl_tuple_get!([T0, T1, T2, T3, T4, T5, T6, T7, T8, T9] (T0, T1, T2, T3, T4, T5, T6, T7, T8, T9) => 0: T0, 1: T1, 2: T2, 3: T3, 4: T4, 5: T5, 6: T6, 7: T7, 8: T8, 9: T9);
impl_tuple_get!([T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10] (T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10) => 0: T0, 1: T1, 2: T2, 3: T3, 4: T4, 5: T5, 6: T6, 7: T7, 8: T8, 9: T9, 10: T10);
impl_tuple_get!([T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11] (T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11) => 0: T0, 1: T1, 2: T2, 3: T3, 4: T4, 5: T5, 6: T6, 7: T7, 8: T8, 9: T9, 10: T10, 11: T11);
impl_tuple_get!([T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12] (T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12) => 0: T0, 1: T1, 2: T2, 3: T3, 4: T4, 5: T5, 6: T6, 7: T7, 8: T8, 9: T9, 10: T10, 11: T11, 12: T12);
impl_tuple_get!([T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13] (T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13) => 0: T0, 1: T1, 2: T2, 3: T3, 4: T4, 5: T5, 6: T6, 7: T7, 8: T8, 9: T9, 10: T10, 11: T11, 12: T12, 13: T13);
impl_tuple_get!([T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14] (T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14) => 0: T0, 1: T1, 2: T2, 3: T3, 4: T4, 5: T5, 6: T6, 7: T7, 8: T8, 9: T9, 10: T10, 11: T11, 12: T12, 13: T13, 14: T14);
impl_tuple_get!([T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15] (T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15) => 0: T0, 1: T1, 2: T2, 3: T3, 4: T4, 5: T5, 6: T6, 7: T7, 8: T8, 9: T9, 10: T10, 11: T11, 12: T12, 13: T13, 14: T14, 15: T15);

impl_tuple_zero!();
impl_tuple_zero!(T0);
impl_tuple_zero!(T0, T1);
impl_tuple_zero!(T0, T1, T2);
impl_tuple_zero!(T0, T1, T2, T3);
impl_tuple_zero!(T0, T1, T2, T3, T4);
impl_tuple_zero!(T0, T1, T2, T3, T4, T5);
impl_tuple_zero!(T0, T1, T2, T3, T4, T5, T6);
impl_tuple_zero!(T0, T1, T2, T3, T4, T5, T6, T7);
impl_tuple_zero!(T0, T1, T2, T3, T4, T5, T6, T7, T8);
impl_tuple_zero!(T0, T1, T2, T3, T4, T5, T6, T7, T8, T9);
impl_tuple_zero!(T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10);
impl_tuple_zero!(T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11);
impl_tuple_zero!(T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12);
impl_tuple_zero!(T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13);
impl_tuple_zero!(
    T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14
);
impl_tuple_zero!(
    T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15
);
