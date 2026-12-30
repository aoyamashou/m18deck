//! macOS system actions (lock, sleep, restart, trash, hidden files, app hiding/quitting, ...),
//! modelled on Tinycast's System Actions (https://github.com/abue-ammar/tinycast, GPL-3.0).

use std::ffi::{c_char, c_int, c_void};
use std::process::Command;

use openaction::*;

fn run(program: &str, args: &[&str]) -> Result<String, String> {
	let output = Command::new(program).args(args).output().map_err(|e| e.to_string())?;
	if output.status.success() {
		Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
	} else {
		Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
	}
}

fn script(source: &str) -> Result<String, String> {
	run("/usr/bin/osascript", &["-e", source])
}

/// Ask before something destructive. Returns false on Cancel, on timeout, or if the dialog cannot be shown.
fn confirm(message: &str) -> bool {
	let source = format!(
		"display dialog \"{}\" with title \"M18Deck\" buttons {{\"取消\", \"确定\"}} default button \"取消\" cancel button \"取消\" with icon caution giving up after 20",
		message.replace('"', "'")
	);
	script(&source).is_ok_and(|out| out.contains("button returned:确定") && !out.contains("gave up:true"))
}

const SKIP_APPS: &str = "name is not \"Finder\" and name is not \"M18Deck\" and name is not \"opendeck\"";

fn lock_screen() -> Result<(), String> {
	unsafe extern "C" {
		fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
		fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
	}
	unsafe {
		let handle = dlopen(c"/System/Library/PrivateFrameworks/login.framework/Versions/Current/login".as_ptr(), 2);
		if handle.is_null() {
			return Err("screen locking is unavailable".into());
		}
		let symbol = dlsym(handle, c"SACLockScreenImmediate".as_ptr());
		if symbol.is_null() {
			return Err("this macOS version does not expose screen locking".into());
		}
		let lock: extern "C" fn() -> c_int = std::mem::transmute(symbol);
		lock();
	}
	Ok(())
}

fn execute(id: &str) -> Result<(), String> {
	match id {
		"lock-screen" => lock_screen(),
		"sleep" => run("/usr/bin/pmset", &["sleepnow"]).map(drop),
		"sleep-displays" => run("/usr/bin/pmset", &["displaysleepnow"]).map(drop),
		"screensaver" => run("/usr/bin/open", &["-a", "ScreenSaverEngine"]).map(drop),
		"dark-mode" => script("tell application \"System Events\" to tell appearance preferences to set dark mode to not dark mode").map(drop),
		"restart" => {
			if !confirm("现在重启 Mac？有未保存内容的应用可能会询问是否保存。") {
				return Ok(());
			}
			script("tell application \"System Events\" to restart with state saving preference").map(drop)
		}
		"shutdown" => {
			if !confirm("现在关机？有未保存内容的应用可能会询问是否保存。") {
				return Ok(());
			}
			script("tell application \"System Events\" to shut down with state saving preference").map(drop)
		}
		"logout" => {
			if !confirm("现在注销当前用户？有未保存内容的应用可能会询问是否保存。") {
				return Ok(());
			}
			script("tell application \"System Events\" to log out").map(drop)
		}
		"open-trash" => script("tell application \"Finder\" to activate\ntell application \"Finder\" to open trash").map(drop),
		"empty-trash" => {
			let count: i64 = script("tell application \"Finder\" to count items of trash")?.parse().unwrap_or(0);
			if count == 0 || !confirm(&format!("清空废纸篓？其中 {count} 个项目将被永久删除。")) {
				return Ok(());
			}
			script("tell application \"Finder\" to empty trash").map(drop)
		}
		"eject-all" => script("tell application \"Finder\" to eject (every disk whose ejectable is true)").map(drop),
		"hidden-files" => {
			let shown = run("/usr/bin/defaults", &["read", "com.apple.finder", "AppleShowAllFiles"]).is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
			run("/usr/bin/defaults", &["write", "com.apple.finder", "AppleShowAllFiles", "-bool", if shown { "false" } else { "true" }])?;
			let _ = run("/usr/bin/killall", &["Finder"]);
			Ok(())
		}
		"hide-others" => script(&format!(
			"tell application \"System Events\" to set visible of (every application process whose background only is false and frontmost is false and visible is true and {SKIP_APPS}) to false"
		))
		.map(drop),
		"unhide-all" => script("tell application \"System Events\" to set visible of (every application process whose background only is false and visible is false) to true").map(drop),
		"quit-all" => {
			let names = script(&format!("tell application \"System Events\" to get name of every application process whose background only is false and {SKIP_APPS}"))?;
			let count = names.split(", ").filter(|n| !n.is_empty()).count();
			if count == 0 || !confirm(&format!("退出其它 {count} 个应用？有未保存内容的应用可能会询问是否保存。")) {
				return Ok(());
			}
			script(&format!(
				"tell application \"System Events\" to set appNames to name of every application process whose background only is false and {SKIP_APPS}\nrepeat with appName in appNames\ntry\ntell application (appName as text) to quit\nend try\nend repeat"
			))
			.map(drop)
		}
		other => Err(format!("unknown system action {other}")),
	}
}

