<script lang="ts">
	import type { ActionInstance } from "$lib/ActionInstance";
	import type { Context } from "$lib/Context";
	import type { DeviceInfo } from "$lib/DeviceInfo";
	import type { Profile } from "$lib/Profile";
	import type { CopiedItem } from "$lib/propertyInspector";

	import Key from "./Key.svelte";

	import { t } from "$lib/i18n";
	import { LED_ACTION, LED_POSITION } from "$lib/packs";
	import { inspectedInstance, placeAction } from "$lib/propertyInspector";

	import { invoke } from "@tauri-apps/api/core";
	import { listen } from "@tauri-apps/api/event";
	import type { Action } from "$lib/Action";
	import type { Profile as ProfileT } from "$lib/Profile";
	import { onDestroy } from "svelte";

	// M18: 15 LCD keys (3x5) + 3 hardware buttons below. Position 19 is a hidden slot holding the LED colours.
	const LCD_KEYS = Array.from({ length: 15 }, (_, i) => i);
	const BUTTONS = [15, 16, 17];

	export let device: DeviceInfo;
	export let profile: Profile;

	export let selectedDevice: string;

	type UpdateStateEvent = { context: string; contents: ActionInstance | null };
	type InstanceRequest = () => Promise<ActionInstance | null>;

	// Creating or moving an instance sends willAppear to its plugin before the backend replies.
	// If the plugin sets its image or title straight away, that update_state event can arrive first,
	// and the reply still holds the instance as it was before the change. Prefer the newest update_state.
	async function withLatestState(destination: Context, request: InstanceRequest): Promise<ActionInstance | null> {
		const target = `${destination.device}.${destination.profile}.${destination.controller}.${destination.position}.0`;
		let latest: ActionInstance | null = null;

		const unlisten = await listen<UpdateStateEvent>("update_state", ({ payload }) => {
			if (payload.context == target) latest = payload.contents;
		});

		try {
			const response = await request();
			return response && latest ? latest : response;
		} finally {
			unlisten();
		}
	}

	function handleDragStart({ dataTransfer }: DragEvent, controller: string, position: number) {
		if (!dataTransfer) return;
		dataTransfer.effectAllowed = "move";
		dataTransfer.setData("controller", controller);
		dataTransfer.setData("position", position.toString());
	}

	function handleDragOver(event: DragEvent) {
		event.preventDefault();
		if (!event.dataTransfer) return;
		if (event.dataTransfer.types.includes("action")) event.dataTransfer.dropEffect = "copy";
		else if (event.dataTransfer.types.includes("controller")) event.dataTransfer.dropEffect = "move";
	}

	async function handleDrop({ dataTransfer }: DragEvent, controller: string, position: number) {
		let context = { device: device.id, profile: profile.id, controller, position };
		let array = profile.keys;
		if (dataTransfer?.getData("action")) {
			let action = JSON.parse(dataTransfer?.getData("action"));
			if (array[position]) {
				return;
			}
			const create: InstanceRequest = () => invoke("create_instance", { context, action });
			array[position] = await withLatestState(context, create);
			profile = profile;
		} else if (dataTransfer?.getData("controller")) {
			let oldController = dataTransfer?.getData("controller");
			let oldArray = profile.keys;
			let oldPosition = parseInt(dataTransfer?.getData("position"));
			const source = { device: device.id, profile: profile.id, controller: oldController, position: oldPosition };
			const move: InstanceRequest = () => invoke("move_instance", { source, destination: context, retain: false });
			let response = await withLatestState(context, move);
			if (response) {
				array[position] = response;
				oldArray[oldPosition] = null;
				profile = profile;
			}
		}
	}

	async function handlePaste(item: CopiedItem, destination: Context) {
		let array = profile.keys;

		if (item.type == "action") {
			if (array[destination.position]) return;
			const create: InstanceRequest = () => invoke("create_instance", { context: destination, action: item.action });
			array[destination.position] = await withLatestState(destination, create);
			profile = profile;
			return;
		}

		const move: InstanceRequest = () => invoke("move_instance", { source: item.source, destination, retain: true });
		let response = await withLatestState(destination, move);
		if (response) {
			array[destination.position] = response;
			profile = profile;
		}
	}

	// Let the action list place an action into the currently selected empty key.
	placeAction.set(async (context, action) => {
		if (context.device != device.id) return;
		await handlePaste({ type: "action", action }, context);
		$inspectedInstance = `${context.device}.${context.profile}.${context.controller}.${context.position}.0`;
	});

	// ---- LED bars: stored as a hidden "Set LED Colors" instance in each profile ----
	const DEFAULT_LED = "#780000";
	$: ledInstance = profile.keys[LED_POSITION];
	$: ledSide = (index: number) => (ledInstance?.settings?.ledColors?.[index] as string | undefined) ?? DEFAULT_LED;
	$: ledActive = !!ledInstance && $inspectedInstance == ledInstance.context;

	async function openLeds() {
		if (!profile.keys[LED_POSITION]) {
			const categories: { [name: string]: { actions: Action[] } } = await invoke("get_categories");
			const action = Object.values(categories).flatMap((c) => c.actions).find((a) => a.uuid == LED_ACTION);
			if (!action) return;
			const context = { device: device.id, profile: profile.id, controller: "Keypad", position: LED_POSITION };
			const create: InstanceRequest = () => invoke("create_instance", { context, action });
			profile.keys[LED_POSITION] = await withLatestState(context, create);
			profile = profile;
		}
		const created = profile.keys[LED_POSITION];
		if (created) $inspectedInstance = created.context;
	}

	// The LED settings page saves straight to the plugin, so re-read the colours while it is open.
	const poll = setInterval(async () => {
		if (!ledActive) return;
		try {
			const fresh: ProfileT = await invoke("get_selected_profile", { device: device.id });
			if (fresh.id == profile.id && fresh.keys[LED_POSITION]) {
				profile.keys[LED_POSITION] = { ...profile.keys[LED_POSITION]!, settings: fresh.keys[LED_POSITION]!.settings };
				profile = profile;
			}
		} catch {}
	}, 1000);
	onDestroy(() => clearInterval(poll));
