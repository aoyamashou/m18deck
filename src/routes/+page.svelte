<script lang="ts">
	import type { DeviceInfo } from "$lib/DeviceInfo";
	import type { Profile } from "$lib/Profile";

	import { t } from "$lib/i18n";
	import { initPortBase } from "$lib/ports";
	import { deviceSelector, PRODUCT_NAME, profileManager } from "$lib/singletons";
	import { getCurrentWindow } from "@tauri-apps/api/window";

	import ActionList from "../components/ActionList.svelte";
	import DeviceSelector from "../components/DeviceSelector.svelte";
	import DeviceView from "../components/DeviceView.svelte";
	import NoDevicesDetected from "../components/NoDevicesDetected.svelte";
	import PluginManager from "../components/PluginManager.svelte";
	import ProfileManager from "../components/ProfileManager.svelte";
	import PropertyInspectorView from "../components/PropertyInspectorView.svelte";
	import SettingsView from "../components/SettingsView.svelte";

	let devices: { [id: string]: DeviceInfo } = {};
	let selectedDevice: string;
	let selectedProfiles: { [id: string]: Profile } = {};

	initPortBase();

	getCurrentWindow().setTitle(`${PRODUCT_NAME} Build ${__BUILD__}`);

	// Drag the divider between the profile list and the plugin-pack list.
	let profileHeight = 140;
	function dragSplit(event: MouseEvent) {
		event.preventDefault();
		const y0 = event.clientY;
		const h0 = profileHeight;
		const move = (e: MouseEvent) => (profileHeight = Math.max(46, Math.min(300, h0 + e.clientY - y0)));
		const up = () => {
			document.removeEventListener("mousemove", move);
			document.removeEventListener("mouseup", up);
		};
		document.addEventListener("mousemove", move);
		document.addEventListener("mouseup", up);
	}
</script>

<svelte:window on:dragover={(event) => event.preventDefault()} on:drop={(event) => event.preventDefault()} />

<DeviceSelector bind:devices bind:value={selectedDevice} bind:selectedProfiles bind:this={$deviceSelector} />

<div class="relative flex flex-row h-screen overflow-hidden text-[13px] text-neutral-300 bg-[#1f1f22]" style="--profile-height: {profileHeight}px">
	{#if selectedDevice && devices[selectedDevice] && selectedProfiles[selectedDevice]}
		<section class="flex flex-col w-[460px] shrink-0 min-h-0 border-r border-[#3a3a40]">
			<h3 class="px-2.5 pt-2.5 pb-1.5 text-[11px] font-semibold text-neutral-400 whitespace-nowrap">① {$t("device.title")} · {devices[selectedDevice].name}</h3>
			{#each Object.entries(devices) as [id, device]}
				{#if device && selectedProfiles[id]}
					<DeviceView bind:device bind:profile={selectedProfiles[id]} bind:selectedDevice />
				{/if}
			{/each}
			<PropertyInspectorView bind:device={devices[selectedDevice]} bind:profile={selectedProfiles[selectedDevice]} />
		</section>

		<section class="flex flex-col w-[148px] shrink-0 min-h-0 bg-[#212124] border-r border-[#3a3a40]">
			{#key selectedDevice}
				<ProfileManager bind:device={devices[selectedDevice]} bind:profile={selectedProfiles[selectedDevice]} bind:this={$profileManager} />
			{/key}
			<!-- svelte-ignore a11y-no-static-element-interactions -->
			<div class="split" on:mousedown={dragSplit} title={$t("packs.drag_hint")}></div>
			<PluginManager />
			<div class="p-1.5 border-t border-[#3a3a40]"><SettingsView /></div>
		</section>

		<ActionList />
	{:else}
		<NoDevicesDetected />
	{/if}
</div>

<style>
	.split {
		position: relative;
		flex: none;
		height: 9px;
		margin-top: 4px;
		cursor: row-resize;
	}
	.split::before {
		content: "";
		position: absolute;
		left: 0;
		right: 0;
		top: 4px;
		border-top: 1px solid #3a3a40;
	}
	.split::after {
		content: "";
		position: absolute;
		left: 50%;
		top: 2px;
		width: 28px;
		height: 5px;
		margin-left: -14px;
		background: #3f3f48;
		border-radius: 3px;
	}
	.split:hover::after {
		background: #3b82f6;
	}
</style>