async fn fire(id: &'static str) -> OpenActionResult<()> {
	match tokio::task::spawn_blocking(move || execute(id)).await {
		Ok(Ok(())) => {}
		Ok(Err(error)) => log::warn!("System action {id} failed: {error}"),
		Err(error) => log::warn!("System action {id} panicked: {error}"),
	}
	Ok(())
}

macro_rules! system_action {
	($name:ident, $uuid:literal, $id:literal) => {
		pub struct $name;
		#[async_trait]
		impl Action for $name {
			const UUID: &'static str = $uuid;
			type Settings = serde_json::Value;

			async fn key_down(&self, _instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
				fire($id).await
			}
		}
	};
}

system_action!(LockScreen, "com.amansprojects.starterpack.sys-lock-screen", "lock-screen");
system_action!(Sleep, "com.amansprojects.starterpack.sys-sleep", "sleep");
system_action!(SleepDisplays, "com.amansprojects.starterpack.sys-sleep-displays", "sleep-displays");
system_action!(Screensaver, "com.amansprojects.starterpack.sys-screensaver", "screensaver");
system_action!(DarkMode, "com.amansprojects.starterpack.sys-dark-mode", "dark-mode");
system_action!(Restart, "com.amansprojects.starterpack.sys-restart", "restart");
system_action!(Shutdown, "com.amansprojects.starterpack.sys-shutdown", "shutdown");
system_action!(Logout, "com.amansprojects.starterpack.sys-logout", "logout");
system_action!(OpenTrash, "com.amansprojects.starterpack.sys-open-trash", "open-trash");
system_action!(EmptyTrash, "com.amansprojects.starterpack.sys-empty-trash", "empty-trash");
system_action!(EjectAll, "com.amansprojects.starterpack.sys-eject-all", "eject-all");
system_action!(HiddenFiles, "com.amansprojects.starterpack.sys-hidden-files", "hidden-files");
system_action!(HideOthers, "com.amansprojects.starterpack.sys-hide-others", "hide-others");
system_action!(UnhideAll, "com.amansprojects.starterpack.sys-unhide-all", "unhide-all");
system_action!(QuitAll, "com.amansprojects.starterpack.sys-quit-all", "quit-all");

pub async fn register_all() {
	register_action(LockScreen).await;
	register_action(Sleep).await;
	register_action(SleepDisplays).await;
	register_action(Screensaver).await;
	register_action(DarkMode).await;
	register_action(Restart).await;
	register_action(Shutdown).await;
	register_action(Logout).await;
	register_action(OpenTrash).await;
	register_action(EmptyTrash).await;
	register_action(EjectAll).await;
	register_action(HiddenFiles).await;
	register_action(HideOthers).await;
	register_action(UnhideAll).await;
	register_action(QuitAll).await;
}
