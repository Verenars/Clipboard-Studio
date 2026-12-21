mod navigation {
    use crate::*;
    use clipboard_core::Content;

    #[test]
    fn navigation_stays_in_view() {
        let mut browse = Browse {
            ids: (1..=18).collect(),
            ..Browse::default()
        };
        browse.step(-100);
        assert_eq!(browse.selected, 0);
        browse.select(50);
        assert_eq!((browse.selected, browse.offset), (17, 11));
        browse.step(-8);
        assert_eq!((browse.selected, browse.offset), (9, 9));
        browse.next_filter(true);
        assert_eq!(browse.filter, Filter::Files);
        browse.next_filter(false);
        assert_eq!(browse.filter, Filter::All);
    }

    #[test]
    fn preserves_selection_on_arrival_and_deletion() -> Result<(), &'static str> {
        let mut h = History::new();
        let add = |h: &mut History, text: &str| {
            h.push(
                Content::Text {
                    plain: text.to_string(),
                    rich: None,
                },
                "Test".into(),
            )
            .map_err(|_| "push")
        };
        let first = add(&mut h, "ilk")?;
        let mut b = Browse::default();
        b.refresh(&h, true, |_, _| None);
        let second = add(&mut h, "son")?;
        b.refresh(&h, false, |_, _| None);
        assert_eq!(b.current(), Some(first));
        assert!(h.take(first).is_some());
        b.refresh(&h, false, |_, _| None);
        assert_eq!(b.current(), Some(second));
        assert!(h.take(second).is_some());
        b.refresh(&h, false, |_, _| None);
        assert_eq!(b.current(), None);
        Ok(())
    }
}

mod selection {
    use crate::*;
    use clipboard_core::Content;

    #[test]
    fn replacing_a_card_preserves_the_range_anchor_and_queue_order() -> Result<(), &'static str> {
        let mut h = History::new();
        let image = |n| Content::Image {
            data: vec![n],
            png: true,
        };
        let mut b = Browse::default();
        for n in 1..=4 {
            h.push(image(n), "Test".into()).map_err(|_| "image")?;
        }
        b.refresh(&h, true, |_, _| None);
        let [a, old, c, d] = b.ids[..] else {
            return Err("four cards expected");
        };
        b.stack = vec![d, old, a];
        b.select(1);
        b.choose(2, true, false);
        let new = h.replace(old, image(5)).map_err(|_| "rotate")?;
        b.replace_id(old, new);
        b.refresh(&h, false, |_, _| None);
        assert_eq!(b.current(), Some(c));
        assert_eq!(b.selection(), [new, c]);
        assert_eq!(b.stack, [d, new, a]);
        b.choose(3, true, false);
        assert_eq!(b.selection(), [new, c, d]);
        Ok(())
    }

    #[test]
    fn ranges_and_queue_keep_explicit_order() {
        let mut b = Browse {
            ids: vec![7, 8, 9, 10],
            ..Browse::default()
        };
        b.choose(2, true, false);
        assert_eq!(b.selection(), [7, 8, 9]);
        b.choose(1, true, false);
        assert_eq!(b.selection(), [7, 8]);
        b.choose(3, false, true);
        b.choose(0, false, true);
        assert_eq!(b.selection(), [8, 10]);
        b.enqueue();
        b.enqueue();
        assert_eq!(b.stack, [8, 10]);
    }

    #[test]
    fn suggestion_ranking_never_changes_history() -> Result<(), &'static str> {
        let mut h = History::new();
        let code = h
            .push(
                Content::Text {
                    plain: "fn run() {}".into(),
                    rich: None,
                },
                "Zed".into(),
            )
            .map_err(|_| "code")?;
        let link = h
            .push(
                Content::Text {
                    plain: "https://example.com".into(),
                    rich: None,
                },
                "Safari".into(),
            )
            .map_err(|_| "link")?;
        let mut b = Browse {
            suggest_for: Some("Xcode".into()),
            ..Browse::default()
        };
        b.refresh(&h, true, |_, _| None);
        assert_eq!(b.current(), Some(code));
        assert_eq!(h.items()[0].id, link);
        b.suggest_for = None;
        b.refresh(&h, true, |_, _| None);
        assert_eq!(b.current(), Some(link));
        Ok(())
    }

    #[test]
    fn board_lock_removes_queued_and_selected_ids() -> Result<(), &'static str> {
        let mut h = History::new();
        let id = h
            .push(
                Content::Text {
                    plain: "a".into(),
                    rich: None,
                },
                "Test".into(),
            )
            .map_err(|_| "push")?;
        h.assign_board(id, "Kişisel");
        let mut b = Browse::default();
        b.refresh(&h, true, |_, _| None);
        b.enqueue();
        b.marked = vec![id];
        assert!(h.set_locked("Kişisel", true));
        b.refresh(&h, false, |_, _| None);
        assert!(b.stack.is_empty() && b.selection().is_empty());
        b.board = "Kişisel".into();
        b.unlocked = Some(b.board.clone());
        b.refresh(&h, true, |_, _| None);
        assert_eq!(b.current(), Some(id));
        b.board.clear();
        b.refresh(&h, true, |_, _| None);
        assert!(b.unlocked.is_none() && b.current().is_none());
        Ok(())
    }
}

mod queue {
    use crate::*;
    use clipboard_core::Content;

