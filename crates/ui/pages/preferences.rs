use crate::{action::*, native::Target, widgets::*};
use clipboard_core::History;
use clipboard_core::{PANEL_SHORTCUT_COUNT, WIN_V};
use objc2::MainThreadOnly;
use objc2_app_kit::*;
use objc2_foundation::{NSString, ns_string};

pub struct Preferences {
    pub excluded: Obj<NSTextField>,
    pub message: Obj<NSTextField>,
    shortcut: Obj<NSPopUpButton>,
    limit: Obj<NSPopUpButton>,
    retention: Obj<NSPopUpButton>,
}

impl Preferences {
    const SHORTCUTS: [usize; PANEL_SHORTCUT_COUNT] = [WIN_V, 0, 1, 2];
    const LIMITS: [usize; 6] = [100, 250, 500, 1000, 2500, 5000];
    const DAYS: [usize; 5] = [1, 7, 30, 90, 0];

    /// Read the actual preference, including zero for unlimited retention.
    /// An unselected popup or a different control has no numerical value.
    pub fn value(&self, tag: isize) -> Option<usize> {
        let (popup, choices): (&NSPopUpButton, &[usize]) = match tag {
            SHORTCUT => (&self.shortcut, &Self::SHORTCUTS),
            LIMIT => (&self.limit, &Self::LIMITS),
            RETAIN => (&self.retention, &Self::DAYS),
            _ => return None,
        };
        let selected = usize::try_from(popup.indexOfSelectedItem()).ok()?;
        choices.get(selected).copied()
    }

