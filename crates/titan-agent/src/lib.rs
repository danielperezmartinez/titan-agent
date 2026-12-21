//! Library side of titan-agent: the pieces of the interface that do not need
//! a window, exposed so their behaviour can be tested from `tests/`.

pub mod chat;
pub mod chat_look;
pub mod composer;
pub mod composer_marks;
pub mod composer_menu;
pub mod conversation;
pub mod demo;
pub mod keys;
pub mod markdown;
pub mod narrow;
pub mod panes;
pub mod pictures;
pub mod pulse;
pub mod reorder;
pub mod scrollbar;
pub mod selection;
pub mod undo;
