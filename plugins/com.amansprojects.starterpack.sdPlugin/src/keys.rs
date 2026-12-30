//! One-tap keyboard keys: ESC and Enter (a plain press and release).

use openaction::*;

use serde_json::json;

async fn tap(instance: &Instance, token: &str) -> OpenActionResult<()> {
	if let Err(error) = crate::input_simulation::execute_input(Some(token.to_owned())).await {
		log::warn!("Failed to press key: {error}");
		instance
			.send_to_property_inspector(json!({ "error": error.to_string() }))
			.await?;
	}
	Ok(())
}

pub struct EscKeyAction;
#[async_trait]
impl Action for EscKeyAction {
	const UUID: &'static str = "com.amansprojects.starterpack.esc";
	type Settings = serde_json::Value;

	async fn key_down(&self, instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		tap(instance, "[Key(Escape, Click)]").await
	}
}

pub struct EnterKeyAction;
#[async_trait]
impl Action for EnterKeyAction {
	const UUID: &'static str = "com.amansprojects.starterpack.enter";
	type Settings = serde_json::Value;

	async fn key_down(&self, instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		tap(instance, "[Key(Return, Click)]").await
	}
}
