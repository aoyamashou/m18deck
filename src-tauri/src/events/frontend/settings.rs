use super::Error;

use crate::built_info;
use crate::shared::{PRODUCT_NAME, config_dir};

use std::fs::{File, read_dir};
use std::io::Write;
use std::path::{Path, PathBuf};

use path_slash::PathExt;
use tauri::{AppHandle, Manager, command};
#[cfg(not(debug_assertions))]
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::{DialogExt, FilePath};
use zip::{ZipWriter, write::FileOptions};

#[command]
pub async fn get_settings() -> crate::store::Settings {
	crate::store::get_settings().value
}

#[command]
pub async fn set_settings(_app: AppHandle, settings: crate::store::Settings) -> Result<(), Error> {
	#[cfg(not(debug_assertions))]
	let _ = match settings.autolaunch {
		true => _app.autolaunch().enable(),
		false => _app.autolaunch().disable(),
	};

	crate::events::outbound::devices::set_brightness(settings.brightness).await?;
	crate::device_sleep::update_sleep_timeout_minutes(settings.sleep_timeout_minutes).await?;
	crate::device_sleep::update_sleep_when_computer_locked(settings.sleep_when_computer_locked).await?;

	let mut store = crate::store::SETTINGS_MUT.lock().await;
	store.value = settings;
	store.save()?;
	Ok(())
}

#[command]
pub fn open_config_directory() -> Result<(), Error> {
	if let Err(error) = open::that_detached(config_dir()) {
		return Err(anyhow::Error::from(error).into());
	}
	Ok(())
}

#[command]
pub fn open_log_directory() -> Result<(), Error> {
	if let Err(error) = open::that_detached(crate::shared::log_dir()) {
		return Err(anyhow::Error::from(error).into());
	}
	Ok(())
}

#[command]
pub fn get_build_info() -> String {
	format!(
		r#"
		<details>
			<summary> {} v{} ({}) on {} </summary>
			{}
		</details>
		"#,
		PRODUCT_NAME,
		built_info::PKG_VERSION,
		built_info::GIT_COMMIT_HASH_SHORT.unwrap_or("commit hash unknown"),
		built_info::TARGET,
		built_info::DIRECT_DEPENDENCIES_STR
	)
}

fn add_dir_to_zip<W: Write + std::io::Seek>(zip: &mut ZipWriter<W>, base_dir: &Path, current_dir: &Path, options: FileOptions<()>, skip_paths: &[PathBuf]) -> std::io::Result<()> {
	for entry in read_dir(current_dir)? {
		let entry = entry?;
		let path = entry.path();
		if skip_paths.contains(&path) {
			continue;
		}
		let relative = path.strip_prefix(base_dir).unwrap();

		if path.is_dir() {
			zip.add_directory(relative.to_slash_lossy(), options)?;
			add_dir_to_zip(zip, base_dir, &path, options, skip_paths)?;
		} else {
			zip.start_file(relative.to_slash_lossy(), options)?;
			let mut file = File::open(&path)?;
			std::io::copy(&mut file, zip)?;
		}
	}
	Ok(())
}

#[command]
pub async fn backup_config_directory(app: AppHandle) -> Result<bool, Error> {
	let filename = format!(
		"{}_config_{}_{}_{}.zip",
		PRODUCT_NAME,
		std::env::consts::OS,
		std::env::consts::ARCH.replace("_", "-"),
		chrono::Local::now().format("%Y%m%d")
	);

	let path = app
		.dialog()
		.file()
		.set_file_name(filename)
		.add_filter(format!("{} config backup", PRODUCT_NAME), &["zip"])
		.blocking_save_file();

	let Some(FilePath::Path(path)) = path else {
		return Ok(false);
	};
	let _ = std::fs::remove_file(&path);

	let temp_path = path.with_extension("zip.part");
	let file = File::create(&temp_path)?;

	let mut skip_paths = vec![temp_path.clone()];
	let config_dir = config_dir();

	if let Some(builtin_plugins) = app
		.path()
		.resolve("plugins", tauri::path::BaseDirectory::Resource)
		.ok()
		.and_then(|p| read_dir(p).ok())
		.map(|e| e.into_iter().flatten().map(|x| config_dir.join("plugins").join(x.file_name())).collect::<Vec<_>>())
	{
		skip_paths.extend(builtin_plugins);
	};

	let mut zip = ZipWriter::new(file);
	let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
	add_dir_to_zip(&mut zip, &config_dir, &config_dir, options, &skip_paths)?;
	zip.finish().map_err(anyhow::Error::from)?;

	std::fs::rename(temp_path, path)?;

	Ok(true)
}

