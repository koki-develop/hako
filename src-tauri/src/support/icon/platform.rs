//! What only macOS can do for the icons: draw one in an appearance.

#[cfg(target_os = "macos")]
mod imp {
    use block2::StackBlock;
    use objc2::AllocAnyThread;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBitmapImageFileType,
        NSBitmapImageRep, NSCompositingOperation, NSDeviceRGBColorSpace, NSGraphicsContext,
        NSImage, NSImageInterpolation,
    };
    use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize};

    use crate::support::icon::Appearance;

    /// Runs `f` with an autorelease pool, which a thread of Hako's own has
    /// to provide for the objects macOS hands back.
    pub fn with_pool<R>(f: impl FnOnce() -> R) -> R {
        objc2::rc::autoreleasepool(|_| f())
    }

    /// `image` drawn in `appearance`, as a square PNG with sides of
    /// `side` pixels.
    pub fn png_of(image: &NSImage, appearance: Appearance, side: u8) -> Option<Vec<u8>> {
        // SAFETY: the names of the appearances are constants of AppKit, set
        // before any code of Hako runs and never changed.
        let name = unsafe {
            match appearance {
                Appearance::Light => NSAppearanceNameAqua,
                Appearance::Dark => NSAppearanceNameDarkAqua,
            }
        };
        let appearance = NSAppearance::appearanceNamed(name)?;
        // SAFETY: with no planes given, the bitmap allocates its own pixels,
        // and the other arguments describe pixels AppKit can draw into: red,
        // green, blue and alpha, 8 bits each. The name of the colour space is
        // a constant of AppKit.
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                side.into(),
                side.into(),
                8,
                4,
                true,
                false,
                NSDeviceRGBColorSpace,
                0,
                0,
            )
        }?;
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
        // Drawing goes to the context that is current on this thread.
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&context));
        context.setImageInterpolation(NSImageInterpolation::High);
        let side = f64::from(side);
        // An image picks what to draw by the appearance it is drawn in, and
        // a thread of Hako's own has none unless one is set.
        let draw = StackBlock::new(|| {
            image.drawInRect_fromRect_operation_fraction(
                NSRect::new(NSPoint::ZERO, NSSize::new(side, side)),
                // The whole image.
                NSRect::ZERO,
                NSCompositingOperation::Copy,
                1.0,
            );
        });
        appearance.performAsCurrentDrawingAppearance(&draw);
        context.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();
        // SAFETY: no properties are given, so none has a value of the wrong
        // type.
        let png = unsafe {
            bitmap.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        }?;
        Some(png.to_vec())
    }
}

// Linux has no icons.
#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn with_pool<R>(f: impl FnOnce() -> R) -> R {
        f()
    }
}

pub use imp::*;

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::Bool;
    use objc2_app_kit::{NSColor, NSImage, NSRectFill};
    use objc2_foundation::{NSRect, NSSize};

    use super::*;
    use crate::support::icon::testing::png_size;
    use crate::support::icon::{Appearance, IN_A_ROW};

    /// An image painted in the colour of labels, which is dark in the light
    /// appearance and light in the dark one, made anew each time: an image
    /// keeps what it was drawn as.
    fn label_coloured() -> Retained<NSImage> {
        let paint = RcBlock::new(|rect: NSRect| {
            NSColor::labelColor().set();
            NSRectFill(rect);
            Bool::YES
        });
        NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(28.0, 28.0), false, &paint)
    }

    #[test]
    fn draws_on_a_thread_of_its_own_in_the_appearance_it_is_given() {
        // As the icons are, on a thread of Hako's own.
        let (light, dark) = std::thread::spawn(|| {
            with_pool(|| {
                (
                    png_of(&label_coloured(), Appearance::Light, IN_A_ROW).expect("a picture"),
                    png_of(&label_coloured(), Appearance::Dark, IN_A_ROW).expect("a picture"),
                )
            })
        })
        .join()
        .unwrap();

        assert_ne!(light, dark);
    }

    #[test]
    fn draws_an_icon_as_large_as_it_is_asked_for() {
        let png = with_pool(|| png_of(&label_coloured(), Appearance::Light, 128));
        assert_eq!(png_size(&png.expect("a picture")), (128, 128));
    }
}
