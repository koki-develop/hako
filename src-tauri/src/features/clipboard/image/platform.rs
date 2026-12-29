//! Looking at images and converting them with ImageIO, the part of macOS that
//! reads and writes them.

#[cfg(target_os = "macos")]
mod imp {
    use objc2::rc::autoreleasepool;
    use objc2_core_foundation::{
        CFBoolean, CFData, CFDictionary, CFMutableData, CFNumber, CFRetained, CFString, CFType,
        ConcreteType,
    };
    use objc2_core_graphics::CGImage;
    use objc2_image_io::{
        CGImageDestination, CGImageSource, kCGImagePropertyColorModel,
        kCGImagePropertyColorModelGray, kCGImagePropertyColorModelRGB, kCGImagePropertyIsFloat,
        kCGImagePropertyOrientation, kCGImagePropertyPixelHeight, kCGImagePropertyPixelWidth,
        kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform,
        kCGImageSourceThumbnailMaxPixelSize,
    };

    use crate::features::clipboard::image::whole::is_whole;
    use crate::features::clipboard::image::{About, Images, PNG, TIFF};

    pub struct Mac;

    impl Images for Mac {
        fn about(&self, data: &[u8]) -> Option<About> {
            autoreleasepool(|_| {
                let source = source(data)?;
                // SAFETY: it asks nothing of the caller.
                let form = unsafe { source.r#type() }?.to_string();
                let index = shown(&source)?;
                let page = page(&source, index)?;
                let (width, height) = if page.is_on_its_side() {
                    (page.height, page.width)
                } else {
                    (page.width, page.height)
                };
                Some(About {
                    form,
                    width,
                    height,
                })
            })
        }

        fn small(&self, data: &[u8], side: u32) -> Option<Vec<u8>> {
            autoreleasepool(|_| {
                let source = source(data)?;
                let yes: &CFType = CFBoolean::new(true).as_ref();
                let side = CFNumber::new_i64(side.into());
                // SAFETY: the keys are constants of ImageIO, and the values are
                // of the types it documents for them.
                let small = unsafe {
                    let options = CFDictionary::from_slices(
                        &[
                            kCGImageSourceCreateThumbnailFromImageAlways,
                            kCGImageSourceCreateThumbnailWithTransform,
                            kCGImageSourceThumbnailMaxPixelSize,
                        ],
                        &[yes, yes, (*side).as_ref()],
                    );
                    source.thumbnail_at_index(shown(&source)?, Some(options.as_opaque()))
                };
                written(&*small?, PNG, None)
            })
        }

        fn png(&self, tiff: &[u8]) -> Option<Vec<u8>> {
            autoreleasepool(|_| {
                let source = source(tiff)?;
                let index = shown(&source)?;
                let page = page(&source, index)?;
                if has_several_pages(&source) || !page.can_be_png() {
                    return None;
                }
                // SAFETY: no options are given.
                let image = unsafe { source.image_at_index(index, None) }?;
                // With its resolution, which is not in the image itself.
                written(&image, PNG, Some(&page.properties))
            })
        }

        fn is_whole_and_upright(&self, data: &[u8]) -> bool {
            autoreleasepool(|_| {
                let orientation = || {
                    let source = source(data)?;
                    Some(page(&source, shown(&source)?)?.orientation())
                };
                is_whole(data) && orientation() == Some(1)
            })
        }
    }

    fn source(data: &[u8]) -> Option<CFRetained<CGImageSource>> {
        // SAFETY: no options are given.
        unsafe { CGImageSource::with_data(&CFData::from_bytes(data), None) }
    }