#[command]
pub async fn restore_config_directory(app: AppHandle) -> Result<(), Error> {
	let path = app.dialog().file().add_filter(format!("{} config backup", PRODUCT_NAME), &["zip"]).blocking_pick_file();

	let Some(FilePath::Path(path)) = path else {
		return Ok(());
	};

	let config_dir = config_dir();
	let temp_dir = config_dir.with_extension("temp");
	let backup_dir = config_dir.with_extension("bak");
	let _ = std::fs::remove_dir_all(&temp_dir);
	let _ = std::fs::remove_dir_all(&backup_dir);

	crate::zip_extract::extract(File::open(path)?, &temp_dir, None).map_err(anyhow::Error::from)?;
	std::fs::rename(&config_dir, &backup_dir)?;
	std::fs::rename(temp_dir, &config_dir)?;
	let _ = std::fs::remove_dir_all(backup_dir);

	crate::shared::restart(&app);
}

/// Accessibility ("System & App Protection Override" on macOS 27.3+) permission, needed to press keys for shortcut packs.
mod accessibility {
	use core_foundation::base::{CFType, TCFType};
	use core_foundation::boolean::CFBoolean;
	use core_foundation::dictionary::CFDictionary;
	use core_foundation::string::{CFString, CFStringRef};
	use std::ffi::{c_char, c_void};

	#[link(name = "ApplicationServices", kind = "framework")]
	unsafe extern "C" {
		fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
		static kAXTrustedCheckOptionPrompt: CFStringRef;
	}
	unsafe extern "C" {
		fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
	}

	/// Look up a CFString constant that only exists on newer macOS versions.
	fn symbol(name: &'static [u8]) -> Option<CFString> {
		// RTLD_DEFAULT is (void*)-2 on macOS.
		let pointer = unsafe { dlsym(-2isize as *mut c_void, name.as_ptr().cast()) } as *const CFStringRef;
		(!pointer.is_null()).then(|| unsafe { CFString::wrap_under_get_rule(*pointer) })
	}

	/// True on macOS 27.3+, where the permission is granted per target app and "all apps" must be asked for explicitly.
	pub fn per_app_model() -> bool {
		symbol(b"kAXTrustedCheckOptionTargetBundleIdentifier\0").is_some()
	}

	pub fn trusted(prompt: bool) -> bool {
		let mut pairs: Vec<(CFString, CFType)> = vec![];
		if prompt {
			pairs.push((unsafe { CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt) }, CFBoolean::true_value().as_CFType()));
		}
		if let (Some(key), Some(all)) = (symbol(b"kAXTrustedCheckOptionTargetBundleIdentifier\0"), symbol(b"kAXTrustedCheckTargetAllApplications\0")) {
			pairs.push((key, all.as_CFType()));
		}
		let options = CFDictionary::from_CFType_pairs(&pairs);
		unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef().cast()) }
	}
}

#[derive(serde::Serialize)]
pub struct AccessibilityStatus {
	granted: bool,
	/// macOS 27.3+: the permission is named "System & App Protection Override".
	per_app_model: bool,
}

#[command]
pub async fn get_accessibility_status() -> AccessibilityStatus {
	AccessibilityStatus {
		granted: accessibility::trusted(false),
		per_app_model: accessibility::per_app_model(),
	}
}

/// Ask macOS to prompt for the permission and open the matching System Settings pane.
#[command]
pub async fn open_accessibility_settings() {
	accessibility::trusted(true);
	let pane = if accessibility::per_app_model() {
		"x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility"
	} else {
		"x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
	};
	let _ = std::process::Command::new("open").arg(pane).spawn();
}
