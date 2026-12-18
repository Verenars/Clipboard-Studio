//! Reuse live card views when selection, filtering or scrolling changes.
use super::{Card, EmptyState, Shelf, Target};
use crate::widgets::{muted, rect, symbol, tint};
use crate::{action::*, widgets::Obj};
use clipboard_core::{Filter, History};
use clipboard_presentation::{Browse, TABS};
use objc2_app_kit::*;
use objc2_foundation::{NSString, ns_string};
use std::time::{SystemTime, UNIX_EPOCH};

fn system_icon(name: &str) -> Option<Obj<NSImage>> {
    let id = match name {
        "Safari" => "com.apple.Safari",
        "Mesajlar" | "Messages" => "com.apple.MobileSMS",
        "Önizleme" | "Preview" => "com.apple.Preview",
        "Notlar" | "Notes" => "com.apple.Notes",
        "Finder" => "com.apple.finder",
        "Terminal" => "com.apple.Terminal",
        "Zed" => "dev.zed.Zed",
        "Xcode" => "com.apple.dt.Xcode",
        _ => return None,
    };
    let ws = NSWorkspace::sharedWorkspace();
    let path = ws
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(id))?
        .path()?;
    Some(ws.iconForFile(&path))
}

/// A short pool may not yet cover the visible range. Slots retained from a
/// previous, longer result must be empty beyond the last visible item.
fn matches_visible(mut cards: impl Iterator<Item = Option<u64>>, b: &Browse) -> bool {
    let mut visible = b.ids.iter().skip(b.offset).take(b.slots).copied();
    cards.all(|id| id == visible.next()) && visible.next().is_none()
}

impl Shelf {
    pub fn hit(&self, event: &NSEvent) -> Option<(usize, Obj<NSView>)> {
        self.cards
            .iter()
            .enumerate()
            .find_map(|(slot, card)| card.hit(event).map(|v| (slot, v)))
    }

    pub fn selected_board(&self) -> String {
        let i = self.boards.indexOfSelectedItem().saturating_sub(1);
        self.names.get(i as usize).cloned().unwrap_or_default()
    }

    pub fn displays(&self, b: &Browse) -> bool {
        matches_visible(self.cards.iter().map(Card::id), b)
    }

    /// Navigation within the same visible range only changes selection.
    /// Fall back to the full refresh if even one visible item has changed.
    pub fn select(&mut self, history: &History, b: &Browse) -> bool {
        if !self.displays(b) {
            return false;
        }
        for (slot, card) in self.cards.iter_mut().enumerate() {
            if let Some(id) = card.id() {
                card.select(if b.marked.is_empty() {
                    slot + b.offset == b.selected
                } else {
                    b.marked.contains(&id)
                });
            }
        }
        self.update_selection(history, b);
        true
    }

    /// Rotate views for adjacent scrolls. Images already visible move with
    /// their views instead of getting decoded in every new slot.
    fn reuse(&mut self, b: &Browse) {
        let n = self.cards.len();
        let Some(first) = b.ids.get(b.offset) else {
            return;
        };
        let shift = if let Some(i) = self.cards.iter().position(|c| c.id() == Some(*first)) {
            i
        } else if let Some(old) = self.cards.first().and_then(Card::id)
            && let Some(i) = b
                .ids
                .iter()
                .skip(b.offset)
                .take(n)
                .position(|id| *id == old)
        {
            n - i
        } else {
            return;
        };
        if shift == 0 || shift >= n {
            return;
        }
        self.cards.rotate_left(shift);
        for (i, card) in self.cards.iter().enumerate() {
            card.relocate(i);
        }
    }

