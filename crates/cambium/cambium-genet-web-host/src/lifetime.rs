use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

thread_local! {
    static STOPPED: Cell<bool> = const { Cell::new(false) };
}

pub fn stopped_by_panic() -> bool {
    STOPPED.with(Cell::get)
}

#[cfg(any(all(target_arch = "wasm32", panic = "abort"), test))]
pub(crate) fn watch_for_panic() {
    static WATCH: std::sync::Once = std::sync::Once::new();
    WATCH.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = STOPPED.try_with(|stopped| stopped.set(true));
            previous(info);
        }));
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountPhase {
    New,
    Starting,
    Active,
    Disposing,
    Disposed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MountStatus {
    pub phase: MountPhase,
    pub startup_pending: bool,
    pub cleanup_pending: bool,
    pub listeners: usize,
    pub raf_pending: bool,
    pub listener_removal_failures: usize,
}

struct Inner {
    status: Cell<MountStatus>,
    startup_waker: RefCell<Option<Waker>>,
    cleanup: RefCell<Vec<Box<dyn FnOnce()>>>,
    liveness: Option<Box<dyn Fn() -> bool>>,
}

#[derive(Clone)]
pub struct MountLifetime(Rc<Inner>);
impl Default for MountLifetime {
    fn default() -> Self {
        Self::new()
    }
}
impl MountLifetime {
    pub fn new() -> Self {
        Self::create(None)
    }
    pub fn with_liveness(predicate: impl Fn() -> bool + 'static) -> Self {
        Self::create(Some(Box::new(predicate)))
    }
    fn create(liveness: Option<Box<dyn Fn() -> bool>>) -> Self {
        Self(Rc::new(Inner {
            status: Cell::new(MountStatus {
                phase: MountPhase::New,
                startup_pending: false,
                cleanup_pending: false,
                listeners: 0,
                raf_pending: false,
                listener_removal_failures: 0,
            }),
            startup_waker: RefCell::new(None),
            cleanup: RefCell::new(Vec::new()),
            liveness,
        }))
    }
    pub fn status(&self) -> MountStatus {
        self.0.status.get()
    }
    fn update(&self, edit: impl FnOnce(&mut MountStatus)) {
        let mut status = self.status();
        edit(&mut status);
        self.0.status.set(status);
    }
    pub(crate) fn admitted(&self) -> bool {
        !stopped_by_panic()
            && matches!(
                self.status().phase,
                MountPhase::Starting | MountPhase::Active
            )
    }
    fn is_live(&self) -> bool {
        self.0.liveness.as_ref().is_none_or(|predicate| predicate())
    }
    pub(crate) fn check(&self) -> Result<(), String> {
        if stopped_by_panic() {
            return Err("a panic stopped this thread's mounts".into());
        }
        if !self.admitted() {
            return Err("mount disposed".into());
        }
        if !self.is_live() {
            return Err("mount root is no longer live".into());
        }
        if !self.admitted() {
            return Err("mount disposed".into());
        }
        Ok(())
    }
    pub(crate) fn begin(&self) -> Result<(), String> {
        if self.status().phase != MountPhase::New {
            return Err("mount lifetime already used or disposed".into());
        }
        if !self.is_live() {
            return Err("mount root is no longer live".into());
        }
        if self.status().phase != MountPhase::New {
            return Err("mount lifetime already used or disposed".into());
        }
        self.update(|s| {
            s.phase = MountPhase::Starting;
            s.startup_pending = true;
        });
        Ok(())
    }
    pub(crate) fn activate(&self) -> Result<(), String> {
        self.check()?;
        self.update(|s| s.phase = MountPhase::Active);
        Ok(())
    }
    fn finish_startup(&self) {
        self.update(|s| s.startup_pending = false);
        let retired = self.0.startup_waker.borrow_mut().take();
        drop(retired);
        self.finish_disposal();
    }
    fn finish_disposal(&self) {
        if self.status().phase == MountPhase::Disposing
            && !self.status().startup_pending
            && !self.status().cleanup_pending
        {
            self.update(|s| s.phase = MountPhase::Disposed);
        }
    }
    pub fn on_dispose(&self, action: impl FnOnce() + 'static) {
        self.0.cleanup.borrow_mut().push(Box::new(action));
        if matches!(
            self.status().phase,
            MountPhase::Disposing | MountPhase::Disposed
        ) {
            self.update(|s| s.phase = MountPhase::Disposing);
            self.schedule_cleanup();
        }
    }
    pub fn dispose(&self) -> bool {
        if matches!(
            self.status().phase,
            MountPhase::Disposing | MountPhase::Disposed
        ) {
            return false;
        }
        self.update(|s| s.phase = MountPhase::Disposing);
        let waker = self.0.startup_waker.borrow_mut().take();
        if let Some(waker) = waker {
            waker.wake();
        }
        self.schedule_cleanup();
        true
    }
    fn schedule_cleanup(&self) {
        if self.status().cleanup_pending {
            return;
        }
        self.update(|s| s.cleanup_pending = true);
        let lifetime = self.clone();
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move { lifetime.clean() });
        #[cfg(not(target_arch = "wasm32"))]
        lifetime.clean();
    }
    fn clean(&self) {
        loop {
            let actions = std::mem::take(&mut *self.0.cleanup.borrow_mut());
            if actions.is_empty() {
                break;
            }
            for action in actions.into_iter().rev() {
                action();
            }
        }
        self.update(|s| s.cleanup_pending = false);
        self.finish_disposal();
    }
    pub(crate) async fn startup<F: Future>(&self, future: F) -> Result<F::Output, String> {
        if let Err(error) = self.begin() {
            drop(future);
            if self.status().phase == MountPhase::New {
                self.dispose();
            }
            return Err(error);
        }
        Startup {
            future: Some(Box::pin(future)),
            lifetime: self.clone(),
        }
        .await
    }
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn raf_pending(&self, pending: bool) {
        self.update(|s| s.raf_pending = pending);
    }
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn listen(
        &self,
        target: &web_sys::EventTarget,
        name: &str,
        callback: &wasm_bindgen::JsValue,
        keep_closure: impl FnOnce() + 'static,
    ) -> Result<(), String> {
        self.listen_with_passive(target, name, callback, None, keep_closure)
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn listen_non_passive(
        &self,
        target: &web_sys::EventTarget,
        name: &str,
        callback: &wasm_bindgen::JsValue,
        keep_closure: impl FnOnce() + 'static,
    ) -> Result<(), String> {
        self.listen_with_passive(target, name, callback, Some(false), keep_closure)
    }

    #[cfg(target_arch = "wasm32")]
    fn listen_with_passive(
        &self,
        target: &web_sys::EventTarget,
        name: &str,
        callback: &wasm_bindgen::JsValue,
        passive: Option<bool>,
        keep_closure: impl FnOnce() + 'static,
    ) -> Result<(), String> {
        use wasm_bindgen::JsCast;
        self.check()?;
        match passive {
            Some(passive) => {
                let options = web_sys::AddEventListenerOptions::new();
                options.set_passive(passive);
                target
                    .add_event_listener_with_callback_and_add_event_listener_options(
                        name,
                        callback.unchecked_ref(),
                        &options,
                    )
                    .map_err(|_| format!("could not attach {name}"))?;
            },
            None => {
                target
                    .add_event_listener_with_callback(name, callback.unchecked_ref())
                    .map_err(|_| format!("could not attach {name}"))?;
            },
        }
        let target = target.clone();
        let name = name.to_owned();
        let callback = callback.clone();
        let lifetime = self.clone();
        self.update(|s| s.listeners += 1);
        self.on_dispose(move || {
            let removed = target
                .remove_event_listener_with_callback(&name, callback.unchecked_ref())
                .is_ok();
            lifetime.update(|s| {
                s.listeners -= 1;
                if !removed {
                    s.listener_removal_failures += 1;
                }
            });
            keep_closure();
        });
        Ok(())
    }
}

struct Startup<F: Future> {
    future: Option<Pin<Box<F>>>,
    lifetime: MountLifetime,
}
impl<F: Future> Future for Startup<F> {
    type Output = Result<F::Output, String>;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        if !this.lifetime.admitted() {
            drop(this.future.take());
            this.lifetime.finish_startup();
            return Poll::Ready(Err("mount disposed during startup".into()));
        }
        let replacement = cx.waker().clone();
        let retired = this
            .lifetime
            .0
            .startup_waker
            .borrow_mut()
            .replace(replacement);
        drop(retired);
        let result = this
            .future
            .as_mut()
            .expect("startup already collected")
            .as_mut()
            .poll(cx);
        match result {
            Poll::Pending => Poll::Pending,
            Poll::Ready(output) => {
                drop(this.future.take());
                this.lifetime.finish_startup();
                if this.lifetime.admitted() {
                    Poll::Ready(Ok(output))
                } else {
                    drop(output);
                    Poll::Ready(Err("mount disposed during startup".into()))
                }
            },
        }
    }
}
impl<F: Future> Drop for Startup<F> {
    fn drop(&mut self) {
        drop(self.future.take());
        self.lifetime.finish_startup();
        if self.lifetime.status().phase == MountPhase::Starting {
            self.lifetime.dispose();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    struct WakeCount(AtomicUsize);
    impl std::task::Wake for WakeCount {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    struct Acquisition(Rc<Cell<usize>>);
    impl Future for Acquisition {
        type Output = ();
        fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
            Poll::Pending
        }
    }
    impl Drop for Acquisition {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    #[test]
    fn false_root_liveness_refuses_before_polling_acquisition_and_releases_its_state() {
        let live = Rc::new(Cell::new(false));
        let lifetime = MountLifetime::with_liveness({
            let live = live.clone();
            move || live.get()
        });
        let drops = Rc::new(Cell::new(0));
        let mut pending = Box::pin(lifetime.startup(Acquisition(drops.clone())));
        let waker = Waker::from(Arc::new(WakeCount(AtomicUsize::new(0))));
        let mut cx = Context::from_waker(&waker);
        assert!(
            matches!(pending.as_mut().poll(&mut cx), Poll::Ready(Err(error)) if error == "mount root is no longer live")
        );
        assert_eq!(drops.get(), 1);
        assert_eq!(lifetime.status().phase, MountPhase::Disposed);
        assert!(!lifetime.status().startup_pending);
    }
    struct ReadyAfterRemoval {
        live: Rc<Cell<bool>>,
        polls: Rc<Cell<usize>>,
        output: Option<Acquisition>,
    }
    impl Future for ReadyAfterRemoval {
        type Output = Acquisition;
        fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> {
            let this = self.get_mut();
            this.polls.set(this.polls.get() + 1);
            this.live.set(false);
            Poll::Ready(this.output.take().unwrap())
        }
    }
    #[test]
    fn root_removal_keeps_pending_poll_admitted_but_refuses_ready_output_at_checkpoint() {
        let live = Rc::new(Cell::new(true));
        let lifetime = MountLifetime::with_liveness({
            let live = live.clone();
            move || live.get()
        });
        let polls = Rc::new(Cell::new(0));
        let drops = Rc::new(Cell::new(0));
        let checkpoint = lifetime.clone();
        let acquisition = ReadyAfterRemoval {
            live: live.clone(),
            polls: polls.clone(),
            output: Some(Acquisition(drops.clone())),
        };
        let mut pending = Box::pin(lifetime.startup(async move {
            checkpoint.check()?;
            let acquired = acquisition.await;
            assert!(
                checkpoint.admitted(),
                "root removal alone must not cancel the startup poll"
            );
            let result = checkpoint.check();
            drop(acquired);
            result
        }));
        let waker = Waker::from(Arc::new(WakeCount(AtomicUsize::new(0))));
        let mut cx = Context::from_waker(&waker);
        assert!(
            matches!(pending.as_mut().poll(&mut cx), Poll::Ready(Ok(Err(error))) if error == "mount root is no longer live")
        );
        assert_eq!(polls.get(), 1);
        assert_eq!(drops.get(), 1);
        assert_eq!(lifetime.status().phase, MountPhase::Disposed);
        assert_eq!(lifetime.status().listeners, 0);
        assert!(!lifetime.status().raf_pending);
    }

    #[test]
    fn a_panic_ends_admission_for_every_mount_on_its_thread() {
        let mount = MountLifetime::new();
        mount.begin().unwrap();
        mount.activate().unwrap();
        watch_for_panic();
        std::thread::spawn(|| {
            assert!(std::panic::catch_unwind(|| panic!("another thread")).is_err());
            assert!(stopped_by_panic());
        })
        .join()
        .unwrap();
        assert!(mount.admitted(), "another thread's panic leaves this mount");

        assert!(std::panic::catch_unwind(|| panic!("listener")).is_err());
        assert!(stopped_by_panic());
        assert!(!mount.admitted(), "callbacks stop at the first panic");
        assert_eq!(
            mount.check(),
            Err("a panic stopped this thread's mounts".into())
        );
        assert_eq!(mount.status().phase, MountPhase::Active);
    }

    #[test]
    fn phase_only_wake_admission_stops_at_disposal_request_before_cleanup_completes() {
        let live = Rc::new(Cell::new(true));
        let lifetime = MountLifetime::with_liveness({
            let live = live.clone();
            move || live.get()
        });
        let drops = Rc::new(Cell::new(0));
        let mut pending = Box::pin(lifetime.startup(Acquisition(drops.clone())));
        let waker = Waker::from(Arc::new(WakeCount(AtomicUsize::new(0))));
        let mut cx = Context::from_waker(&waker);
        assert!(pending.as_mut().poll(&mut cx).is_pending());
        assert!(lifetime.admitted());
        live.set(false);
        assert!(
            lifetime.admitted(),
            "passive root removal is not wake disposal"
        );
        assert!(lifetime.dispose());
        assert_eq!(lifetime.status().phase, MountPhase::Disposing);
        assert_eq!(
            drops.get(),
            0,
            "pending acquisition has not yet handled cancellation"
        );
        assert!(
            !lifetime.admitted(),
            "queued wake authority ends before completed cleanup"
        );
        assert!(matches!(
            pending.as_mut().poll(&mut cx),
            Poll::Ready(Err(_))
        ));
        assert_eq!(drops.get(), 1);
        assert_eq!(lifetime.status().phase, MountPhase::Disposed);
        assert!(!lifetime.admitted());
    }

    #[test]
    fn cancellation_wakes_and_releases_actual_startup_future_before_disposed() {
        let lifetime = MountLifetime::new();
        let drops = Rc::new(Cell::new(0));
        let mut pending = Box::pin(lifetime.startup(Acquisition(drops.clone())));
        let wake = Arc::new(WakeCount(AtomicUsize::new(0)));
        let waker = Waker::from(wake.clone());
        let mut cx = Context::from_waker(&waker);
        assert!(pending.as_mut().poll(&mut cx).is_pending());
        assert!(lifetime.dispose());
        assert_eq!(wake.0.load(Ordering::SeqCst), 1);
        assert_eq!(lifetime.status().phase, MountPhase::Disposing);
        assert_eq!(drops.get(), 0);
        assert!(matches!(
            pending.as_mut().poll(&mut cx),
            Poll::Ready(Err(_))
        ));
        assert_eq!(drops.get(), 1);
        assert_eq!(lifetime.status().phase, MountPhase::Disposed);
        assert!(!lifetime.dispose());
    }
    #[test]
    fn cleanup_is_reverse_order_once_and_retained_handle_can_observe_completion() {
        let lifetime = MountLifetime::new();
        lifetime.begin().unwrap();
        lifetime.activate().unwrap();
        lifetime.finish_startup();
        let order = Rc::new(RefCell::new(Vec::new()));
        for id in 0..3 {
            let out = order.clone();
            lifetime.on_dispose(move || out.borrow_mut().push(id));
        }
        let observer = lifetime.clone();
        drop(lifetime);
        assert_eq!(observer.status().phase, MountPhase::Active);
        assert!(observer.dispose());
        assert_eq!(*order.borrow(), [2, 1, 0]);
        assert_eq!(observer.status().phase, MountPhase::Disposed);
        assert!(!observer.dispose());
        assert_eq!(*order.borrow(), [2, 1, 0]);
    }
}