    /// The index of the image that is shown. A TIFF can hold one image in
    /// several sizes, as for a display that shows more pixels: the largest.
    fn shown(source: &CGImageSource) -> Option<usize> {
        // SAFETY: they ask nothing of the caller.
        let (form, count) = unsafe { (source.r#type()?.to_string(), source.count()) };
        if form != TIFF {
            // SAFETY: as above.
            return Some(unsafe { source.primary_image_index() });
        }
        (0..count)
            .filter_map(|index| Some((index, page(source, index)?.pixels())))
            // The first of those that are as large.
            .max_by_key(|(index, pixels)| (*pixels, std::cmp::Reverse(*index)))
            .map(|(index, _)| index)
    }

    /// Whether its images are not one image in several sizes: that has the same
    /// shape in each, and no size twice.
    fn has_several_pages(source: &CGImageSource) -> bool {
        // SAFETY: it asks nothing of the caller.
        let count = unsafe { source.count() };
        let mut sizes: Vec<_> = (0..count)
            .filter_map(|index| page(source, index))
            .map(|page| (u64::from(page.width), u64::from(page.height)))
            .collect();
        sizes.sort_unstable();
        let is_another_page = |a: &(u64, u64), b: &(u64, u64)| a == b || a.0 * b.1 != b.0 * a.1;
        sizes
            .windows(2)
            .any(|pair| is_another_page(&pair[0], &pair[1]))
    }

    /// One of the images in the data, as it is stored.
    struct Page {
        width: u32,
        height: u32,
        properties: CFRetained<CFDictionary<CFString, CFType>>,
    }

    fn page(source: &CGImageSource, index: usize) -> Option<Page> {
        // SAFETY: no options are given.
        let properties = unsafe { source.properties_at_index(index, None) }?;
        // SAFETY: ImageIO documents the keys as strings, and the values as
        // values of a property list.
        let properties =
            unsafe { CFRetained::cast_unchecked::<CFDictionary<CFString, CFType>>(properties) };
        // SAFETY: they are constants of ImageIO.
        let (width, height) = unsafe { (kCGImagePropertyPixelWidth, kCGImagePropertyPixelHeight) };
        Some(Page {
            width: number(&properties, width)?,
            height: number(&properties, height)?,
            properties,
        })
    }

    impl Page {
        fn pixels(&self) -> u64 {
            u64::from(self.width) * u64::from(self.height)
        }

        /// How it is turned to be shown, as EXIF has it: 1 is as it is stored,
        /// and from 5 on, its height is its width.
        fn orientation(&self) -> u32 {
            // SAFETY: it is a constant of ImageIO.
            number(&self.properties, unsafe { kCGImagePropertyOrientation }).unwrap_or(1)
        }

        fn is_on_its_side(&self) -> bool {
            self.orientation() >= 5
        }

        /// A PNG has no inks, such as CMYK, no numbers beyond white, and no
        /// orientation that every app follows.
        fn can_be_png(&self) -> bool {
            // SAFETY: they are constants of ImageIO.
            let (model, rgb, gray, float) = unsafe {
                (
                    kCGImagePropertyColorModel,
                    kCGImagePropertyColorModelRGB,
                    kCGImagePropertyColorModelGray,
                    kCGImagePropertyIsFloat,
                )
            };
            let model = value::<CFString>(&self.properties, model);
            let float = value::<CFBoolean>(&self.properties, float);
            model.is_some_and(|model| *model == *rgb || *model == *gray)
                && !float.is_some_and(|float| float.as_bool())
                && self.orientation() == 1
        }
    }

    fn value<T: ConcreteType>(
        properties: &CFDictionary<CFString, CFType>,
        key: &CFString,
    ) -> Option<CFRetained<T>> {
        properties.get(key)?.downcast().ok()
    }

    fn number(properties: &CFDictionary<CFString, CFType>, key: &CFString) -> Option<u32> {
        value::<CFNumber>(properties, key)?
            .as_i64()?
            .try_into()
            .ok()
    }

    pub(super) fn written(
        image: &CGImage,
        form: &str,
        properties: Option<&CFDictionary<CFString, CFType>>,
    ) -> Option<Vec<u8>> {
        let data = CFMutableData::new(None, 0)?;
        // SAFETY: no options are given; the properties are those that ImageIO
        // gave or documents; and the data has no limit to its length.
        let done = unsafe {
            let to = CGImageDestination::with_data(&data, &CFString::from_str(form), 1, None)?;
            to.add_image(image, properties.map(CFDictionary::as_opaque));
            to.finalize()
        };
        done.then(|| data.to_vec())
    }
}

// Linux has nothing that reads images.
#[cfg(not(target_os = "macos"))]
mod imp {
    use crate::features::clipboard::image::{About, Images};

    pub struct Mac;

    impl Images for Mac {
        fn about(&self, _data: &[u8]) -> Option<About> {
            None
        }

        fn small(&self, _data: &[u8], _side: u32) -> Option<Vec<u8>> {
            None
        }

        fn png(&self, _tiff: &[u8]) -> Option<Vec<u8>> {
            None
        }

        fn is_whole_and_upright(&self, _data: &[u8]) -> bool {
            false
        }
    }
}

pub use imp::Mac;

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use objc2::AnyThread;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSBitmapImageFileType, NSBitmapImageRep, NSColorSpace, NSDeviceCMYKColorSpace,
        NSDeviceRGBColorSpace, NSImageRep,
    };
    use objc2_core_foundation::{CFDictionary, CFNumber, CFType};
    use objc2_foundation::{NSArray, NSData, NSDictionary, NSSize, NSString};
    use objc2_image_io::kCGImagePropertyOrientation;

