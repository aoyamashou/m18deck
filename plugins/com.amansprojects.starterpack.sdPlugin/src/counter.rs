//! Counter actions (merged from the former standalone Counter plugin).
//! Press (or turn) to add `step`; "persisted" keeps its value in the action settings, "temporary" only in memory.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use openaction::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct CounterSettings {
	step: i64,
	value: i64,
}

impl Default for CounterSettings {
	fn default() -> Self {
		Self { step: 1, value: 0 }
	}
}

fn temporary_values() -> &'static Mutex<HashMap<String, i64>> {
	static VALUES: OnceLock<Mutex<HashMap<String, i64>>> = OnceLock::new();
	VALUES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub struct PersistedCounterAction;
#[async_trait]
impl Action for PersistedCounterAction {
	const UUID: &'static str = "me.amankhanna.oacounter.persisted";
	type Settings = CounterSettings;

	async fn will_appear(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		instance.set_title(Some(settings.value.to_string()), None).await
	}

	async fn key_down(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		add(instance, settings, settings.step).await
	}

	async fn dial_rotate(&self, instance: &Instance, settings: &Self::Settings, ticks: i16, _pressed: bool) -> OpenActionResult<()> {
		add(instance, settings, settings.step * ticks as i64).await
	}

	async fn dial_down(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		let mut settings = settings.clone();
		settings.value = 0;
		instance.set_settings(&settings).await?;
		instance.set_title(Some("0"), None).await
	}
}

async fn add(instance: &Instance, settings: &CounterSettings, delta: i64) -> OpenActionResult<()> {
	let mut settings = settings.clone();
	settings.value += delta;
	instance.set_settings(&settings).await?;
	instance.set_title(Some(settings.value.to_string()), None).await
}

pub struct TemporaryCounterAction;
#[async_trait]
impl Action for TemporaryCounterAction {
	const UUID: &'static str = "me.amankhanna.oacounter.temporary";
	type Settings = CounterSettings;

	async fn will_appear(&self, instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		let value = temporary_values().lock().unwrap().get(&instance.instance_id).copied().unwrap_or(0);
		instance.set_title(Some(value.to_string()), None).await
	}

	async fn key_down(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		bump(instance, settings.step).await
	}

	async fn dial_rotate(&self, instance: &Instance, settings: &Self::Settings, ticks: i16, _pressed: bool) -> OpenActionResult<()> {
		bump(instance, settings.step * ticks as i64).await
	}

	async fn dial_down(&self, instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		temporary_values().lock().unwrap().insert(instance.instance_id.clone(), 0);
		instance.set_title(Some("0"), None).await
	}
}

async fn bump(instance: &Instance, delta: i64) -> OpenActionResult<()> {
	let value = {
		let mut values = temporary_values().lock().unwrap();
		let value = values.entry(instance.instance_id.clone()).or_insert(0);
		*value += delta;
		*value
	};
	instance.set_title(Some(value.to_string()), None).await
}
