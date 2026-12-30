//! Built-in shortcut executor.
//!
//! A plugin pack whose manifest has `"Executor": "shortcut"` needs no program: every action carries a
//! `"Shortcut"` (e.g. `"cmd+shift+k"`, several strokes separated by spaces) and M18Deck presses it on `keyDown`.
//! `"TargetApps"` lists the apps (process name, or `.app` folder name without the extension) that must be in front.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use dashmap::DashMap;
use log::{debug, warn};

struct Pack {
	/// No program behind the pack: every event is consumed. Otherwise only the shortcut actions are handled here.
	pure: bool,
	targets: Vec<String>,
	shortcuts: HashMap<String, String>,
}

static PACKS: LazyLock<DashMap<String, Pack>> = LazyLock::new(DashMap::new);

/// Read a shortcut pack's manifest. Returns None for a regular (program) plugin, else whether the pack is pure (has no program).
pub fn register(plugin: &str, manifest: &serde_json::Value) -> Option<bool> {
	if manifest.get("Executor").and_then(|v| v.as_str()) != Some("shortcut") {
		return None;
	}
	let pure = manifest.get("CodePath").is_none() && manifest.get("CodePathMac").is_none() && manifest.get("CodePaths").is_none();
	let targets = manifest
		.get("TargetApps")
		.and_then(|v| v.as_array())
		.map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_lowercase())).collect())
		.unwrap_or_default();
	let mut shortcuts = HashMap::new();
	for action in manifest.get("Actions").and_then(|v| v.as_array()).into_iter().flatten() {
		if let (Some(uuid), Some(shortcut)) = (action.get("UUID").and_then(|v| v.as_str()), action.get("Shortcut").and_then(|v| v.as_str())) {
			if parse_sequence(shortcut).is_none() {
				warn!("Shortcut pack {plugin}: cannot parse shortcut {shortcut:?} of action {uuid}");
			}
			shortcuts.insert(uuid.to_owned(), shortcut.to_owned());
		}
	}
	PACKS.insert(plugin.to_owned(), Pack { pure, targets, shortcuts });
	Some(pure)
}

/// Handle an event meant for a shortcut pack. Returns true if `plugin` is a shortcut pack (the event is consumed).
pub fn handle(plugin: &str, event: &serde_json::Value) -> bool {
	let Some(pack) = PACKS.get(plugin) else { return false };
	let own = event.get("action").and_then(|v| v.as_str()).and_then(|a| pack.shortcuts.get(a)).cloned();
	// Packs that also have a program keep forwarding everything that is not one of their shortcut actions.
	if own.is_none() && !pack.pure {
		return false;
	}
	if event.get("event").and_then(|v| v.as_str()) != Some("keyDown") {
		return true;
	}
	let Some(shortcut) = own else { return true };
	let targets = pack.targets.clone();
	drop(pack);
	tokio::spawn(async move {
		if !targets.is_empty() && !target_in_front(&targets).await {
			debug!("Shortcut {shortcut} ignored: target app is not in front");
			return;
		}
		if let Err(error) = press(&shortcut).await {
			warn!("Failed to press {shortcut}: {error}");
		}
	});
	true
}

async fn target_in_front(targets: &[String]) -> bool {
	let Ok(Ok(win)) = tokio::task::spawn_blocking(active_win_pos_rs::get_active_window).await else { return false };
	let name = win.app_name.to_lowercase();
	let bundle = win
		.process_path
		.to_string_lossy()
		.split('/')
		.find_map(|part| part.strip_suffix(".app").map(str::to_lowercase))
		.unwrap_or_default();
	let process = win.process_path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
	targets.iter().any(|t| *t == name || *t == bundle || *t == process)
}

async fn press(shortcut: &str) -> Result<(), String> {
	let strokes = parse_sequence(shortcut).ok_or("unknown key")?;
	for (i, (code, flags)) in strokes.into_iter().enumerate() {
		if i > 0 {
			tokio::time::sleep(Duration::from_millis(60)).await;
		}
		tokio::task::spawn_blocking(move || post(code, flags)).await.map_err(|e| e.to_string())??;
	}
	Ok(())
}

fn post(code: u16, flags: CGEventFlags) -> Result<(), String> {
	let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState).map_err(|_| "cannot create event source")?;
	for down in [true, false] {
		let event = CGEvent::new_keyboard_event(source.clone(), code, down).map_err(|_| "cannot create key event")?;
		event.set_flags(flags);
		event.post(CGEventTapLocation::HID);
	}
	Ok(())
}

