use eframe::egui;
use tiktok_key_generator_gui::app::KeyGeneratorApp;
use tiktok_key_generator_gui::backend::StreamlabsBackend;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("TikTok Stream Key Generator")
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([880.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "TikTok Stream Key Generator",
        options,
        Box::new(|cc| {
            Ok(Box::new(KeyGeneratorApp::new(
                cc,
                Box::new(StreamlabsBackend::new()),
            )))
        }),
    )
}
