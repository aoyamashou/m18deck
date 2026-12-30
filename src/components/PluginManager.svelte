<script lang="ts">
	import ArrowClockwise from "phosphor-svelte/lib/ArrowClockwise";
	import FileArrowUp from "phosphor-svelte/lib/FileArrowUp";
	import Gear from "phosphor-svelte/lib/Gear";
	import Trash from "phosphor-svelte/lib/Trash";
	import WarningCircle from "phosphor-svelte/lib/WarningCircle";
	import ListedPlugin from "./ListedPlugin.svelte";
	import Popup from "./Popup.svelte";

	import { t } from "$lib/i18n";
	import { getWebserverUrl } from "$lib/ports";
	import { localisations, settings } from "$lib/settings";
	import { actionList, deviceSelector } from "$lib/singletons";

	import { invoke } from "@tauri-apps/api/core";
	import { ask, message, open } from "@tauri-apps/plugin-dialog";

	let showPopup: boolean;
	let installed: any[] = [];
	const refresh = async () => (installed = await invoke("list_plugins"));
	refresh();

	// Only poll while the popup is open.
	setInterval(() => {
		if (showPopup) refresh();
	}, 2e3);

	async function installPluginFile() {
		const path = await open({ multiple: false, directory: false });
		if (!path) return;
		const name = path.split(/[\/\\]/).at(-1) ?? path;
		try {
			await invoke("install_plugin", { url: null, file: path, fallback_id: null });
			message($t("plugin_manager.install.success", { name }), {
				title: $t("plugin_manager.install.success.title", { name }),
				buttons: { ok: $t("dialog.ok") },
			});
			$actionList?.reload();
			await refresh();
		} catch (error: any) {
			message(error, { title: $t("plugin_manager.install.error", { name }), buttons: { ok: $t("dialog.ok") } });
		}
	}

	async function removePlugin(plugin: any) {
		if (
			!(await ask($t("plugin_manager.remove.prompt", { name: plugin.name }), {
				title: $t("plugin_manager.remove.title", { name: plugin.name }),
				okLabel: $t("dialog.yes"),
				cancelLabel: $t("dialog.no"),
			}))
		)
			return;
		try {
			await invoke("remove_plugin", { id: plugin.id });
			$actionList?.reload();
			$deviceSelector?.reloadProfiles();
			await refresh();
		} catch (error: any) {
			message(error, { title: $t("plugin_manager.remove.error", { name: plugin.name }), buttons: { ok: $t("dialog.ok") } });
		}
	}
</script>

<button
	class="px-3 py-1 text-sm text-neutral-300 bg-neutral-700 hover:bg-neutral-600 transition-colors border border-neutral-600 rounded-lg"
	on:click={() => (showPopup = true)}
>
	{$t("plugin_manager.button")}
</button>

<svelte:window on:keydown={(event) => event.key == "Escape" && (showPopup = false)} />

<Popup show={showPopup} label={$t("plugin_manager.title")}>
	<svelte:fragment slot="header">
		<button class="mr-2 my-1 float-right text-xl text-neutral-300" on:click={() => (showPopup = false)} aria-label={$t("settings.close")}>✕</button>
		<h2 class="m-2 font-semibold text-xl text-neutral-300">{$t("plugin_manager.title")}</h2>
	</svelte:fragment>

	<div class="flex flex-row justify-between items-center mx-2 mt-4 mb-2">
		<h2 class="text-lg text-neutral-400">{$t("plugin_manager.installed")}</h2>
		<button
			class="flex flex-row items-center px-2 py-1 text-sm text-neutral-300 bg-neutral-700 hover:bg-neutral-600 transition-colors border border-neutral-600 rounded-lg"
			on:click={installPluginFile}
		>
			<FileArrowUp />
			<span class="ml-1">{$t("plugin_manager.install_from_file")}</span>
		</button>
	</div>

	<div class="grid grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
		{#each [...installed].sort((a, b) => a.id.localeCompare(b.id)) as plugin}
			<ListedPlugin
				icon={getWebserverUrl(plugin.icon)}
				name={$localisations?.[plugin.id]?.Name ?? plugin.name}
				subtitle={plugin.version}
				disconnected={!plugin.registered}
				action={() => {
					if ($settings?.developer) invoke("reload_plugin", { id: plugin.id });
					else removePlugin(plugin);
				}}
				actionLabel={$settings?.developer ? $t("plugin_manager.reload") : $t("plugin_manager.remove")}
				secondaryAction={!plugin.registered
					? () => invoke("open_log_directory")
					: plugin.has_settings_interface
						? () => invoke("show_settings_interface", { plugin: plugin.id })
						: undefined}
				secondaryActionLabel={!plugin.registered ? $t("plugin_manager.view_logs") : $t("plugin_manager.plugin_settings")}
			>
				<svelte:fragment slot="secondary">
					{#if !plugin.registered}
						<WarningCircle size="24" class="text-yellow-500" />
					{:else if plugin.has_settings_interface}
						<Gear size="24" class="text-green-600" />
					{/if}
				</svelte:fragment>

				{#if $settings?.developer}
					<ArrowClockwise size="24" class="mt-2 text-neutral-400" />
				{:else if !plugin.builtin}
					<Trash size="24" class="mt-2 text-neutral-400" />
				{/if}
			</ListedPlugin>
		{/each}
	</div>
</Popup>
