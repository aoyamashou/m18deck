pub mod info_param;
pub mod manifest;
pub mod shortcut;
mod webserver;

use crate::APP_HANDLE;
use crate::built_info::TARGET;
use crate::shared::{CATEGORIES, Category, config_dir, convert_icon, log_dir};

use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::sync::{LazyLock, mpsc};
use std::{fs, path};

use tauri::{AppHandle, Manager};

use futures::StreamExt;
use tokio::net::{TcpListener, TcpStream};

use anyhow::anyhow;
use log::{error, warn};
use tokio::sync::{Mutex, RwLock};

pub enum PluginChildType {
	Native,
	Node,
}

enum PluginInstance {
	Webview,
	/// Shortcut pack handled by the built-in executor (no process).
	Internal,
	Native(Child),
	Node(Child),
}

pub static DEVICE_NAMESPACES: LazyLock<RwLock<HashMap<String, String>>> = LazyLock::new(|| RwLock::new(HashMap::new()));
static INSTANCES: LazyLock<Mutex<HashMap<String, PluginInstance>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub static PORT_BASE: LazyLock<u16> = LazyLock::new(|| {
	let mut base = 57116;
	loop {
		let websocket_result = std::net::TcpListener::bind(format!("127.0.0.1:{}", base));
		let webserver_result = std::net::TcpListener::bind(format!("127.0.0.1:{}", base + 2));
		if websocket_result.is_ok() && webserver_result.is_ok() {
			log::debug!("Using ports {} and {}", base, base + 2);
			break;
		}
		base += 1;
	}
	base
});

pub type SpawnRequest = Box<dyn FnOnce() -> Result<(String, PluginChildType, Command), anyhow::Error> + Send>;

