import type { Action } from "./Action.ts";

import { invoke } from "@tauri-apps/api/core";
import { writable } from "svelte/store";

// Plugin that drives the M18 device itself. Its only action (Set LED Colors) is opened from the LED bars, not from the action list.
export const M18_PLUGIN = "com.github.ibanks42.opendeck-m18";
export const LED_ACTION = `${M18_PLUGIN}.set-led-colors`;
// Hidden key slot (the M18 has no 20th key) that stores the LED colours of each profile.
export const LED_POSITION = 19;

export type Pack = {
	id: string;
	name: string;
	icon: string;
	version: string;
	builtin: boolean;
	registered: boolean;
	actions: Action[];
};

export const packs = writable<Pack[]>([]);
// Id of the plugin pack shown in the action list.
export const selectedPack = writable<string>("");

export async function reloadPacks() {
	const categories: { [name: string]: { actions: Action[] } } = await invoke("get_categories");
	const plugins: any[] = await invoke("list_plugins");
	const all = Object.values(categories).flatMap((c) => c.actions);
	const list: Pack[] = plugins
		.filter((p) => !p.id.startsWith(M18_PLUGIN))
		.map((p) => ({
			id: p.id,
			name: p.name,
			icon: p.icon,
			version: p.version,
			builtin: p.builtin,
			registered: p.registered,
			actions: all.filter((a) => a.plugin == p.id && a.visible_in_action_list),
		}))
		// The macOS pack goes first, then alphabetical.
		.sort((a, b) => Number(/macos/i.test(b.id)) - Number(/macos/i.test(a.id)) || a.name.localeCompare(b.name));
	// The Starter Pack's actions (run command, open URL, ...) are shown inside the macOS pack, which is named "MacOS".
	const mac = list.find((p) => /macos/i.test(p.id));
	const starter = list.find((p) => p.id.includes("starterpack"));
	if (mac && starter) {
		mac.actions = [...mac.actions, ...starter.actions];
		list.splice(list.indexOf(starter), 1);
	}
	if (mac) mac.name = "MacOS";
	packs.set(list);
	selectedPack.update((id) => (list.some((p) => p.id == id && p.actions.length) ? id : (list.find((p) => p.actions.length)?.id ?? "")));
}
