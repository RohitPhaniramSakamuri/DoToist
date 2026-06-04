//! tachyonfx effect builders, keyed off the app's `Signal`s.

use tachyonfx::{Effect, Interpolation, Motion, fx};

use super::theme;
use crate::app::state::Signal;

/// Build a full-frame effect for a UI signal, if one applies.
pub fn for_signal(sig: Signal) -> Option<Effect> {
    match sig {
        // View switch: cells sweep in from the left over the route-grass bg.
        Signal::ViewChanged => Some(fx::slide_in(
            Motion::LeftToRight,
            14,
            6,
            theme::BG,
            (260, Interpolation::QuadOut),
        )),
        // Modal open: cells coalesce into place.
        Signal::ModalOpened => Some(fx::coalesce((220, Interpolation::SineOut))),
        // Modal close handled by simply removing the overlay (no buffer to dissolve).
        Signal::ModalClosed => None,
        // Completion: a celebratory emerald sweep, the "Gotcha!" flash.
        Signal::TaskCompleted => Some(fx::sweep_in(
            Motion::LeftToRight,
            12,
            8,
            theme::EMERALD,
            (380, Interpolation::QuadOut),
        )),
    }
}

/// The splash sweep-in, played once on startup.
pub fn splash() -> Effect {
    fx::sweep_in(
        Motion::DownToUp,
        24,
        12,
        theme::BG,
        (900, Interpolation::QuadOut),
    )
}