/// Initialise a plugin from a given directory.
pub async fn initialise_plugin(path: path::PathBuf, spawner_tx: mpsc::Sender<SpawnRequest>) -> anyhow::Result<()> {
	let plugin_uuid = path.file_name().unwrap().to_str().unwrap().to_owned();
	let plugin_uuid_2 = plugin_uuid.clone();

	let mut manifest = manifest::read_manifest(&path)?;

	if let Some(icon) = manifest.category_icon {
		let category_icon_path = path.join(icon);
		manifest.category_icon = Some(convert_icon(category_icon_path.to_string_lossy().to_string()));
	}

	for action in &mut manifest.actions {
		plugin_uuid.clone_into(&mut action.plugin);

		let action_icon_path = path.join(action.icon.clone());
		action.icon = convert_icon(action_icon_path.to_str().unwrap().to_owned());

		if !action.property_inspector.is_empty() {
			action.property_inspector = path.join(&action.property_inspector).to_string_lossy().to_string();
		} else if let Some(ref property_inspector) = manifest.property_inspector_path {
			action.property_inspector = path.join(property_inspector).to_string_lossy().to_string();
		}

		for state in &mut action.states {
			if state.image == "actionDefaultImage" {
				state.image.clone_from(&action.icon);
			} else {
				let state_icon = path.join(state.image.clone());
				state.image = convert_icon(state_icon.to_str().unwrap().to_owned());
			}

			match state.family.clone().to_lowercase().trim() {
				"arial" => "Liberation Sans",
				"arial black" => "Archivo Black",
				"comic sans ms" => "Comic Neue",
				"courier" | "Courier New" => "Courier Prime",
				"georgia" => "Tinos",
				"impact" => "Anton",
				"microsoft sans serif" | "Times New Roman" => "Liberation Serif",
				"tahoma" | "Verdana" => "Open Sans",
				"trebuchet ms" => "Fira Sans",
				_ => continue,
			}
			.clone_into(&mut state.family);
		}
	}

	{
		let mut categories = CATEGORIES.write().await;
		if let Some(category) = categories.get_mut(&manifest.category) {
			for action in manifest.actions {
				if let Some(index) = category.actions.iter().position(|v| v.uuid == action.uuid) {
					category.actions.remove(index);
				}
				category.actions.push(action);
			}
		} else {
			let mut category: Category = Category {
				icon: manifest.category_icon,
				actions: vec![],
			};
			for action in manifest.actions {
				category.actions.push(action);
			}
			if !category.actions.is_empty() {
				categories.insert(manifest.category, category);
			}
		}
	}

	if let Some(namespace) = manifest.device_namespace {
		DEVICE_NAMESPACES.write().await.insert(namespace, plugin_uuid.to_owned());
	}

	// Shortcut packs run inside M18Deck. A pure pack has no process to start; a hybrid pack keeps its program for the other actions.
	if let Ok(raw) = fs::read_to_string(path.join("manifest.json"))
		&& let Ok(raw) = serde_json::from_str::<serde_json::Value>(raw.trim_start_matches('\u{feff}'))
		&& let Some(pure) = shortcut::register(&plugin_uuid, &raw)
		&& pure
	{
		INSTANCES.lock().await.insert(plugin_uuid, PluginInstance::Internal);
		return Ok(());
	}

	let platform = "mac";

	let mut code_path = manifest.code_path;
	let mut supported = false;

	// The plugin must declare macOS support; pick the macOS-specific binary if one is given.
	if manifest.os.iter().any(|os| os.platform == platform) {
		if manifest.code_path_macos.is_some() {
			code_path = manifest.code_path_macos;
		}
		code_path = manifest.code_paths.and_then(|p| p.get(TARGET).cloned()).or(code_path);
		supported = true;
	}

	if !supported || code_path.is_none() {
		return Err(anyhow!("unsupported on platform {}", platform));
	}

	let code_path = code_path.unwrap();
	let args = [
		"-port".to_owned(),
		PORT_BASE.to_string(),
		"-pluginUUID".to_owned(),
		plugin_uuid.clone(),
		"-registerEvent".to_owned(),
		"registerPlugin".to_owned(),
		"-info".to_owned(),
	];

	if code_path.to_lowercase().ends_with(".html") || code_path.to_lowercase().ends_with(".htm") || code_path.to_lowercase().ends_with(".xhtml") {
		let url = format!("http://127.0.0.1:{}/", *PORT_BASE + 2) + path.join(code_path).to_str().unwrap();
		let window = tauri::WebviewWindowBuilder::new(APP_HANDLE.get().unwrap(), plugin_uuid.replace('.', "_"), tauri::WebviewUrl::External(url.parse()?))
			.title(manifest.name)
			.visible(false)
			.build()?;

		if fs::exists(path.join("debug")).unwrap_or(false) {
			let _ = window.show();
			#[cfg(debug_assertions)]
			window.open_devtools();
		}

		let info = info_param::make_info(plugin_uuid.to_owned(), manifest.version).await;
		window.eval(format!(
			r#"const opendeckInit = () => {{
				try {{
					if (document.readyState !== "complete") throw new Error("not ready");
					if (typeof connectOpenActionSocket === "function") connectOpenActionSocket({port}, "{uuid}", "{event}", `{info}`);
					else connectElgatoStreamDeckSocket({port}, "{uuid}", "{event}", `{info}`);
				}} catch (e) {{
					setTimeout(opendeckInit, 10);
				}}
			}};
			opendeckInit();
			"#,
			port = *PORT_BASE,
			uuid = plugin_uuid,
			event = "registerPlugin",
			info = serde_json::to_string(&info)?
		))?;

		INSTANCES.lock().await.insert(plugin_uuid, PluginInstance::Webview);
	} else if code_path.to_lowercase().ends_with(".js") || code_path.to_lowercase().ends_with(".mjs") || code_path.to_lowercase().ends_with(".cjs") {
		// Check for Node.js installation and version in one go.
		let command = "node";
		let version_output = Command::new(command).arg("--version").output();
		if version_output.is_err() || String::from_utf8(version_output.unwrap().stdout).unwrap().trim() < "v20.0.0" {
			return Err(anyhow!("Node.js version 20.0.0 or higher is required"));
		}

		let info = info_param::make_info(plugin_uuid.to_owned(), manifest.version).await;
		let log_file = fs::File::create(log_dir().join("plugins").join(format!("{plugin_uuid}.log")))?;

		spawner_tx
			.send(Box::new(move || {
				let mut command = Command::new(command);
				command
					.current_dir(path)
					.arg(code_path)
					.args(args)
					.arg(serde_json::to_string(&info)?)
					.stdout(Stdio::from(log_file.try_clone()?))
					.stderr(Stdio::from(log_file));
				Ok((plugin_uuid, PluginChildType::Node, command))
			}))
			.map_err(|e| anyhow!(e.to_string()))?;
	} else {
		let info = info_param::make_info(plugin_uuid.to_owned(), manifest.version).await;
		let log_file = fs::File::create(log_dir().join("plugins").join(format!("{plugin_uuid}.log")))?;

		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			let executable_path = path.join(&code_path);
			let permissions = fs::metadata(&executable_path)?.permissions();
			if permissions.mode() & 0o111 == 0 {
				fs::set_permissions(executable_path, fs::Permissions::from_mode(0o755))?;
			}
		}

		spawner_tx
			.send(Box::new(move || {
				let mut command = Command::new(path.join(code_path));
				command
					.current_dir(path)
					.args(args)
					.arg(serde_json::to_string(&info)?)
					.stdout(Stdio::from(log_file.try_clone()?))
					.stderr(Stdio::from(log_file));
				Ok((plugin_uuid, PluginChildType::Native, command))
			}))
			.map_err(|e| anyhow!(e.to_string()))?;
	}

	if let Some(applications) = manifest.applications_to_monitor
		&& let Some(applications) = applications.get(platform)
	{
		crate::application_watcher::start_monitoring(&plugin_uuid_2, applications).await;
	}

	Ok(())
}