    pub fn new(
        view: &NSView,
        target: &Target,
        history: &History,
        status: &str,
        login_enabled: bool,
        archive_unreadable: bool,
    ) -> Self {
        let s = &history.settings;
        let action = |tag, frame, title: &str, glyph: &str| {
            let control = button(view, target, tag, frame, title);
            control.setBordered(true);
            control.setBezelStyle(NSBezelStyle::Push);
            control.setFont(Some(&NSFont::systemFontOfSize(13.)));
            if !glyph.is_empty()
                && let Some(image) = symbol(glyph, 13.)
            {
                control.setImage(Some(&image));
                control.setImagePosition(NSCellImagePosition::ImageLeading);
                control.setImageHugsTitle(true);
            }
            control.setFrame(frame);
            control
        };

        action(
            SETTINGS,
            rect(20., 12., 136., 32.),
            "Geçmişe dön",
            "chevron.backward",
        );
        action(
            EXPORT,
            rect(485., 12., 124., 32.),
            "Yedekle…",
            "square.and.arrow.up",
        );
        action(
            IMPORT,
            rect(615., 12., 125., 32.),
            "İçe aktar…",
            "square.and.arrow.down",
        );

        const GENERAL: f64 = 22.;
        const PRIVACY: f64 = 389.;
        const WIDTH: f64 = 349.;
        for (x, title) in [(GENERAL, "Genel"), (PRIVACY, "Geçmiş ve gizlilik")] {
            label(view, rect(x + 4., 58., WIDTH - 8., 22.), title, 13.5, 0.30);
            plate(
                view,
                rect(x, 84., WIDTH, 230.),
                14.,
                &NSColor::controlBackgroundColor(),
            );
        }

        // Share a baseline and trailing margin across AppKit's different
        // control sizes. The switch keeps its system-provided intrinsic size.
        let row = |x: f64, index: usize, glyph: &str, title: &str| {
            let y = 89. + index as f64 * 44.;
            if index > 0 {
                plate(
                    view,
                    rect(x + 42., y, WIDTH - 56., 1.),
                    0.,
                    &NSColor::separatorColor(),
                );
            }
            icon(view, rect(x + 14., y + 13., 18., 18.), glyph, &muted());
            label(view, rect(x + 41., y + 13., 174., 20.), title, 13., 0.);
            y
        };

        for (x, index, tag, glyph, title, on, help) in [
            (
                GENERAL,
                1,
                LAUNCH,
                "power",
                "Oturum açınca başlat",
                login_enabled,
                "Mac’te oturum açtığınızda Clipboard Studio’yu başlatır.",
            ),
            (
                GENERAL,
                2,
                COMPACT,
                "rectangle.compress.vertical",
                "Kompakt kartlar",
                s.compact,
                "Panelde daha küçük kartlar gösterir.",
            ),
            (
                GENERAL,
                3,
                DIRECT,
                "doc.on.clipboard",
                "Tek tıkla yapıştır",
                s.direct,
                "Karta tek tıkla önceki uygulamaya yapıştırır. macOS’te hedef uygulama için denetim izni gerekir.",
            ),
            (
                PRIVACY,
                0,
                PERSIST,
                "internaldrive",
                "Diske kaydet",
                s.persistent,
                "Yerel arşiv şifrelenmez. Bu ayar kapatıldığında arşiv silinir.",
            ),
            (
                PRIVACY,
                1,
                IMAGES,
                "photo",
                "Görselleri kaydet",
                s.capture_images,
                "Yeni PNG ve TIFF görsellerini geçmişe ekler.",
            ),
            (
                PRIVACY,
                2,
                PROTECT,
                "key",
                "Gizli anahtarları atla",
                s.skip_secrets,
                "Bilinen anahtar kalıplarını atlar. Her parolayı tanıyamaz.",
            ),
        ] {
            let y = row(x, index, glyph, title);
            let switch =
                NSSwitch::initWithFrame(NSSwitch::alloc(view.mtm()), rect(0., 0., 40., 24.));
            switch.setTag(tag);
            switch.setState(if on {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
            switch.setToolTip(Some(&NSString::from_str(help)));
            set_name(&switch, title);
            // SAFETY: The application keeps Target alive while this window
            // exists. Its switchAction: method accepts exactly one NSSwitch.
            unsafe {
                switch.setTarget(Some(target));
                switch.setAction(Some(objc2::sel!(switchAction:)));
            }
            switch.sizeToFit();
            let size = switch.frame().size;
            switch.setFrameOrigin(objc2_foundation::NSPoint::new(
                x + WIDTH - 14. - size.width,
                (y + (44. - size.height) / 2.).round(),
            ));
            view.addSubview(&switch);
        }

        let menu = |x: f64, index, glyph, title, tag, options: &[usize], selected| {
            let y = row(x, index, glyph, title);
            let control = popup(view, target, tag, rect(x + 213., y + 7., 126., 30.));
            set_name(&control, title);
            for (index, &value) in options.iter().enumerate() {
                let text = match tag {
                    SHORTCUT => clipboard_presentation::shortcut_name(value).to_owned(),
                    LIMIT => format!("{value} kart"),
                    _ if value == 0 => "Süresiz".to_owned(),
                    _ => format!("{value} gün"),
                };
                control.addItemWithTitle(&NSString::from_str(&text));
                if value == selected {
                    control.selectItemAtIndex(index as isize);
                }
            }
            control
        };
        let shortcut = menu(
            GENERAL,
            0,
            "keyboard",
            "Panel kısayolu",
            SHORTCUT,
            &Self::SHORTCUTS,
            s.shortcut,
        );
        shortcut.setToolTip(Some(ns_string!(
            "⌃, Control tuşudur. Windows tuşunuz Control olarak eşlenmişse ⌃V için Win+V kullanabilirsiniz."
        )));
        let y = row(GENERAL, 4, "hand.raised", "Pano ve yapıştırma");
        action(
            PERMISSION,
            rect(GENERAL + 208., y + 6., 131., 32.),
            "macOS izinleri…",
            "",
        );
        let limit = menu(
            PRIVACY,
            3,
            "number",
            "Kayıt sınırı",
            LIMIT,
            &Self::LIMITS,
            s.limit,
        );
        let retention = menu(
            PRIVACY,
            4,
            "calendar",
            "Saklama süresi",
            RETAIN,
            &Self::DAYS,
            s.retention_days as usize,
        );

        label(
            view,
            rect(26., 335., 708., 22.),
            "Hariç tutulan uygulamalar",
            13.5,
            0.30,
        );
        note(
            view,
            rect(26., 358., 708., 20.),
            "Adları veya paket kimliklerini virgülle ayırın. Kaynak uygulama kopyalama anında tahmin edilir.",
            12.5,
        );
        let excluded = NSTextField::textFieldWithString(
            &NSString::from_str(&s.excluded.join(", ")),
            view.mtm(),
        );
        set_name(&excluded, "Hariç tutulan uygulamalar");
        excluded.setUsesSingleLineMode(true);
        excluded.setPlaceholderString(Some(ns_string!(
            "Örn. 1Password, Bitwarden, com.apple.Passwords"
        )));
        excluded.setFrame(rect(24., 385., 606., 26.));
        view.addSubview(&excluded);
        action(EXCLUDE, rect(638., 382., 102., 32.), "Kaydet", "")
            .setKeyEquivalent(ns_string!("\r"));

        let notice = if s.persistent {
            "Yerel arşiv şifrelenmez. Diske kaydı kapatınca arşiv silinir. Sabit kartların süresi dolmaz."
        } else {
            "Geçmiş yalnızca bellekte. Çıkınca sabitler ve panolar da silinir. Yerel disk arşivi şifrelenmez."
        };
        icon(view, rect(25., 438., 16., 16.), "info.circle", &muted());
        note(view, rect(48., 437., 690., 21.), notice, 12.5);
        let mut width = 710.;
        if archive_unreadable {
            action(
                NEW_ARCHIVE,
                rect(584., 465., 156., 32.),
                "Yeni arşiv başlat…",
                "",
            );
            width -= 160.;
        }
        let message = label(view, rect(25., 472., width, 21.), status, 13., 0.18);
        message.setTextColor(Some(&NSColor::controlAccentColor()));
        plate(
            view,
            rect(22., 506., 716., 1.),
            0.,
            &NSColor::separatorColor(),
        );

        action(QUIT, rect(20., 521., 112., 32.), "Çık   ⌘Q", "");
        action(
            CLEAR,
            rect(389., 521., 187., 32.),
            "Sabitler hariç temizle",
            "",
        );
        action(
            CLEAR_ALL,
            rect(582., 521., 158., 32.),
            if s.locked.is_empty() {
                "Tümünü sil"
            } else {
                "Kilitsizleri sil"
            },
            "trash",
        )
        .setHasDestructiveAction(true);

        Self {
            excluded,
            message,
            shortcut,
            limit,
            retention,
        }
    }
}
