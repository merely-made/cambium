pub trait Action {}

pub trait OptionalAction<A>: sealed::Sealed {
    fn action(self) -> Option<A>;
}

mod sealed {
    #[expect(
        unnameable_types,
        reason = "see https://predr.ag/blog/definitive-guide-to-sealed-traits-in-rust/"
    )]
    pub trait Sealed {}
}

impl sealed::Sealed for () {}
impl<A> OptionalAction<A> for () {
    fn action(self) -> Option<A> {
        None
    }
}

impl<A: Action> sealed::Sealed for A {}
impl<A: Action> OptionalAction<A> for A {
    fn action(self) -> Option<A> {
        Some(self)
    }
}

/// For a handler that has an answer only at times, whatever kind it is.
pub(crate) struct Maybe<O>(pub Option<O>);

impl<O> sealed::Sealed for Maybe<O> {}
impl<A, O: OptionalAction<A>> OptionalAction<A> for Maybe<O> {
    fn action(self) -> Option<A> {
        self.0.and_then(O::action)
    }
}

/// For a handler that passes on what another one answered.
pub(crate) struct Given<A>(pub Option<A>);

impl<A> sealed::Sealed for Given<A> {}
impl<A> OptionalAction<A> for Given<A> {
    fn action(self) -> Option<A> {
        self.0
    }
}

impl<A: Action> sealed::Sealed for Option<A> {}
impl<A: Action> OptionalAction<A> for Option<A> {
    fn action(self) -> Self {
        self
    }
}
