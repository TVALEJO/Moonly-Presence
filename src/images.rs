//! Descarga en segundo plano las imágenes de la vista previa.
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const MAX_BYTES: u64 = 10 * 1024 * 1024;
const SIDE: u32 = 144;
/// Se espera a que la persona termine de escribir el enlace.
const PAUSE: Duration = Duration::from_millis(600);

pub enum Preview {
    Waiting(Instant),
    Loading,
    Ready(TextureHandle),
    Failed,
}

pub struct Images {
    known: HashMap<String, Preview>,
    sender: Sender<(String, Option<ColorImage>)>,
    receiver: Receiver<(String, Option<ColorImage>)>,
}

impl Default for Images {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            known: HashMap::new(),
            sender,
            receiver,
        }
    }
}

impl Images {
    /// Olvida los enlaces que ya no se muestran y recoge las descargas terminadas.
    pub fn refresh(&mut self, ctx: &Context, visible: &[&str]) {
        self.known.retain(|url, _| visible.contains(&url.as_str()));
        while let Ok((url, image)) = self.receiver.try_recv() {
            if let Some(slot) = self.known.get_mut(&url) {
                *slot = image.map_or(Preview::Failed, |image| {
                    Preview::Ready(ctx.load_texture(&url, image, TextureOptions::LINEAR))
                });
            }
        }
    }

    pub fn get(&mut self, ctx: &Context, url: &str) -> &Preview {
        let slot = self
            .known
            .entry(url.to_owned())
            .or_insert_with(|| Preview::Waiting(Instant::now()));
        if let Preview::Waiting(since) = slot {
            if let Some(left) = PAUSE.checked_sub(since.elapsed()) {
                ctx.request_repaint_after(left);
            } else {
                *slot = Preview::Loading;
                let (sender, ctx, url) = (self.sender.clone(), ctx.clone(), url.to_owned());
                std::thread::spawn(move || {
                    let image = fetch(&url);
                    let _ = sender.send((url, image));
                    ctx.request_repaint();
                });
            }
        }
        slot
    }
}

fn fetch(url: &str) -> Option<ColorImage> {
    let mut response = crate::updater::agent(false).get(url).call().ok()?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(MAX_BYTES)
        .read_to_vec()
        .ok()?;
    decode(&bytes)
}

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    reader.limits(limits);
    let image = reader
        .decode()
        .ok()?
        .resize_to_fill(SIDE, SIDE, image::imageops::FilterType::Triangle)
        .to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [SIDE as usize; 2],
        image.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn decodes_the_logo_and_rejects_other_files() {
        assert_eq!(
            super::decode(include_bytes!("../assets/icon.png"))
                .unwrap()
                .resolution(),
            [144, 144]
        );
        assert!(super::decode(b"<html>").is_none());
    }

    #[test]
    #[ignore = "necesita internet"]
    fn loads_images_from_vercel_and_github() {
        for url in [
            "https://moonly-hub-topaz.vercel.app/img/moonly-rpc.webp",
            "https://raw.githubusercontent.com/TVALEJO/Moonly-Presence/main/assets/icon.png",
        ] {
            assert!(super::fetch(url).is_some(), "{url}");
        }
    }
}