pub async fn deactivate_plugin(app: &AppHandle, uuid: &str) -> Result<(), anyhow::Error> {
	{
		let mut namespaces = DEVICE_NAMESPACES.write().await;
		if let Some((namespace, _)) = namespaces.clone().iter().find(|(_, plugin)| uuid == **plugin) {
			namespaces.remove(namespace);
			drop(namespaces);
			let devices = crate::shared::DEVICES.iter().map(|v| v.key().to_owned()).filter(|id| &id[..2] == namespace).collect::<Vec<_>>();
			for device in devices {
				crate::events::inbound::devices::deregister_device("", crate::events::inbound::PayloadEvent { payload: device }).await?;
			}
			crate::events::frontend::update_devices().await;
		}
	}

	crate::application_watcher::stop_monitoring(uuid).await;

	if let Some(instance) = INSTANCES.lock().await.remove(uuid) {
		match instance {
			PluginInstance::Internal => {}
			PluginInstance::Webview => {
				if let Some(window) = app.get_webview_window(&uuid.replace('.', "_")) {
					window.close()?;
					tokio::time::sleep(std::time::Duration::from_millis(10)).await;
				}
			}
			PluginInstance::Node(mut child) | PluginInstance::Native(mut child) => {
				child.kill()?;
				child.wait()?;
			}
		}
		crate::events::forget_plugin_socket(uuid).await;
		Ok(())
	} else {
		Err(anyhow!("instance of plugin {} not found", uuid))
	}
}

/// Resolve an entry of the plugins directory to the plugin folder it refers to, following a symlink relative to the plugins directory.
/// Returns `Ok(None)` if the entry is not a directory, and an error if it or its symlink target cannot be read.
pub fn resolve_plugin_entry(entry: &path::Path) -> std::io::Result<Option<path::PathBuf>> {
	let path = if fs::symlink_metadata(entry)?.is_symlink() {
		entry.parent().unwrap_or_else(|| path::Path::new(".")).join(fs::read_link(entry)?)
	} else {
		entry.to_owned()
	};
	Ok(fs::metadata(&path)?.is_dir().then_some(path))
}

