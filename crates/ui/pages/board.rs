use crate::{action::*, native::Target, widgets::*};
use clipboard_core::{Entry, History};
use objc2_app_kit::*;
use objc2_foundation::{NSString, ns_string};

pub struct Board {
    pub id: u64,
    pub name: Obj<NSTextField>,
    pub options: Obj<NSPopUpButton>,
}

impl Board {
    pub fn new(view: &NSView, target: &Target, history: &History, entry: &Entry) -> Self {
        label(view, rect(25., 20., 400., 29.), "Panoya sabitle", 21., 0.32);
        note(
            view,
            rect(25., 55., 456., 24.),
            "Bir pano seçin veya yeni bir ad yazın. En fazla 32 karakter.",
            13.,
        );
        plate(
            view,
            rect(24., 88., 275., 38.),
            12.,
            &NSColor::textBackgroundColor(),
        );
        let name = field(view, rect(34., 96., 255., 23.), "Pano adı", None);
        name.setStringValue(&NSString::from_str(&entry.board));
        let options = popup(view, target, CHOOSE_BOARD, rect(310., 91., 165., 32.));
        options.addItemWithTitle(ns_string!("Mevcut panolar"));
        for board in history.boards() {
            options.addItemWithTitle(&NSString::from_str(&board));
        }
        options.setEnabled(options.numberOfItems() > 1);
        pill(
            view,
            target,
            ESCAPE,
            rect(220., 153., 115., 34.),
            "Vazgeç",
            false,
        );
        pill(
            view,
            target,
            SAVE_BOARD,
            rect(345., 153., 130., 34.),
            "Sabitle   ↵",
            true,
        );
        Self {
            id: entry.id,
            name,
            options,
        }
    }
}
