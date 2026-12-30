import text from "../../product_name.txt?raw" with { type: "text" };
export const PRODUCT_NAME = text.trim();

import { type Writable, writable } from "svelte/store";

import type DeviceSelector from "../components/DeviceSelector.svelte";
import type ProfileManager from "../components/ProfileManager.svelte";

export const deviceSelector: Writable<DeviceSelector | null> = writable(null);
export const profileManager: Writable<ProfileManager | null> = writable(null);