/// Start every plugin in the plugins directory that is not running yet (e.g. a newly dropped-in plugin pack).
/// Returns the ids of the plugins that were started.
pub async fn rescan_plugins(spawner_tx: mpsc::Sender<SpawnRequest>) -> Vec<String> {
	let mut started = vec![];
	let Ok(entries) = fs::read_dir(config_dir().join("plugins")) else { return started };
	for entry in entries.flatten() {
		let Ok(Some(path)) = resolve_plugin_entry(&entry.path()) else { continue };
		let id = path.file_name().unwrap().to_str().unwrap().to_owned();
		if INSTANCES.lock().await.contains_key(&id) {
			continue;
		}
		match initialise_plugin(path.clone(), spawner_tx.clone()).await {
			Ok(()) => started.push(id),
			Err(error) => warn!("Failed to initialise plugin at {}: {:#}", path.display(), error),
		}
	}
	started
}

/// Directory (inside the app bundle) holding the built-in M18 device driver. It is not part of the user's plugins directory.
pub fn m18_driver_dir() -> Option<path::PathBuf> {
	APP_HANDLE.get()?.path().resolve("m18-driver", tauri::path::BaseDirectory::Resource).ok()
}

/// Folder of a plugin by id: the built-in M18 driver lives in the app bundle, every other plugin in the plugins directory.
pub fn plugin_dir(id: &str) -> path::PathBuf {
	if let Some(dir) = m18_driver_dir().map(|dir| dir.join(id))
		&& dir.is_dir()
	{
		return dir;
	}
	config_dir().join("plugins").join(id)
}