    use super::Mac;
    use super::imp::written;
    use crate::features::clipboard::image::{About, Images, PNG, TIFF};

    const JPEG: &str = "public.jpeg";

    /// A bitmap whose upper left quarter is red, the upper right one a green
    /// that lets half through, the lower left one clear, and the last one gray.
    fn bitmap(width: isize, height: isize, space: &NSColorSpace) -> Retained<NSBitmapImageRep> {
        let bitmap = blank(width, height, 4, true, unsafe { NSDeviceRGBColorSpace });
        let (row, size) = (bitmap.bytesPerRow(), bitmap.bytesPerRow() * height);
        // SAFETY: the bitmap has that many bytes, and nothing else uses it.
        let bytes = unsafe {
            std::slice::from_raw_parts_mut(bitmap.bitmapData(), usize::try_from(size).unwrap())
        };
        for y in 0..height {
            for x in 0..width {
                let color = match (x < width / 2, y < height / 2) {
                    (true, true) => [230, 20, 10, 255],
                    (false, true) => [0, 100, 0, 128],
                    (true, false) => [0, 0, 0, 0],
                    (false, false) => [90, 90, 90, 255],
                };
                let at = usize::try_from(y * row + x * 4).unwrap();
                bytes[at..at + 4].copy_from_slice(&color);
            }
        }
        bitmap
            .bitmapImageRepByRetaggingWithColorSpace(space)
            .unwrap()
    }

