//! App Rewrite — shared application library (Android, with host test fakes).
//!
//! Live network is always available; signing in is the only gate before a
//! screen issues its own typed core request.

pub mod app;
pub mod color_themes;
pub mod loaders;
pub mod screens;
pub mod updater;
pub mod widgets;

pub use app::NpgoApp;

#[cfg(target_os = "android")]
mod android_entry {
    use std::sync::Once;
    use std::time::Instant;

    use log::{Log, Metadata, Record};
    use winit::platform::android::activity::AndroidApp;

    /// android_logger applies one configured tag to every record and ignores
    /// `Record::target`, so startup marks get their own backend. This keeps
    /// `adb logcat -s AppRewriteStartup` usable without retagging existing logs.
    struct TaggedLogger {
        app: android_logger::AndroidLogger,
        startup: android_logger::AndroidLogger,
    }

    impl Log for TaggedLogger {
        fn enabled(&self, metadata: &Metadata) -> bool {
            if metadata.target() == apprewrite_platform::startup::TAG {
                self.startup.enabled(metadata)
            } else {
                self.app.enabled(metadata)
            }
        }

        fn log(&self, record: &Record) {
            if record.target() == apprewrite_platform::startup::TAG {
                self.startup.log(record);
            } else {
                self.app.log(record);
            }
        }

        fn flush(&self) {
            self.app.flush();
            self.startup.flush();
        }
    }

    fn init_logging() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            let app = android_logger::AndroidLogger::new(
                android_logger::Config::default()
                    .with_max_level(log::LevelFilter::Debug)
                    .with_tag("apprewrite-rust"),
            );
            let startup = android_logger::AndroidLogger::new(
                android_logger::Config::default()
                    .with_max_level(log::LevelFilter::Debug)
                    .with_tag(apprewrite_platform::startup::TAG),
            );
            if log::set_boxed_logger(Box::new(TaggedLogger { app, startup })).is_ok() {
                log::set_max_level(log::LevelFilter::Debug);
            }
        });
    }

    #[unsafe(no_mangle)]
    pub fn android_main(app: AndroidApp) {
        // Capture the startup origin before logger init so the first mark is
        // relative to native entry, not to logcat setup.
        apprewrite_platform::startup::origin();
        init_logging();
        apprewrite_platform::startup::mark("android_main start");
        let dir_start = Instant::now();
        let data_dir = apprewrite_platform::android::data_dir(&app);
        match &data_dir {
            Some(path) => {
                apprewrite_platform::startup::mark(&format!("data dir: {}", path.display()))
            }
            None => apprewrite_platform::startup::mark("data dir: unavailable"),
        }
        apprewrite_platform::startup::mark_since("data dir resolved", dir_start);
        // Keep a process-wide handle for ACTION_VIEW; eframe takes the original.
        let platform_start = Instant::now();
        apprewrite_platform::android::init(app.clone());
        apprewrite_platform::startup::mark_since("platform init done", platform_start);
        let options = eframe::NativeOptions {
            android_app: Some(app),
            ..Default::default()
        };
        apprewrite_platform::startup::mark("run_native entry");
        if let Err(err) = eframe::run_native(
            "NPGo",
            options,
            Box::new(move |cc| {
                apprewrite_platform::startup::mark("creation closure begin");
                let mut app = crate::NpgoApp::new(data_dir);
                app.apply_theme(&cc.egui_ctx);
                apprewrite_platform::startup::mark("creation closure done");
                Ok(Box::new(app))
            }),
        ) {
            log::error!("eframe failed: {err}");
        }
    }
}
