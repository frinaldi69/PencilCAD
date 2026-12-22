//! The ticket server's sign-in in the browser's local storage, the web's place for it. PencilCAD has
//! no ticket server; the app only removes a sign-in an earlier build may have left.

use solidcraft_ui_egui::agent_chat::backend::Secrets;

use crate::files::err;

/// The ticket server's sign-in in local storage, under `solidcraft.secret.<id>`.
pub struct BrowserSecrets;

fn storage() -> Result<web_sys::Storage, String> {
    web_sys::window().and_then(|w| w.local_storage().ok().flatten()).ok_or_else(|| "this browser keeps no local storage".to_string())
}

fn key(id: &str) -> String {
    format!("solidcraft.secret.{id}")
}

impl Secrets for BrowserSecrets {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        storage()?.get_item(&key(id)).map_err(err)
    }
    fn set(&self, id: &str, secret: &str) -> Result<(), String> {
        storage()?.set_item(&key(id), secret).map_err(err)
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        storage()?.remove_item(&key(id)).map_err(err)
    }
}