fn parse_sequence(shortcut: &str) -> Option<Vec<(u16, CGEventFlags)>> {
	let strokes: Option<Vec<_>> = shortcut.split_whitespace().map(parse_stroke).collect();
	strokes.filter(|s| !s.is_empty())
}

fn parse_stroke(stroke: &str) -> Option<(u16, CGEventFlags)> {
	let mut flags = CGEventFlags::empty();
	let mut code = None;
	// "+" itself is a key when written as "cmd++" or "plus".
	let lower = stroke.to_lowercase();
	let (mods, key) = match lower.strip_suffix("++") {
		Some(rest) => (rest, "="),
		None => lower.rsplit_once('+').unwrap_or(("", &lower)),
	};
	for m in mods.split('+').filter(|m| !m.is_empty()) {
		flags |= match m {
			"cmd" | "command" | "meta" | "super" => CGEventFlags::CGEventFlagCommand,
			"shift" => CGEventFlags::CGEventFlagShift,
			"opt" | "option" | "alt" => CGEventFlags::CGEventFlagAlternate,
			"ctrl" | "control" => CGEventFlags::CGEventFlagControl,
			"fn" => CGEventFlags::CGEventFlagSecondaryFn,
			_ => return None,
		};
	}
	if !key.is_empty() {
		code = keycode(key);
	}
	code.map(|c| (c, flags))
}

fn keycode(key: &str) -> Option<u16> {
	Some(match key {
		"a" => 0, "s" => 1, "d" => 2, "f" => 3, "h" => 4, "g" => 5, "z" => 6, "x" => 7, "c" => 8, "v" => 9, "b" => 11,
		"q" => 12, "w" => 13, "e" => 14, "r" => 15, "y" => 16, "t" => 17, "1" => 18, "2" => 19, "3" => 20, "4" => 21,
		"6" => 22, "5" => 23, "=" | "equal" | "plus" => 24, "9" => 25, "7" => 26, "-" | "minus" => 27, "8" => 28, "0" => 29,
		"]" => 30, "o" => 31, "u" => 32, "[" => 33, "i" => 34, "p" => 35, "return" | "enter" => 36, "l" => 37, "j" => 38,
		"'" | "quote" => 39, "k" => 40, ";" | "semicolon" => 41, "\\" | "backslash" => 42, "," | "comma" => 43,
		"/" | "slash" => 44, "n" => 45, "m" => 46, "." | "period" => 47, "tab" => 48, "space" => 49, "`" | "grave" => 50,
		"delete" | "backspace" => 51, "escape" | "esc" => 53,
		"f17" => 64, "f18" => 79, "f19" => 80, "f20" => 90, "f5" => 96, "f6" => 97, "f7" => 98, "f3" => 99, "f8" => 100,
		"f9" => 101, "f11" => 103, "f13" => 105, "f16" => 106, "f14" => 107, "f10" => 109, "f12" => 111, "f15" => 113,
		"home" => 115, "pageup" => 116, "forwarddelete" => 117, "f4" => 118, "end" => 119, "f2" => 120, "pagedown" => 121,
		"f1" => 122, "left" => 123, "right" => 124, "down" => 125, "up" => 126,
		_ => return None,
	})
}

#[cfg(test)]
mod tests {
	#[test]
	fn parse() {
		assert!(super::parse_sequence("cmd+shift+k").is_some());
		assert!(super::parse_sequence("cmd+k cmd+b").is_some());
		assert!(super::parse_sequence("ctrl+`").is_some());
		assert!(super::parse_sequence("cmd++").is_some());
		assert!(super::parse_sequence("cmd+nope").is_none());
		assert!(super::parse_sequence("").is_none());
	}

	unsafe extern "C" {
		fn CGEventPostToPid(pid: i32, event: *const std::ffi::c_void);
	}

	/// Posts straight to one process (not the front app), so it never types into whatever the user is using.
	#[test]
	#[ignore]
	fn live_calculator() {
		let pid: i32 = std::env::var("CALC_PID").unwrap().parse().unwrap();
		let source = super::CGEventSource::new(super::CGEventSourceStateID::HIDSystemState).unwrap();
		for (code, flags) in super::parse_sequence("7 shift+= 8 return").unwrap() {
			for down in [true, false] {
				let event = super::CGEvent::new_keyboard_event(source.clone(), code, down).unwrap();
				event.set_flags(flags);
				unsafe { CGEventPostToPid(pid, foreign_types::ForeignType::as_ptr(&event) as *const _) };
			}
			std::thread::sleep(std::time::Duration::from_millis(100));
		}
	}
}
