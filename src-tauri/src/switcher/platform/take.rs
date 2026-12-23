//! Pictures of windows, wherever they are: also on another desktop, in the Dock and
//! of a hidden app.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
use objc2_core_foundation::{CFData, CFRetained};
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo, kCGColorSpaceSRGB,
};
use objc2_core_media::CMSampleBuffer;
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
    CVPixelBufferGetHeight, CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress,
    CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress, kCVPixelFormatType_32BGRA,
    kCVReturnSuccess,
};
use objc2_foundation::{NSArray, NSDictionary, NSError};
use objc2_screen_capture_kit::{
    SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration,
    SCStreamErrorCode, SCWindow,
};

use super::Failed;
use crate::switcher::order::Id;

/// How long after macOS was last asked it can still answer. Now and then it never does.
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);

/// How many times macOS was asked for something and has not answered, and when it was last.
static ASKED: Mutex<(usize, Option<Instant>)> = Mutex::new((0, None));

/// Whether macOS is taking a picture. An app that ends then can have macOS ask the user
/// for the permission again.
pub fn are_being_taken() -> bool {
    let (unanswered, last) = *asked();
    unanswered > 0 && last.is_some_and(|last| last.elapsed() < ANSWERS_WITHIN)
}

fn asked() -> MutexGuard<'static, (usize, Option<Instant>)> {
    ASKED.lock().expect("the count is never poisoned")
}

/// Counts what macOS was asked for, until it is dropped.
struct Asked;

impl Asked {
    fn now() -> Asked {
        let mut asked = asked();
        *asked = (asked.0 + 1, Some(Instant::now()));
        Asked
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        asked().0 -= 1;
    }
}

/// The windows macOS can take pictures of.
pub struct Takeable(HashMap<Id, Retained<SCWindow>>);

// SAFETY: a window of ScreenCaptureKit only says what a window was like, and never
// changes. ScreenCaptureKit itself gives it to whichever thread.
unsafe impl Send for Takeable {}
// SAFETY: as above.
unsafe impl Sync for Takeable {}

/// Asks macOS for them, once for each list. It asks the user for the permission when
/// Hako does not have it, so only with it. `then` runs on a thread of macOS.
pub fn takeable(then: impl FnOnce(Result<Takeable, Failed>) + Send + 'static) {
    look(true, |content| {
        then(content.map(|content| {
            // SAFETY: these read what macOS filled in before.
            let windows = unsafe {
                content
                    .windows()
                    .iter()
                    .map(|window| (window.windowID(), window))
                    .collect()
            };
            Takeable(windows)
        }));
    });
}

/// Takes a tiny picture of a display and throws it away. `then` runs on a thread of
/// macOS.
pub fn try_taking(then: impl FnOnce(Result<(), Failed>) + Send + 'static) {
    const PIXELS: (usize, usize) = (16, 16);
    /// What ScreenCaptureKit gives without a display.
    const NO_DISPLAY: isize = -3814;
    look(false, |content| {
        // SAFETY: it reads what macOS filled in before.
        let display = content.map(|content| unsafe { content.displays() }.firstObject());
        let display = match display {
            Ok(Some(display)) => display,
            Ok(None) => return then(Err(Failed::Other(NO_DISPLAY))),
            Err(failed) => return then(Err(failed)),
        };
        // SAFETY: the list is of windows, and is empty.
        let filter = unsafe {
            SCContentFilter::initWithDisplay_excludingWindows(
                SCContentFilter::alloc(),
                &display,
                &NSArray::new(),
            )
        };
        take(&filter, PIXELS, |taken| then(taken.map(|_| ())));
    });
}

impl Takeable {
    /// A PNG of the window, as large as `pixels` allows and clear where its corners
    /// are round. `then` runs on a thread of macOS.
    pub fn take(
        &self,
        window: Id,
        pixels: (usize, usize),
        then: impl FnOnce(Result<Vec<u8>, Failed>) + Send + 'static,
    ) {
        /// What ScreenCaptureKit gives for a window it does not have.
        const NO_SUCH_WINDOW: isize = -3815;
        let Some(window) = self.0.get(&window) else {
            return then(Err(Failed::Other(NO_SUCH_WINDOW)));
        };
        // SAFETY: the window is one macOS gave.
        let filter = unsafe {
            SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), window)
        };
        take(&filter, pixels, |taken| {
            let png = objc2::rc::autoreleasepool(|_| taken.map(png));
            then(png.and_then(|png| png.ok_or(Failed::Other(0))));
        });
    }
}

