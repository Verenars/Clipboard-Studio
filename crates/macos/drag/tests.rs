use super::*;
use objc2_app_kit::NSPasteboardItem;

#[test]
fn only_an_external_copy_is_offered() {
    assert_eq!(
        operations(NSDraggingContext::OutsideApplication),
        NSDragOperation::Copy
    );
    assert_eq!(
        operations(NSDraggingContext::WithinApplication),
        NSDragOperation::None
    );
}

#[test]
fn scaled_preview_is_centered_and_bounded() {
    let rect = preview_frame(NSPoint::new(100., 80.), NSSize::new(300., 256.));
    assert_eq!(rect.size, NSSize::new(150., 128.));
    assert_eq!(rect.origin, NSPoint::new(25., 16.));
}

#[test]
fn files_and_images_retain_their_native_representations() -> Result<(), &'static str> {
    objc2::rc::autoreleasepool(|_| {
        let files = Content::Files(vec![
            "file:///tmp/one%20test".into(),
            "file:///tmp/two".into(),
        ]);
        let items = writers(&files).ok_or("missing file list")?;
        assert_eq!(items.len(), 2);
        for writer in &*items {
            let object: &AnyObject = (*writer).as_ref();
            let item = object
                .downcast_ref::<NSPasteboardItem>()
                .ok_or("missing item")?;
            assert!(item.types().containsObject(ns_string!("public.file-url")));
        }
        let image = Content::Image {
            data: vec![0, 1, 2],
            png: true,
        };
        let item = writers(&image)
            .and_then(|items| items.firstObject())
            .ok_or("missing image")?;
        let object: &AnyObject = (*item).as_ref();
        let data = object
            .downcast_ref::<NSPasteboardItem>()
            .and_then(|item| item.dataForType(ns_string!("public.png")))
            .ok_or("missing image data")?;
        assert_eq!(data.to_vec(), [0, 1, 2]);
        Ok(())
    })
}

#[test]
fn url_flavor_preserves_text_and_excludes_local_or_active_schemes() -> Result<(), &'static str> {
    objc2::rc::autoreleasepool(|_| {
        // Check the actual native writer. An unsafe link must still drag as text.
        let url_flavor = |plain: &str| {
            let content = Content::Text {
                plain: plain.into(),
                rich: None,
            };
            let writer = writers(&content)
                .and_then(|items| items.firstObject())
                .ok_or("missing writer")?;
            let object: &AnyObject = (*writer).as_ref();
            let item = object
                .downcast_ref::<NSPasteboardItem>()
                .ok_or("missing item")?;
            let text = item
                .stringForType(ns_string!("public.utf8-plain-text"))
                .ok_or("missing text")?;
            assert_eq!(text.to_string(), plain);
            Ok::<_, &'static str>(
                item.stringForType(ns_string!("public.url"))
                    .map(|s| s.to_string()),
            )
        };
        for raw in [
            "file:///tmp/item",
            "javascript:alert(1)",
            "https://a.b/ note",
            "https://",
            "https://example.com%0d%0A/",
            "mailto:hello@example.org?subject=x%0aBcc:other",
            "https://name:secret@example.com",
            "https://name@example.com",
        ] {
            assert!(url_flavor(raw)?.is_none());
        }
        for raw in ["HTTPS://example.org/ABC", "mailto:example@example.org"] {
            assert!(url_flavor(raw)?.is_some());
        }
        let plain = " https://example.org/a?q=42 ";
        assert_eq!(url_flavor(plain)?.as_deref(), Some(plain.trim()));
        Ok(())
    })
}
