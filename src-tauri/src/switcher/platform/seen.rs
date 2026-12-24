//! The windows macOS has.

use std::collections::HashMap;

use objc2_core_foundation::{
    CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect,
};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGNullWindowID, kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowName,
    kCGWindowNumber, kCGWindowOwnerName, kCGWindowOwnerPID,
};

use super::private::functions;
use crate::switcher::layout::Size;
use crate::switcher::order::Id;
use crate::switcher::windows::Seen;

type Described = CFRetained<CFDictionary<CFString, CFType>>;

/// The windows of every app, on whichever desktop. Their titles are there only while
/// Hako may see the screen.
pub fn seen() -> Vec<Seen> {
    let Some(functions) = functions() else {
        return Vec::new();
    };
    let mut seen: Vec<Seen> = described(CGWindowListOption::ExcludeDesktopElements)
        .iter()
        .filter_map(|window| seen_of(window))
        .collect();
    let numbers: Vec<_> = seen
        .iter()
        .map(|window| CFNumber::new_i64(window.id.into()))
        .collect();
    let facts: HashMap<Id, _> = functions
        .facts(CFArray::from_retained_objects(&numbers).as_opaque())
        .into_iter()
        .map(|fact| (fact.id, fact))
        .collect();
    // One that closed since has none.
    seen.retain_mut(|window| {
        let Some(fact) = facts.get(&window.id) else {
            return false;
        };
        window.parent = fact.parent;
        window.tags = fact.tags;
        window.attributes = fact.attributes;
        true
    });
    for window in seen.iter_mut().filter(|window| window.layer == 0) {
        let number = CFArray::from_retained_objects(&[CFNumber::new_i64(window.id.into())]);
        let Some(desktops) = functions.desktops_of(number.as_opaque()) else {
            continue;
        };
        // SAFETY: the array has numbers alone.
        let desktops = unsafe { desktops.cast_unchecked::<CFNumber>() };
        window.desktops = desktops
            .iter()
            .filter_map(|desktop| u64::try_from(desktop.as_i64()?).ok())
            .collect();
    }
    seen
}

/// The windows of apps that are on the screen, from the one in front to the last,
/// with their apps.
pub fn front_to_back() -> Vec<(Id, i32)> {
    let options =
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    described(options)
        .iter()
        .filter_map(|window| seen_of(window))
        .filter(|window| window.layer == 0)
        .map(|window| (window.id, window.app))
        .collect()
}

/// The desktop that shows, on the display with the menu bar in use.
#[cfg(test)]
pub fn active_desktop() -> Option<u64> {
    functions().map(|functions| functions.active_desktop())
}

fn described(options: CGWindowListOption) -> Vec<Described> {
    let Some(windows) = CGWindowListCopyWindowInfo(options, kCGNullWindowID) else {
        return Vec::new();
    };
    // SAFETY: this function returns an array of dictionaries, whose keys are
    // strings.
    let windows = unsafe { windows.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    windows.iter().collect()
}

/// What the public function says of the window. The rest is still to be asked.
fn seen_of(window: &CFDictionary<CFString, CFType>) -> Option<Seen> {
    let number = |key: &CFString| window.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
    let text = |key: &CFString| Some(window.get(key)?.downcast_ref::<CFString>()?.to_string());
    // SAFETY: the keys are constants of Core Graphics.
    unsafe {
        let alpha = window.get(kCGWindowAlpha)?;
        Some(Seen {
            id: Id::try_from(number(kCGWindowNumber)?).ok()?,
            app: i32::try_from(number(kCGWindowOwnerPID)?).ok()?,
            app_name: text(kCGWindowOwnerName).unwrap_or_default(),
            title: text(kCGWindowName),
            size: size(&*window.get(kCGWindowBounds)?)?,
            layer: number(kCGWindowLayer)?,
            alpha: alpha.downcast_ref::<CFNumber>()?.as_f64()?,
            parent: 0,
            attributes: 0,
            tags: 0,
            desktops: Vec::new(),
        })
    }
}

fn size(bounds: &CFType) -> Option<Size> {
    let mut frame = CGRect::default();
    // SAFETY: the dictionary is read as a rectangle, and the rectangle it is
    // written to lives until after the call.
    let read = unsafe {
        CGRectMakeWithDictionaryRepresentation(bounds.downcast_ref::<CFDictionary>(), &mut frame)
    };
    read.then_some(Size {
        width: frame.size.width,
        height: frame.size.height,
    })
}
