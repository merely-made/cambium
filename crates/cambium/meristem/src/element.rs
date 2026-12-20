pub trait ViewElement {
    type Mut<'a>;
}

pub type Mut<'el, E> = <E as ViewElement>::Mut<'el>;

pub trait SuperElement<Child, Context>: ViewElement
where
    Child: ViewElement,
{
    fn upcast(ctx: &mut Context, child: Child) -> Self;

    fn with_downcast(this: Mut<'_, Self>, f: impl FnOnce(Mut<'_, Child>)) -> Mut<'_, Self> {
        let (this, ()) = Self::with_downcast_val(this, f);
        this
    }
    fn with_downcast_val<R>(
        this: Mut<'_, Self>,
        f: impl FnOnce(Mut<'_, Child>) -> R,
    ) -> (Self::Mut<'_>, R);
}

pub trait AnyElement<Child, Context>: SuperElement<Child, Context>
where
    Child: ViewElement,
{
    fn replace_inner(this: Self::Mut<'_>, child: Child) -> Self::Mut<'_>;
}

#[derive(Debug)]
pub struct NoElement;

impl ViewElement for NoElement {
    type Mut<'a> = ();
}

impl<Context> SuperElement<Self, Context> for NoElement {
    fn upcast(_ctx: &mut Context, child: Self) -> Self {
        child
    }

    fn with_downcast_val<R>(
        this: Mut<'_, Self>,
        f: impl FnOnce(Mut<'_, Self>) -> R,
    ) -> (Self::Mut<'_>, R) {
        ((), f(this))
    }
}
