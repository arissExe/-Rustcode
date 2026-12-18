use eframe::egui;
use serde_json::json;
use std::sync::mpsc::{self, Receiver};

struct App {
    endpoint: String,
    model: String,
    prompt: String,
    messages: Vec<(String, String)>,
    pending: Option<Receiver<Result<String, String>>>,
}
impl Default for App {
    fn default() -> Self {
        Self {
            endpoint: "https://opencode.ai/zen/v1/chat/completions".into(),
            model: String::new(), prompt: String::new(),
            messages: Vec::new(), pending: None,
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    self.messages.push(match result {
                        Ok(s) => ("assistant".into(), s),
                        Err(e) => ("error".into(), e),
                    });
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.messages.push(("error".into(), "Request worker stopped".into()));
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            }
        }
        egui::SidePanel::left("settings").show(ctx, |ui| {
            ui.heading("Rustcode");
            ui.label("Provider endpoint");
            ui.text_edit_singleline(&mut self.endpoint);
            ui.label("Model ID");
            ui.text_edit_singleline(&mut self.model);
            ui.label("API key: RUSTCODE_API_KEY environment variable");
        });
        egui::TopBottomPanel::bottom("composer").show(ctx, |ui| {
            ui.text_edit_multiline(&mut self.prompt);
            if ui.add_enabled(self.pending.is_none() && !self.prompt.trim().is_empty() && !self.model.trim().is_empty(), egui::Button::new("Send")).clicked() {
                self.messages.push(("user".into(), std::mem::take(&mut self.prompt)));
                let history: Vec<_> = self.messages.iter().filter(|(r, _)| r != "error").map(|(r,c)| json!({"role":r,"content":c})).collect();
                let endpoint = self.endpoint.clone();
                let model = self.model.clone();
                let (tx, rx) = mpsc::channel();
                self.pending = Some(rx);
                std::thread::spawn(move || {
                    let result = request(&endpoint, &model, history);
                    let _ = tx.send(result);
                });
            }
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                for (role, message) in &self.messages {
                    ui.strong(role);
                    ui.label(message);
                    ui.separator();
                }
                if self.pending.is_some() { ui.spinner(); }
            });
        });
    }
}
fn request(endpoint: &str, model: &str, messages: Vec<serde_json::Value>) -> Result<String, String> {
    let url = reqwest::Url::parse(endpoint).map_err(|_| "Invalid endpoint".to_string())?;
    if url.scheme() != "https" || url.host_str() != Some("opencode.ai") {
        return Err("Prototype restricts credentials to HTTPS opencode.ai".into());
    }
    let key = std::env::var("RUSTCODE_API_KEY").map_err(|_| "Set RUSTCODE_API_KEY before launching".to_string())?;
    let client = reqwest::blocking::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(std::time::Duration::from_secs(120)).build().map_err(|_| "HTTP client initialization failed".to_string())?;
    let response = client.post(url).bearer_auth(key).json(&json!({"model":model,"messages":messages,"stream":false})).send().map_err(|_| "Network request failed".to_string())?;
    if !response.status().is_success() { return Err(format!("Provider returned HTTP {}", response.status())); }
    let data: serde_json::Value = response.json().map_err(|_| "Invalid provider response".to_string())?;
    data["choices"][0]["message"]["content"].as_str().map(str::to_owned).ok_or_else(|| "Unsupported response format".into())
}
fn main() -> eframe::Result<()> {
    eframe::run_native("Rustcode", eframe::NativeOptions::default(), Box::new(|cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        Ok(Box::new(App::default()))
    }))
}
