#![cfg_attr(not(test), warn(unused_crate_dependencies))]
#![warn(clippy::print_stdout, clippy::print_stderr)]
#![cfg_attr(target_pointer_width = "64", warn(clippy::trivially_copy_pass_by_ref))]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![forbid(unsafe_code)]
#![no_std]

extern crate alloc;

pub use anymore;

mod element;
mod element_splice;
mod message;
mod message_context;
mod reactive_trace;
mod view;
mod view_ctx;
mod view_sequence;

mod view_sequences;
mod views;

pub use self::element::{AnyElement, Mut, NoElement, SuperElement, ViewElement};
pub use self::element_splice::{AppendVec, ElementSplice};
pub use self::message::{DynMessage, MessageResult, SendMessage};
pub use self::message_context::MessageCtx;
pub use self::view::{View, ViewMarker};
pub use self::view_ctx::{ViewId, ViewPathTracker};
pub use self::view_sequence::{Count, ViewSequence};
pub use self::views::{
    Lens, MapMessage, MapState, Memoize, OrphanView, lens, map_action, map_message_result,
    map_state, memoize,
};

pub use self::views::AnyView;