    #[test]
    fn reordered_queue_matches_visibility_after_edits_and_recopies() -> Result<(), &'static str> {
        let mut history = History::new();
        let text = |n| Content::Text {
            plain: format!("clip {n}"),
            rich: None,
        };
        let mut b = Browse {
            queuing: true,
            ..Browse::default()
        };
        for i in 0..120 {
            let id = history.push(text(i), "Notes".into()).map_err(|_| "clip")?;
            if i % 5 != 0 {
                b.stack.push(id);
            }
        }
        let verify = |b: &mut Browse, history: &History| {
            let expected: Vec<_> = b
                .stack
                .iter()
                .copied()
                .filter(|id| history.visible(*id, None))
                .collect();
            b.refresh(history, false, |_, _| None);
            assert_eq!(b.stack, expected);
            assert_eq!(b.ids, expected);
        };
        b.stack.rotate_right(17);
        verify(&mut b, &history);
        verify(&mut b, &history);
        b.stack.swap(2, 70);
        verify(&mut b, &history);
        let first = b.stack[0];
        assert!(history.assign_board(first, "Private"));
        assert!(history.set_locked("Private", true));
        b.board = "Private".into();
        b.unlocked = Some(b.board.clone());
        verify(&mut b, &history);
        assert!(!b.stack.contains(&first));
        assert!(history.take(b.stack[45]).is_some());
        history
            .push(text(120), "Notes".into())
            .map_err(|_| "replacement")?;
        history
            .push(text(1), "Safari".into())
            .map_err(|_| "recopy")?;
        b.stack.extend([u64::MAX, 0]);
        verify(&mut b, &history);
        assert!(history.set_locked("Private", false));
        verify(&mut b, &history);
        history.clear_all();
        verify(&mut b, &history);
        assert!(b.stack.is_empty());
        Ok(())
    }

    #[test]
    fn selection_suffix_is_rechecked_after_a_lock_or_removal() -> Result<(), &'static str> {
        let mut history = History::new();
        for i in 0..42 {
            history
                .push(
                    Content::Text {
                        plain: format!("clip {i}"),
                        rich: None,
                    },
                    "App".into(),
                )
                .map_err(|_| "clip")?;
        }
        let ids: Vec<_> = history.items().iter().map(|entry| entry.id).collect();
        let mut b = Browse {
            marked: ids[3..35].to_vec(),
            ..Browse::default()
        };
        b.enqueue();
        b.prune_queue(&history);
        assert_eq!(b.stack, ids[3..35]);
        assert!(history.assign_board(ids[19], "Private"));
        assert!(history.set_locked("Private", true));
        b.prune_queue(&history);
        assert!(!b.stack.contains(&ids[19]));
        assert!(history.set_locked("Private", false));
        assert!(history.take(ids[22]).is_some());
        b.prune_queue(&history);
        let expected: Vec<_> = ids[3..35]
            .iter()
            .copied()
            .filter(|id| *id != ids[19] && *id != ids[22])
            .collect();
        assert_eq!(b.stack, expected);
        let capacity = b.stack.capacity();
        b.stack.clear();
        b.marked = ids[4..21].to_vec();
        b.enqueue();
        assert_eq!(b.stack, b.marked);
        assert_eq!(b.stack.capacity(), capacity);
        Ok(())
    }

    #[test]
    fn bulk_queue_drops_deleted_and_locked_entries_without_reordering() -> Result<(), &'static str>
    {
        let mut h = History::new();
        let mut b = Browse::default();
        for n in 0..80 {
            let id = h
                .push(
                    Content::Text {
                        plain: format!("kart {n}"),
                        rich: None,
                    },
                    "App".into(),
                )
                .map_err(|_| "kart")?;
            if n % 3 == 0 {
                h.assign_board(id, "Kilitli");
            }
            b.stack.push(id);
        }
        h.set_locked("Kilitli", true);
        assert!(h.take(b.stack[4]).is_some());
        let expected: Vec<_> = b
            .stack
            .iter()
            .copied()
            .filter(|id| h.visible(*id, None))
            .collect();
        b.queuing = true;
        b.refresh(&h, true, |_, _| None);
        assert_eq!(b.ids, expected);
        b.dequeue(&expected[..20]);
        assert_eq!(b.stack, expected[20..]);
        b.queuing = false;
        b.board = "Kilitli".into();
        b.refresh(&h, true, |_, _| None);
        assert!(b.ids.is_empty());
        b.choose(0, true, false);
        assert!(b.selection().is_empty());
        Ok(())
    }

    #[test]
    fn filtered_suggestions_are_stable_and_never_add_hidden_results() -> Result<(), &'static str> {
        let mut h = History::new();
        let mut ids = Vec::new();
        for text in [
            "https://a.test/tur",
            "https://a.test/hidden",
            "https://a.test/tur2",
            "tur",
        ] {
            ids.push(
                h.push(
                    Content::Text {
                        plain: text.to_owned(),
                        rich: None,
                    },
                    "Notes".into(),
                )
                .map_err(|_| "kart")?,
            );
        }
        let mut b = Browse {
            query: "tur".into(),
            suggest_for: Some("Safari".into()),
            ..Default::default()
        };
        b.refresh(&h, true, |_, _| None);
        assert_eq!(b.ids, [ids[2], ids[0], ids[3]]);
        Ok(())
    }
}
