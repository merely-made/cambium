use super::*;

pub type FrameHook<State, Logic, V, T = Runner<State, Logic, V>> =
    Box<dyn FnMut(&mut AppCtx<'_, State, Logic, V, T>) -> bool>;

pub type AppHook<State, Logic, V, T = Runner<State, Logic, V>> =
    Box<dyn FnMut(&mut AppCtx<'_, State, Logic, V, T>)>;

pub type CloseRequestHook<State, Logic, V, T = Runner<State, Logic, V>> =
    Box<dyn FnMut(&mut AppCtx<'_, State, Logic, V, T>, CloseRequest) -> CloseDisposition>;

pub type FocusedTextHook<State, Logic, V> =
    Box<dyn Fn(&Runner<State, Logic, V>) -> Option<FocusedTextSlot<State>>>;

pub type KeyInterceptHook<State, Logic, V> =
    Box<dyn FnMut(&mut Runner<State, Logic, V>, &KeyPress) -> bool>;

pub struct HostHooks<State: 'static, Logic, V, T = Runner<State, Logic, V>>
where
    Logic: FnMut(&State) -> V,
    V: RootView<State>,
{
    pub frame: FrameHook<State, Logic, V, T>,
    pub after_dispatch: AppHook<State, Logic, V, T>,
    pub after_frame: AppHook<State, Logic, V, T>,
    pub prepare_presentation: Box<
        dyn FnMut(
            &AppCtx<'_, State, Logic, V, T>,
            PresentedFrame,
        ) -> Option<crate::PreparedPresentationObserver>,
    >,
    pub after_wake: AppHook<State, Logic, V, T>,
    pub close_request: CloseRequestHook<State, Logic, V, T>,
    pub focused_text: Box<dyn Fn(&T) -> Option<FocusedTextSlot<State>>>,
    pub key_intercept: Box<dyn FnMut(&mut T, &KeyPress) -> bool>,
}