fn look(
    without_the_desktop: bool,
    then: impl FnOnce(Result<&SCShareableContent, Failed>) + Send + 'static,
) {
    let then = Cell::new(Some((then, Asked::now())));
    let block = RcBlock::new(
        move |content: *mut SCShareableContent, error: *mut NSError| {
            let Some((then, _asked)) = then.take() else {
                return;
            };
            // SAFETY: macOS gives one of the two, there until the block returns.
            let (content, error) = unsafe { (content.as_ref(), error.as_ref()) };
            then(content.ok_or_else(|| failed(error)));
        },
    );
    // SAFETY: macOS runs the block once, on a thread of its own, and all it holds is
    // `then`, which is Send.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            without_the_desktop, false, &block,
        );
    }
}

fn take(
    filter: &SCContentFilter,
    pixels: (usize, usize),
    then: impl FnOnce(Result<&CMSampleBuffer, Failed>) + Send + 'static,
) {
    let then = Cell::new(Some((then, Asked::now())));
    let block = RcBlock::new(move |taken: *mut CMSampleBuffer, error: *mut NSError| {
        let Some((then, _asked)) = then.take() else {
            return;
        };
        // SAFETY: macOS gives one of the two, there until the block returns.
        let (taken, error) = unsafe { (taken.as_ref(), error.as_ref()) };
        then(taken.ok_or_else(|| failed(error)));
    });
    // SAFETY: macOS runs the block once, on a thread of its own, and all it holds
    // is `then`, which is Send. The format is one of those the documentation of
    // ScreenCaptureKit names, and the colour space a constant of Core Graphics.
    //
    // Of the ways to take one picture, this alone does so for a full-screen
    // window on another desktop. The others fail with -3811.
    unsafe {
        let configuration = SCStreamConfiguration::new();
        configuration.setWidth(pixels.0);
        configuration.setHeight(pixels.1);
        configuration.setPixelFormat(kCVPixelFormatType_32BGRA);
        configuration.setColorSpaceName(kCGColorSpaceSRGB);
        configuration.setScalesToFit(true);
        configuration.setIgnoreShadowsSingleWindow(true);
        configuration.setShowsCursor(false);
        SCScreenshotManager::captureSampleBufferWithFilter_configuration_completionHandler(
            filter,
            &configuration,
            Some(&block),
        );
    }
}

fn failed(error: Option<&NSError>) -> Failed {
    match error.map(|error| error.code()) {
        Some(code) if code == SCStreamErrorCode::UserDeclined.0 => Failed::NotAllowed,
        code => Failed::Other(code.unwrap_or_default()),
    }
}

fn png(taken: &CMSampleBuffer) -> Option<Vec<u8>> {
    // SAFETY: it reads the picture in it, if there is one.
    let pixels = unsafe { taken.image_buffer() }?;
    let image = image(&pixels)?;
    let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &image);
    // SAFETY: no properties are given, so none has a value of the wrong type.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    Some(png.to_vec())
}

fn image(pixels: &CVPixelBuffer) -> Option<CFRetained<CGImage>> {
    let (width, height) = (
        CVPixelBufferGetWidth(pixels),
        CVPixelBufferGetHeight(pixels),
    );
    let row = CVPixelBufferGetBytesPerRow(pixels);
    // SAFETY: the pixels are read between the two calls alone, and there are as many
    // bytes as the rows take together.
    let copy = unsafe {
        if CVPixelBufferLockBaseAddress(pixels, CVPixelBufferLockFlags::ReadOnly)
            != kCVReturnSuccess
        {
            return None;
        }
        let first = CVPixelBufferGetBaseAddress(pixels).cast::<u8>();
        let copy = (!first.is_null())
            .then(|| CFData::from_bytes(std::slice::from_raw_parts(first, row * height)));
        CVPixelBufferUnlockBaseAddress(pixels, CVPixelBufferLockFlags::ReadOnly);
        copy
    }?;
    let provider = CGDataProvider::with_cf_data(Some(&copy))?;
    // SAFETY: the name is a constant of Core Graphics.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    let blue_first = CGBitmapInfo(
        CGImageByteOrderInfo::Order32Little.0 | CGImageAlphaInfo::PremultipliedFirst.0,
    );
    // SAFETY: 8 bits for each of four colours, in the order asked for in
    // `Takeable::take`, and no pointer to values to decode with.
    unsafe {
        CGImage::new(
            width,
            height,
            8,
            32,
            row,
            Some(&space),
            blue_first,
            Some(&provider),
            std::ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
}
