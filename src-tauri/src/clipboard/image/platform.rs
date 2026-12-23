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
        CGImageDestination, CGImageSource, CGImageSourceStatus, kCGImagePropertyColorModel,
        kCGImagePropertyColorModelGray, kCGImagePropertyColorModelRGB, kCGImagePropertyIsFloat,
        kCGImagePropertyOrientation, kCGImagePropertyPixelHeight, kCGImagePropertyPixelWidth,
        kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform,
        kCGImageSourceThumbnailMaxPixelSize,
    };

    use crate::clipboard::image::{About, Images, PNG, TIFF};

    pub struct Mac;

    impl Images for Mac {
        fn about(&self, data: &[u8]) -> Option<About> {
            autoreleasepool(|_| {
                let source = source(data)?;
                // SAFETY: it asks nothing of the caller.
                let form = unsafe { source.r#type() }?.to_string();
                let index = shown(&source)?;
                // SAFETY: as above.
                if unsafe { source.status_at_index(index) } != CGImageSourceStatus::StatusComplete {
                    return None;
                }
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

    /// Whether two of its images have the same size, so that they are not one
    /// image in several.
    fn has_several_pages(source: &CGImageSource) -> bool {
        // SAFETY: it asks nothing of the caller.
        let count = unsafe { source.count() };
        let mut sizes: Vec<_> = (0..count)
            .filter_map(|index| page(source, index))
            .map(|page| (page.width, page.height))
            .collect();
        sizes.sort_unstable();
        sizes.dedup();
        sizes.len() < count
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
    use crate::clipboard::image::{About, Images};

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
    }
}

pub use imp::Mac;