</script>

{#key device}
	<div class="flex justify-center pt-3.5 select-none" class:hidden={selectedDevice != device.id}>
		<div class="frame" role="grid" aria-label={device.name} tabindex="-1" on:click={() => inspectedInstance.set(null)} on:keyup={() => inspectedInstance.set(null)}>
			<div class="grid grid-cols-[repeat(5,72px)] gap-2" role="rowgroup">
				{#each LCD_KEYS as position (position)}
					<Key
						context={{ device: device.id, profile: profile.id, controller: "Keypad", position }}
						bind:inslot={profile.keys[position]}
						on:dragover={handleDragOver}
						on:drop={(event) => handleDrop(event, "Keypad", position)}
						on:dragstart={(event) => handleDragStart(event, "Keypad", position)}
						{handlePaste}
						size={144}
						number={position + 1}
						label="{$t('device_view.key')} {position + 1}"
					/>
				{/each}
			</div>
			<div class="flex items-center justify-center gap-2.5 mt-3.5">
				<button class="led" class:on={ledActive} style="background:{ledSide(22)};color:{ledSide(22)}" title={$t("device_view.led")} aria-label={$t("device_view.led")} on:click|stopPropagation={openLeds}></button>
				{#each BUTTONS as position (position)}
					<Key
						context={{ device: device.id, profile: profile.id, controller: "Keypad", position }}
						bind:inslot={profile.keys[position]}
						on:dragover={handleDragOver}
						on:drop={(event) => handleDrop(event, "Keypad", position)}
						on:dragstart={(event) => handleDragStart(event, "Keypad", position)}
						{handlePaste}
						size={144}
						round
						number={position + 1}
						label="{$t('device_view.key')} {position + 1}"
					/>
				{/each}
				<button class="led" class:on={ledActive} style="background:{ledSide(23)};color:{ledSide(23)}" title={$t("device_view.led")} aria-label={$t("device_view.led")} on:click|stopPropagation={openLeds}></button>
			</div>
		</div>
	</div>
{/key}

<style>
	.frame {
		width: 428px;
		padding: 18px 16px 14px;
		background: #202024;
		border: 2px solid #5a5a63;
		border-radius: 20px;
	}
	.led {
		width: 34px;
		height: 5px;
		border-radius: 3px;
		box-shadow: 0 0 8px currentColor;
	}
	.led.on {
		outline: 2px solid #3b82f6;
		outline-offset: 3px;
	}
</style>