    pub fn update(
        &mut self,
        target: &Target,
        history: &History,
        b: &Browse,
        status: &str,
        direct: bool,
        permission: bool,
    ) {
        let names = history.boards();
        if names != self.names
            || self.boards.numberOfItems() == 0
            || self.locks != history.settings.locked
        {
            self.locks = history.settings.locked.clone();
            self.boards.removeAllItems();
            self.boards.addItemWithTitle(ns_string!("Panolar"));
            for name in &names {
                let title = if history.settings.locked.contains(name) {
                    format!("🔒 {name}")
                } else {
                    format!("•  {name}")
                };
                self.boards.addItemWithTitle(&NSString::from_str(&title));
            }
            self.names = names;
        }
        self.boards.selectItemAtIndex(
            self.names
                .iter()
                .position(|s| s == &b.board)
                .map_or(0, |i| i as isize + 1),
        );
        self.boards
            .setToolTip(Some(ns_string!("Kartı bir panoya eklemek için ⇧⌘N")));
        self.boards.setEnabled(!self.names.is_empty());
        if self.search.stringValue().to_string() != b.query {
            self.search.setStringValue(&NSString::from_str(&b.query));
        }
        for (i, (button, bg)) in self.buttons.iter().enumerate() {
            let active = !b.queuing && TABS[i] == b.filter && b.board.is_empty();
            bg.setHidden(!active);
            button.setContentTintColor(Some(&*if active {
                tint()
            } else {
                NSColor::labelColor()
            }));
        }
        self.smart
            .setContentTintColor(Some(&*if b.suggest_for.is_some() {
                tint()
            } else {
                muted()
            }));
        let paused = history.settings.paused;
        self.pause.setImage(
            symbol(
                if paused {
                    "play.circle.fill"
                } else {
                    "pause.circle"
                },
                17.,
            )
            .as_deref(),
        );
        self.pause.setToolTip(Some(&NSString::from_str(if paused {
            "Kayda devam et  ⌘T"
        } else {
            "Kaydı duraklat  ⌘T"
        })));
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |t| t.as_secs());
        let entries: Vec<_> = b
            .ids
            .iter()
            .skip(b.offset)
            .take(b.slots)
            .filter_map(|id| history.get(*id))
            .collect();
        // Reserve the small Rust pool once. Native controls are created only
        // for occupied slots and reused across captures, filters and scrolls.
        if self.cards.len() < entries.len() {
            self.cards.reserve_exact(b.slots - self.cards.len());
            let size = self.card_size;
            for slot in self.cards.len()..entries.len() {
                let x = 18. + (size.width + 10.) * slot as f64;
                self.cards.push(Card::new(
                    &self.card_area,
                    target,
                    slot,
                    rect(x, 0., size.width, size.height),
                    self.compact,
                ));
            }
        }
        self.reuse(b);
        if entries.iter().any(|e| !self.apps.contains_key(&e.source)) {
            let running = NSWorkspace::sharedWorkspace().runningApplications();
            for entry in &entries {
                if self.apps.contains_key(&entry.source) {
                    continue;
                }
                let found = running
                    .iter()
                    .find(|a| {
                        a.localizedName()
                            .is_some_and(|n| n.to_string() == entry.source)
                    })
                    .and_then(|a| a.icon())
                    .or_else(|| system_icon(&entry.source));
                if let Some(img) = found.or_else(|| symbol("app.dashed", 16.)) {
                    self.apps.insert(entry.source.clone(), img);
                }
            }
        }
        for (slot, card) in self.cards.iter_mut().enumerate() {
            if let Some(entry) = entries.get(slot) {
                card.set_click_hint(history.settings.direct, direct);
                card.update(
                    entry,
                    if b.marked.is_empty() {
                        slot + b.offset == b.selected
                    } else {
                        b.marked.contains(&entry.id)
                    },
                    now,
                    &self.apps,
                );
            } else {
                card.clear()
            }
        }
        let empty = b.ids.is_empty();
        if empty {
            let (heading, detail) = if b.queuing {
                (
                    "Yapıştırma sırası boş",
                    "Geçmiş’te kartları seçip ⇧⌘C ile sıraya ekleyin.",
                )
            } else if paused {
                (
                    "Kayıt duraklatıldı",
                    "Sağ üstteki oynat düğmesiyle kayda devam edin.",
                )
            } else if permission {
                (
                    "Pano izni gerekiyor",
                    "Sistem Ayarları’nda Clipboard Studio için diğer uygulamalardan yapıştırmaya izin verin.",
                )
            } else if !b.query.is_empty() {
                (
                    "Eşleşme bulunamadı",
                    "Aramayı kısaltın veya başka bir içerik türü seçin.",
                )
            } else if b.filter == Filter::Pinned {
                (
                    "Sabitlenenler burada",
                    "Bir kartın iğnesine tıklayın veya ⌘P tuşlarına basın.",
                )
            } else if b.filter != Filter::All {
                (
                    "Bu türde kayıt yok",
                    "Tüm kartları görmek için Geçmiş’i seçin.",
                )
            } else {
                (
                    "Clipboard Studio",
                    if direct {
                        "⌘C ile kopyalayın. Yapıştırmak için karta tıklayın, önizlemek için Boşluk’a basın."
                    } else {
                        "⌘C ile kopyalayın. Kartı seçip ↩ ile kullanın, Boşluk ile önizleyin."
                    },
                )
            };
            let state = self
                .empty
                .get_or_insert_with(|| EmptyState::new(&self.card_area));
            state.view.setHidden(false);
            state.heading.setStringValue(&NSString::from_str(heading));
            state.detail.setStringValue(&NSString::from_str(detail));
        } else if let Some(state) = &self.empty {
            state.view.setHidden(true);
        }
        self.stack
            .setTitle(&NSString::from_str(&format!("Sıra  {}", b.stack.len())));
        self.stack.setContentTintColor(Some(&*if b.queuing {
            tint()
        } else {
            NSColor::labelColor()
        }));
        self.info.setStringValue(&NSString::from_str(status));
        self.info.setToolTip(Some(&NSString::from_str(status)));
        self.use_button.setTitle(&NSString::from_str(if direct {
            "Yapıştır   ↵"
        } else {
            "Kopyala   ↵"
        }));
        self.use_button.setEnabled(!empty);
        self.update_selection(history, b);
    }

    fn update_selection(&self, history: &History, b: &Browse) {
        let empty = b.ids.is_empty();
        let count = if b.marked.len() > 1 {
            format!("{} seçili", b.marked.len())
        } else if empty {
            "0 kayıt".into()
        } else {
            format!("{} / {} kayıt", b.selected + 1, b.ids.len())
        };
        self.count.setStringValue(&NSString::from_str(&count));
        let locked = b.unlocked.is_some();
        let can_plain = if b.marked.is_empty() {
            b.current()
                .and_then(|id| history.get(id))
                .is_some_and(|e| e.kind() != Filter::Images)
        } else {
            b.marked
                .iter()
                .all(|id| history.get(*id).is_some_and(|e| e.kind() != Filter::Images))
        };
        for tool in &self.tools {
            let allowed = match tool.tag() {
                PLAIN => can_plain,
                ASSIGN | DELETE => !locked,
                _ => true,
            };
            if tool.isEnabled() != (!empty && allowed) {
                tool.setEnabled(!empty && allowed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_requires_all_visible_slots_and_no_stale_cards() {
        let mut b = Browse::default();
        assert!(matches_visible([].into_iter(), &b));
        b.ids = vec![10, 20, 30, 40];
        b.offset = 1;
        b.slots = 2;
        assert!(!matches_visible([].into_iter(), &b));
        assert!(!matches_visible([Some(20)].into_iter(), &b));
        assert!(matches_visible([Some(20), Some(30)].into_iter(), &b));
        b.ids.truncate(2);
        assert!(!matches_visible([Some(20), Some(30)].into_iter(), &b));
        assert!(matches_visible([Some(20), None].into_iter(), &b));
        b.ids.clear();
        b.offset = 0;
        assert!(matches_visible([None, None].into_iter(), &b));
    }
}
