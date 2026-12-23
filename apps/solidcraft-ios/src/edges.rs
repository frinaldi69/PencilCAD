//! What iPadOS draws over the app's top edge: the status bar, and the buttons of a window that doesn't
//! fill the screen.

use objc2::MainThreadMarker;
use objc2::runtime::AnyClass;
use objc2_ui_kit::{UIViewLayoutRegion, UIViewLayoutRegionAdaptivityAxis};
use winit::platform::ios::{StatusBarStyle, WindowExtIOS as _};

/// The most that the display's round corner takes, in UIKit's points: iPadOS reports that in the same
/// way. The application bar is below the corner, so it needs no room for it.
const ROUND_CORNER: f64 = 24.0;

/// How far from the window's left edge its close, minimize and arrange buttons reach, in UIKit's
/// points. 0 where the app fills the screen, and before iPadOS 26, which has no such buttons.
pub fn window_buttons() -> f64 {
    let Some(mtm) = MainThreadMarker::new() else { return 0.0 };
    if AnyClass::get(c"UIViewLayoutRegion").is_none() {
        return 0.0;
    }
    let Some(window) = crate::pickers::root(mtm).and_then(|root| root.view()).and_then(|view| view.window()) else { return 0.0 };
    let beside_them = UIViewLayoutRegion::safeAreaLayoutRegionWithCornerAdaptation(UIViewLayoutRegionAdaptivityAxis::Horizontal);
    let room = window.edgeInsetsForLayoutRegion(&beside_them).left - window.safeAreaInsets().left;
    if room > ROUND_CORNER { room } else { 0.0 }
}

/// The luminance below which white text is easier to read than black.
const DARK: f32 = 0.18;

/// The status bar's text, which has to be read on the application bar's colour.
#[derive(Default)]
pub struct StatusBar {
    light: Option<bool>,
}

impl StatusBar {
    pub fn on(&mut self, bar: egui::Color32, window: &winit::window::Window) {
        let light = egui::Rgba::from(bar).intensity() < DARK;
        if self.light.replace(light) != Some(light) {
            window.set_preferred_status_bar_style(if light { StatusBarStyle::LightContent } else { StatusBarStyle::DarkContent });
        }
    }
}
