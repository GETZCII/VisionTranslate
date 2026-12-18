#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod theme;

use app::VisionTranslateApp;
use eframe::egui;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1040.0, 700.0])
            .with_min_inner_size([760.0, 520.0])
            .with_icon(Arc::new(build_app_icon())),
        ..Default::default()
    };

    eframe::run_native(
        "VisionTranslate v2.1",
        options,
        Box::new(|cc| Ok(Box::new(VisionTranslateApp::new(cc)))),
    )
}

/// Generates a clean 32x32 RGBA window icon procedurally without external asset dependencies.
fn build_app_icon() -> egui::IconData {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let dist = (dx * dx + dy * dy).sqrt();

            if dist <= 14.5 {
                // Rounded blue-emerald gradient badge with white lens ring
                let in_ring = (6.0..=9.0).contains(&dist);
                let in_dot = dist <= 3.0;
                if in_ring || in_dot {
                    rgba[idx] = 248;
                    rgba[idx + 1] = 250;
                    rgba[idx + 2] = 252;
                    rgba[idx + 3] = 255;
                } else {
                    let t = (x + y) as f32 / 62.0;
                    rgba[idx] = (37.0 + (16.0 - 37.0) * t) as u8;
                    rgba[idx + 1] = (99.0 + (185.0 - 99.0) * t) as u8;
                    rgba[idx + 2] = (235.0 + (129.0 - 235.0) * t) as u8;
                    rgba[idx + 3] = 255;
                }
            }
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}