    fn blank(
        width: isize,
        height: isize,
        samples: isize,
        alpha: bool,
        space: &NSString,
    ) -> Retained<NSBitmapImageRep> {
        // SAFETY: AppKit makes the room for the pixels itself when it is given
        // none.
        unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                width,
                height,
                8,
                samples,
                alpha,
                false,
                space,
                0,
                0,
            )
        }
        .unwrap()
    }

    fn encoded(bitmap: &NSBitmapImageRep, form: NSBitmapImageFileType) -> Vec<u8> {
        // SAFETY: no properties are given.
        unsafe { bitmap.representationUsingType_properties(form, &NSDictionary::new()) }
            .unwrap()
            .to_vec()
    }

    fn tiff_of(bitmaps: &[&NSBitmapImageRep]) -> Vec<u8> {
        let bitmaps: Vec<&NSImageRep> = bitmaps.iter().map(|bitmap| &***bitmap).collect();
        NSBitmapImageRep::TIFFRepresentationOfImageRepsInArray(&NSArray::from_slice(&bitmaps))
            .unwrap()
            .to_vec()
    }

    fn decoded(data: &[u8]) -> Retained<NSBitmapImageRep> {
        NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(data)).expect("it is an image")
    }

    /// The red, green, blue and alpha of the middle of each quarter.
    fn colors(image: &NSBitmapImageRep) -> Vec<[f64; 4]> {
        let (width, height) = (image.pixelsWide(), image.pixelsHigh());
        [(1, 1), (3, 1), (1, 3), (3, 3)]
            .iter()
            .map(|(x, y)| {
                let color = image.colorAtX_y(width * x / 4, height * y / 4).unwrap();
                [
                    color.redComponent(),
                    color.greenComponent(),
                    color.blueComponent(),
                    color.alphaComponent(),
                ]
            })
            .collect()
    }

    fn assert_same_colors(one: &NSBitmapImageRep, other: &NSBitmapImageRep) {
        for (one, other) in colors(one).iter().zip(colors(other)) {
            for (part, same) in one.iter().zip(other) {
                assert!((part - same).abs() < 0.01, "{one:?} is not {other:?}");
            }
        }
    }

    fn space(image: &NSBitmapImageRep) -> String {
        image.colorSpace().localizedName().unwrap().to_string()
    }

    /// The width and height of an image, as macOS says them.
    fn size(data: &[u8]) -> (u32, u32) {
        let about = Mac.about(data).expect("it is an image");
        (about.width, about.height)
    }

    fn srgb() -> Retained<NSColorSpace> {
        NSColorSpace::sRGBColorSpace()
    }

    #[test]
    fn a_png_shows_what_the_tiff_did() {
        for (color_space, name) in [
            (srgb(), "sRGB"),
            (NSColorSpace::displayP3ColorSpace(), "P3"),
        ] {
            let bitmap = bitmap(200, 100, &color_space);
            // 144 dots per inch, as a screenshot of a Mac's own display has.
            bitmap.setSize(NSSize::new(100.0, 50.0));
            let tiff = tiff_of(&[&bitmap]);

            let png = Mac.png(&tiff).expect("it can be a PNG");

            assert_eq!(Mac.about(&png).unwrap().form, PNG);
            let (tiff, png) = (decoded(&tiff), decoded(&png));
            assert_eq!((png.pixelsWide(), png.pixelsHigh()), (200, 100));
            // A PNG has dots per meter, a whole number of them.
            let size = png.size();
            assert!((size.width - 100.0).abs() < 0.1, "{size:?}");
            assert!((size.height - 50.0).abs() < 0.1, "{size:?}");
            assert_eq!(space(&png), space(&tiff));
            assert!(space(&png).contains(name), "{}", space(&png));
            assert_same_colors(&tiff, &png);
        }
    }

    #[test]
    fn a_tiff_of_one_image_in_two_sizes_is_the_larger_one() {
        let (small, large) = (bitmap(20, 10, &srgb()), bitmap(40, 20, &srgb()));
        for bitmaps in [[&*small, &*large], [&*large, &*small]] {
            let tiff = tiff_of(&bitmaps);
            assert_eq!(size(&tiff), (40, 20));
            assert_eq!(size(&Mac.png(&tiff).unwrap()), (40, 20));
            assert_eq!(size(&Mac.small(&tiff, 900).unwrap()), (40, 20));
        }
    }

    #[test]
    fn a_tiff_that_a_png_cannot_show_stays_and_has_a_small_image() {
        let page = bitmap(40, 20, &srgb());
        let cut = bitmap(40, 18, &srgb());
        // SAFETY: it is a constant of AppKit.
        let print = blank(40, 20, 4, false, unsafe { NSDeviceCMYKColorSpace });
        for (tiff, what) in [
            (tiff_of(&[&page, &page]), "two pages"),
            (tiff_of(&[&page, &cut]), "two pages, one a little shorter"),
            (tiff_of(&[&print]), "a print"),
        ] {
            assert_eq!(Mac.png(&tiff), None, "{what}");
            let small = Mac.small(&tiff, 900).expect(what);
            assert_eq!(size(&small), (40, 20), "{what}");
        }
    }

    #[test]
    fn a_small_image_is_as_large_as_asked_and_no_larger_than_the_image() {
        for (width, height, side, expected) in [
            (5120, 2880, 900, (900, 506)),
            (80, 80, 900, (80, 80)),
            (1200, 9000, 5700, (760, 5700)),
        ] {
            let png = encoded(&bitmap(width, height, &srgb()), NSBitmapImageFileType::PNG);
            let small = Mac.small(&png, side).unwrap();
            assert_eq!(Mac.about(&small).unwrap().form, PNG);
            assert_eq!(size(&small), expected, "{width}x{height}");
            assert_same_colors(&decoded(&small), &decoded(&png));
        }
    }

    #[test]
    fn a_photo_stored_on_its_side_is_upright() {
        let image = bitmap(40, 20, &srgb()).CGImage().unwrap();
        // 6: its left side is shown on top.
        let orientation = CFNumber::new_i64(6);
        // SAFETY: it is a constant of ImageIO, and a number is what it takes.
        let properties = CFDictionary::from_slices(
            &[unsafe { kCGImagePropertyOrientation }],
            &[AsRef::<CFType>::as_ref(&*orientation)],
        );
        let photo = written(&image, JPEG, Some(&properties)).unwrap();
        assert_eq!(
            Mac.about(&photo),
            Some(About {
                form: JPEG.to_owned(),
                width: 20,
                height: 40
            })
        );

        let small = Mac.small(&photo, 900).unwrap();

        assert_eq!(size(&small), (20, 40));
        assert!(!Mac.is_whole_and_upright(&photo));
        assert!(Mac.is_whole_and_upright(&small));
        // Such as a download that broke off.
        assert!(!Mac.is_whole_and_upright(&small[..small.len() / 2]));
        let [_, red, ..] = colors(&decoded(&small))[..] else {
            unreachable!()
        };
        assert!(red[0] > 0.7 && red[1] < 0.3, "red is on the right: {red:?}");
        // A TIFF keeps how it is turned, which not every app follows in a PNG.
        let tiff = written(&image, TIFF, Some(&properties)).unwrap();
        assert_eq!(Mac.png(&tiff), None);
    }

    #[test]
    fn tells_an_image_that_broke_off_from_a_whole_one() {
        for (width, height) in [(20, 40), (1500, 1000)] {
            let image = bitmap(width, height, &srgb()).CGImage().unwrap();
            for form in [PNG, JPEG, "com.compuserve.gif"] {
                let data = written(&image, form, None).expect(form);
                let is_whole = |length| Mac.is_whole_and_upright(&data[..length]);
                let whole = data.len();
                assert!(is_whole(whole), "{form}, {width}x{height}");
                for length in [whole / 2, whole - 1] {
                    assert!(
                        !is_whole(length),
                        "{form}, {width}x{height}, {length} of {whole}"
                    );
                }
            }
        }
    }

    #[test]
    fn says_what_each_form_is_and_leaves_what_is_no_image() {
        let image = bitmap(400, 200, &srgb()).CGImage().unwrap();
        for form in [PNG, JPEG, "public.heic", "com.compuserve.gif", TIFF] {
            let data = written(&image, form, None).expect(form);
            assert_eq!(
                Mac.about(&data),
                Some(About {
                    form: form.to_owned(),
                    width: 400,
                    height: 200
                })
            );
        }
        for data in [
            &b""[..],
            b"no image",
            b"<svg xmlns='http://www.w3.org/2000/svg'/>",
        ] {
            assert_eq!(Mac.about(data), None);
        }
    }
}
