//! The notices of macOS itself.

#[cfg(target_os = "macos")]
mod imp {
    use std::sync::mpsc;
    use std::time::Duration;

    use block2::{DynBlock, RcBlock};
    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{AnyThread, DefinedClass, define_class, msg_send};
    use objc2_foundation::{NSArray, NSError, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNAuthorizationStatus, UNErrorCode, UNMutableNotificationContent,
        UNNotification, UNNotificationDefaultActionIdentifier, UNNotificationPresentationOptions,
        UNNotificationRequest, UNNotificationResponse, UNNotificationSettings, UNNotificationSound,
        UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };

    use crate::bots::notices::{Center, Notice};

    /// How long macOS has for an answer that nobody has to think about.
    const WAIT: Duration = Duration::from_secs(5);

    type Pressed = Box<dyn Fn(&str) + Send + Sync>;

    define_class!(
        // SAFETY: NSObject asks nothing of a subclass, and this one does not
        // implement Drop.
        #[unsafe(super(NSObject))]
        #[name = "HakoNotices"]
        #[ivars = Pressed]
        struct Delegate;

        // SAFETY: NSObjectProtocol asks nothing.
        unsafe impl NSObjectProtocol for Delegate {}

        // SAFETY: the methods have the types that macOS calls them with, and call the
        // blocks they are given.
        unsafe impl UNUserNotificationCenterDelegate for Delegate {
            /// macOS shows none of the app in front otherwise. Hako is that in another
            /// of its windows too, or with another Bot open.
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                show: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                show.call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List
                    | UNNotificationPresentationOptions::Sound,));
            }

            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn did_receive(
                &self,
                _center: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                done: &DynBlock<dyn Fn()>,
            ) {
                // SAFETY: macOS has it for as long as Hako runs.
                let press = unsafe { UNNotificationDefaultActionIdentifier };
                if response.actionIdentifier().isEqualToString(press) {
                    let id = response.notification().request().identifier();
                    (self.ivars())(&id.to_string());
                }
                done.call(());
            }
        }
    );

    /// Calls `pressed` with the ID of each notice that the user presses, also of the one
    /// that they started Hako with. For that it is before Hako runs.
    pub fn hear_of_presses(pressed: impl Fn(&str) + Send + Sync + 'static) {
        let delegate = Delegate::alloc().set_ivars(Box::new(pressed) as Pressed);
        // SAFETY: this is the initializer of NSObject.
        let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
        UNUserNotificationCenter::currentNotificationCenter()
            .setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        // The center does not keep it, and Hako hears of them until it quits.
        std::mem::forget(delegate);
    }

    pub struct OfTheMac;

    impl Center for OfTheMac {
        fn ask(&self) {
            // macOS asks once, and tells of an error each time after a no.
            if status() != Some(UNAuthorizationStatus::NotDetermined) {
                return;
            }
            let answered = RcBlock::new(|may: Bool, error: *mut NSError| {
                // SAFETY: macOS gives an error or none.
                match unsafe { error.as_ref() } {
                    // The user said no.
                    Some(error) if error.code() == UNErrorCode::NotificationsNotAllowed.0 => {
                        log::info!("Hako may not show notices");
                    }
                    Some(error) => log::error!("macOS did not ask about the notices: {error}"),
                    None => log::info!("Hako may show notices: {}", may.as_bool()),
                }
            });
            let options = UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound;
            autoreleasepool(|_| {
                center().requestAuthorizationWithOptions_completionHandler(options, &answered);
            });
        }

        fn may_show(&self) -> bool {
            status() == Some(UNAuthorizationStatus::Authorized)
        }

        fn show(&self, notice: &Notice) {
            autoreleasepool(|_| {
                let content = UNMutableNotificationContent::new();
                content.setTitle(&text(&notice.title));
                content.setBody(&text(&notice.body));
                content.setSound(Some(&UNNotificationSound::defaultSound()));
                let id = NSString::from_str(&notice.id);
                // At once.
                let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
                    &id, &content, None,
                );
                wait_for("a notice to show", |tell| {
                    let shown = RcBlock::new(move |error: *mut NSError| {
                        // SAFETY: macOS gives an error or none.
                        if let Some(error) = unsafe { error.as_ref() } {
                            log::error!("macOS did not take a notice: {error}");
                        }
                        let _ = tell.send(());
                    });
                    center().addNotificationRequest_withCompletionHandler(&request, Some(&shown));
                });
            });
        }

        fn remove(&self, ids: &[String]) {
            if ids.is_empty() {
                return;
            }
            autoreleasepool(|_| {
                let ids: Vec<_> = ids.iter().map(|id| NSString::from_str(id)).collect();
                let ids = NSArray::from_retained_slice(&ids);
                // One can be on its way still.
                center().removePendingNotificationRequestsWithIdentifiers(&ids);
                center().removeDeliveredNotificationsWithIdentifiers(&ids);
            });
            // It is asked after them, and so are they done with when it answers.
            self.all();
        }

        fn all(&self) -> Vec<String> {
            let all = wait_for("the notices that are there", |tell| {
                let told = RcBlock::new(move |all: std::ptr::NonNull<NSArray<UNNotification>>| {
                    // SAFETY: macOS gives the array, which is there until this returns.
                    let all = unsafe { all.as_ref() }.iter();
                    let ids = all.map(|notice| notice.request().identifier().to_string());
                    let _ = tell.send(ids.collect::<Vec<_>>());
                });
                center().getDeliveredNotificationsWithCompletionHandler(&told);
            });
            all.unwrap_or_default()
        }
    }

    fn center() -> Retained<UNUserNotificationCenter> {
        UNUserNotificationCenter::currentNotificationCenter()
    }

    /// What the user said of the notices of Hako.
    fn status() -> Option<UNAuthorizationStatus> {
        wait_for("whether Hako may show notices", |tell| {
            let told = RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
                // SAFETY: macOS gives the settings, which are there until this returns.
                let _ = tell.send(unsafe { settings.as_ref() }.authorizationStatus());
            });
            center().getNotificationSettingsWithCompletionHandler(&told);
        })
    }

    /// Waits for what macOS tells once it is asked for `what`, on a thread of its own.
    fn wait_for<T>(what: &str, ask: impl FnOnce(mpsc::Sender<T>)) -> Option<T> {
        let (tell, told) = mpsc::channel();
        // Nothing else empties one on this thread.
        autoreleasepool(|_| ask(tell));
        let told = told.recv_timeout(WAIT);
        told.inspect_err(|_| log::error!("macOS did not say in time: {what}"))
            .ok()
    }

    /// In the text of a notice, a percent sign is written as two.
    fn text(text: &str) -> Retained<NSString> {
        NSString::from_str(&text.replace('%', "%%"))
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use crate::bots::notices::{Center, Notice};

    pub fn hear_of_presses(_pressed: impl Fn(&str) + Send + Sync + 'static) {}

    pub struct OfTheMac;

    impl Center for OfTheMac {
        fn ask(&self) {}

        fn may_show(&self) -> bool {
            false
        }

        fn show(&self, _notice: &Notice) {}

        fn remove(&self, _ids: &[String]) {}

        fn all(&self) -> Vec<String> {
            Vec::new()
        }
    }
}

pub use imp::{OfTheMac, hear_of_presses};
