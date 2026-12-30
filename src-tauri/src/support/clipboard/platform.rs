//! What only macOS can do: putting something on the clipboard, and telling whether Hako may
//! read it.

#[cfg(target_os = "macos")]
mod imp {
    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::{NSObjectProtocol, ProtocolObject};
    use objc2::sel;
    use objc2_app_kit::{
        NSPasteboard, NSPasteboardAccessBehavior, NSPasteboardItem, NSPasteboardWriting,
    };
    use objc2_foundation::{NSArray, NSData, NSString, NSURL};

    use crate::support::clipboard::{Access, Put};

    /// Puts something in the place of what is on the clipboard, and says whether it
    /// is all there. `cleared` gets the count the clipboard has from then on, also
    /// when it is not. Called on the main thread.
    pub fn put(what: &Put, cleared: impl FnOnce(i64)) -> bool {
        autoreleasepool(|_| put_on(&NSPasteboard::generalPasteboard(), what, cleared))
    }

    fn put_on(clipboard: &NSPasteboard, what: &Put, cleared: impl FnOnce(i64)) -> bool {
        let Some(objects) = objects_of(what) else {
            return false;
        };
        cleared(clipboard.clearContents() as i64);
        clipboard.writeObjects(&NSArray::from_retained_slice(&objects))
    }

    /// None when one of them cannot be made, so that nothing is left out silently.
    fn objects_of(what: &Put) -> Option<Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>>> {
        match what {
            Put::Contents(contents) => contents
                .chunk_by(|one, next| one.item == next.item)
                .map(|contents| {
                    let item = NSPasteboardItem::new();
                    contents
                        .iter()
                        .all(|content| {
                            item.setData_forType(
                                &NSData::with_bytes(&content.data),
                                &NSString::from_str(&content.form),
                            )
                        })
                        .then(|| ProtocolObject::from_retained(item))
                })
                .collect(),
            // As the Finder puts them there: macOS lets the app that gets one read
            // it, and adds the forms that older apps ask for.
            Put::Files(places) => places
                .iter()
                .map(|place| {
                    NSURL::URLWithString(&NSString::from_str(place))
                        .map(ProtocolObject::from_retained)
                })
                .collect(),
        }
    }

    /// What macOS says of Hako reading the clipboard, which asks nobody. Called
    /// on the main thread.
    pub fn access() -> Access {
        let clipboard = NSPasteboard::generalPasteboard();
        // It came with macOS 15.4.
        if !clipboard.respondsToSelector(sel!(accessBehavior)) {
            return Access::NoSetting;
        }
        match clipboard.accessBehavior() {
            NSPasteboardAccessBehavior::AlwaysAllow => Access::AlwaysAllowed,
            NSPasteboardAccessBehavior::AlwaysDeny => Access::Denied,
            NSPasteboardAccessBehavior::Default => Access::NotAskedYet,
            _ => Access::Asks,
        }
    }

    /// Reads one form of what is on the clipboard, whatever it is, and lets it go.
    /// macOS asks for nothing when an app reads a form that is not there, such as
    /// the text of an image.
    pub fn read_any() {
        autoreleasepool(|_| {
            let clipboard = NSPasteboard::generalPasteboard();
            let form = clipboard.types().and_then(|forms| forms.firstObject());
            drop(form.and_then(|form| clipboard.dataForType(&form)));
        });
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::support::clipboard::message::testing::content;

        /// Puts it on a clipboard no other app has, and gives the forms and the data
        /// of each item there.
        fn read_back(what: &Put) -> Vec<Vec<(String, Vec<u8>)>> {
            let clipboard = NSPasteboard::pasteboardWithUniqueName();
            let mut count = None;
            assert!(put_on(&clipboard, what, |cleared| count = Some(cleared)));
            assert_eq!(count, Some(clipboard.changeCount() as i64));
            let items = clipboard.pasteboardItems().expect("items");
            items
                .iter()
                .map(|item| {
                    let data = |form: &NSString| item.dataForType(form).map(|data| data.to_vec());
                    item.types()
                        .iter()
                        .map(|form| (form.to_string(), data(&form).unwrap_or_default()))
                        .collect()
                })
                .collect()
        }

        #[test]
        fn puts_each_item_with_its_forms_in_their_order() {
            let contents = vec![
                content(0, "public.rtf", "{\\rtf1 one}"),
                content(0, "public.utf8-plain-text", "one"),
                content(1, "public.utf8-plain-text", "two"),
            ];
            let kept = |item: usize| {
                let of_item = contents.iter().filter(move |content| content.item == item);
                of_item
                    .map(|content| (content.form.clone(), content.data.clone()))
                    .collect::<Vec<_>>()
            };
            let expected = vec![kept(0), kept(1)];
            let mut read = read_back(&Put::Contents(contents));
            // macOS adds other forms of the text.
            for (forms, put) in read.iter_mut().zip(&expected) {
                forms.retain(|(form, _)| put.iter().any(|(name, _)| name == form));
            }
            assert_eq!(read, expected);
        }

        #[test]
        fn puts_each_file_as_an_item_of_its_own() {
            let files = ["file:///tmp/one.txt", "file:///tmp/%E8%A6%8B.txt"];
            let read = read_back(&Put::Files(files.map(str::to_owned).to_vec()));
            assert_eq!(read.len(), files.len());
            for (forms, file) in read.iter().zip(files) {
                let url = forms.iter().find(|(form, _)| form == "public.file-url");
                assert_eq!(url.map(|(_, data)| data.as_slice()), Some(file.as_bytes()));
            }
        }
    }
}

// Linux has no clipboard Hako could use.
#[cfg(not(target_os = "macos"))]
mod imp {
    use crate::support::clipboard::{Access, Put};

    pub fn put(_what: &Put, _cleared: impl FnOnce(i64)) -> bool {
        false
    }

    pub fn access() -> Access {
        Access::NoSetting
    }

    pub fn read_any() {}
}

pub use imp::{access, put, read_any};
