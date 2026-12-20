use cambium::{GenetCtx, GenetElement};
use meristem::View;

pub trait RootView<State: 'static>:
    View<State, (), GenetCtx, Element = GenetElement> + 'static
{
}
impl<State: 'static, V> RootView<State> for V where
    V: View<State, (), GenetCtx, Element = GenetElement> + 'static
{
}