/// Initialise plugins from the plugins directory.
pub fn initialise_plugins() {
	tokio::spawn(init_websocket_server());
	tokio::spawn(webserver::init_webserver(config_dir(), m18_driver_dir()));

	let plugin_dir = config_dir().join("plugins");
	let _ = fs::create_dir_all(&plugin_dir);
	let _ = fs::create_dir_all(log_dir().join("plugins"));

	if let Ok(Ok(entries)) = APP_HANDLE.get().unwrap().path().resolve("plugins", tauri::path::BaseDirectory::Resource).map(fs::read_dir) {
		for entry in entries.flatten() {
			if let Err(error) = (|| -> Result<(), anyhow::Error> {
				let builtin_version = semver::Version::parse(&serde_json::from_slice::<manifest::PluginManifest>(&fs::read(entry.path().join("manifest.json"))?)?.version)?;
				let existing_path = plugin_dir.join(entry.file_name());
				if (|| -> Result<(), anyhow::Error> {
					let existing_version = semver::Version::parse(&serde_json::from_slice::<manifest::PluginManifest>(&fs::read(existing_path.join("manifest.json"))?)?.version)?;
					if existing_version < builtin_version {
						Err(anyhow::anyhow!("builtin version is newer than existing version"))
					} else {
						Ok(())
					}
				})()
				.is_err()
				{
					if existing_path.exists() {
						fs::rename(&existing_path, existing_path.with_extension("old"))?;
					}
					if crate::shared::copy_dir(entry.path(), &existing_path).is_err() && existing_path.with_extension("old").exists() {
						fs::rename(existing_path.with_extension("old"), &existing_path)?;
					}
					let _ = fs::remove_dir_all(existing_path.with_extension("old"));
				}
				Ok(())
			})() {
				error!("Failed to upgrade builtin plugin {}: {}", entry.file_name().to_string_lossy(), error);
			}
		}
	}

	let (tx, rx) = mpsc::channel::<SpawnRequest>();
	APP_HANDLE.get().unwrap().manage(tx.clone());

	// Use a dedicated spawner thread so that plugin processes don't die due to PR_SET_PDEATHSIG when the parent Tokio worker exits
	std::thread::spawn(|| {
		for f in rx {
			match f() {
				Ok((plugin_uuid, child_type, mut command)) => match command.spawn() {
					Ok(child) => {
						INSTANCES.blocking_lock().insert(
							plugin_uuid,
							match child_type {
								PluginChildType::Native => PluginInstance::Native(child),
								PluginChildType::Node => PluginInstance::Node(child),
							},
						);
					}
					Err(error) => warn!("Failed to initialise plugin {}: {}", plugin_uuid, error),
				},
				Err(error) => warn!("Failed to initialise plugin: {}", error),
			}
		}
	});

	// The M18 device driver ships inside the app and runs straight from the bundle.
	if let Some(entries) = m18_driver_dir().and_then(|dir| fs::read_dir(dir).ok()) {
		for entry in entries.flatten().filter(|entry| entry.path().is_dir()) {
			let spawner_tx = tx.clone();
			tokio::spawn(async move {
				if let Err(error) = initialise_plugin(entry.path(), spawner_tx).await {
					error!("Failed to initialise M18 driver: {:#}", error);
				}
			});
		}
	}

	// Iterate through all directory entries in the plugins folder and initialise them as plugins if appropriate
	match fs::read_dir(&plugin_dir) {
		Ok(entries) => {
			for entry in entries {
				match entry.map(|entry| resolve_plugin_entry(&entry.path())) {
					Ok(Ok(Some(path))) => {
						let spawner_tx = tx.clone();
						tokio::spawn(async move {
							if let Err(error) = initialise_plugin(path.clone(), spawner_tx).await {
								warn!("Failed to initialise plugin at {}: {:#}", path.display(), error);
							}
						});
					}
					Ok(Ok(None)) => {}
					Ok(Err(error)) | Err(error) => warn!("Failed to read entry of plugins directory: {}", error),
				}
			}
		}
		Err(error) => error!("Failed to read plugins directory at {}: {}", plugin_dir.display(), error),
	}

	// On macOS, hidden WKWebView windows suspend JavaScript after ~7s.
	// Periodically eval a no-op to keep them alive.
	tokio::spawn(async {
		use tauri::Manager;
		let app = APP_HANDLE.get().unwrap();
		loop {
			tokio::time::sleep(std::time::Duration::from_secs(3)).await;
			let instances = INSTANCES.lock().await;
			for (uuid, _) in instances.iter().filter(|(_, instance)| matches!(instance, PluginInstance::Webview)) {
				if let Some(window) = app.get_webview_window(&uuid.replace('.', "_")) {
					let _ = window.eval("void(0);");
				}
			}
		}
	});
}

/// Start the WebSocket server that plugins communicate with.
async fn init_websocket_server() {
	let listener = match TcpListener::bind(format!("127.0.0.1:{}", *PORT_BASE)).await {
		Ok(listener) => listener,
		Err(error) => {
			error!("Failed to bind plugin WebSocket server to socket: {}", error);
			return;
		}
	};

	while let Ok((stream, _)) = listener.accept().await {
		tokio::spawn(accept_connection(stream));
	}
}

/// Handle incoming data from a WebSocket connection.
async fn accept_connection(stream: TcpStream) {
	// Give up on clients that connect but never finish the handshake or never send a first message.
	const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

	let mut socket = match tokio::time::timeout(TIMEOUT, tokio_tungstenite::accept_async(stream)).await {
		Ok(Ok(socket)) => socket,
		Ok(Err(error)) => {
			warn!("Failed to complete WebSocket handshake: {}", error);
			return;
		}
		Err(_) => {
			warn!("Timed out waiting for WebSocket handshake");
			return;
		}
	};

	let Ok(Some(Ok(register_event))) = tokio::time::timeout(TIMEOUT, socket.next()).await else {
		return;
	};
	let Ok(text) = register_event.clone().into_text() else {
		return;
	};
	match serde_json::from_str(&text) {
		Ok(event) => crate::events::register_plugin(event, socket).await,
		Err(_) => {
			let _ = crate::events::inbound::process_incoming_message(Ok(register_event), "", false).await;
		}
	}
}
