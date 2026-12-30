<script lang="ts">
	import Popup from "./Popup.svelte";

	import { t } from "$lib/i18n";
	import { packs, reloadPacks, selectedPack } from "$lib/packs";
	import { getWebserverUrl } from "$lib/ports";
	import { localisations } from "$lib/settings";
	import { deviceSelector } from "$lib/singletons";

	import { invoke } from "@tauri-apps/api/core";
	import { message } from "@tauri-apps/plugin-dialog";

	// Page with the plugin-pack authoring guide for AI agents.
	const AUTHOR_GUIDE_URL = "https://github.com/aoyamashou/m18deck/blob/main/docs/PLUGIN-AUTHORING.md";

	let showManager = false;
	const packName = (p: { id: string; name: string }) => ($localisations?.[p.id]?.Name ?? p.name) as string;

	let reloadLabel = "";
	async function reload() {
		try {
			const started: string[] = await invoke("reload_plugin_packs");
			await reloadPacks();
			reloadLabel = $t("packs.reloaded", { n: started.length });
		} catch (error) {
			reloadLabel = String(error);
		}
		setTimeout(() => (reloadLabel = ""), 2500);
	}

	let armed: string | null = null;
	async function remove(id: string) {
		if (armed != id) return (armed = id);
		armed = null;
		try {
			await invoke("remove_plugin", { id });
			$deviceSelector?.reloadProfiles();
			await reloadPacks();
		} catch (error) {
			message(String(error), { title: $t("plugin_manager.remove.error", { name: id }), buttons: { ok: $t("dialog.ok") } });
		}
	}

	// Keep the list fresh while the dialog is open (plugins register shortly after they start).
	$: if (showManager) reloadPacks();
</script>

<svelte:window on:keydown={(event) => event.key == "Escape" && (showManager = false)} />

<div class="flex items-center justify-between pl-2.5 pr-2 pt-1.5 pb-1 text-[11px] font-semibold text-neutral-400 whitespace-nowrap">
	<span>③ {$t("packs.title")}</span>
	<button class="gear" on:click={() => (showManager = true)} title={$t("packs.manage")} aria-label={$t("packs.manage")}>📦</button>
</div>
<div class="flex-1 min-h-0 overflow-y-auto pb-2" role="listbox" aria-label={$t("packs.title")}>
	{#each $packs.filter((p) => p.actions.length) as pack (pack.id)}
		<button class="it" class:on={$selectedPack == pack.id} role="option" aria-selected={$selectedPack == pack.id} on:click={() => ($selectedPack = pack.id)}>
			<img class="bd" src={getWebserverUrl(pack.icon)} alt="" />
			<span class="tx"><span class="tt">{packName(pack)}</span><span class="sb">{$t("packs.count", { n: pack.actions.length })}</span></span>
		</button>
	{/each}
</div>

<Popup show={showManager} label={$t("packs.manage")}>
	<div class="p-1">
		<div class="flex items-start justify-between">
			<h2 class="text-[15px] font-semibold text-neutral-200">{$t("packs.manage")}</h2>
			<button class="text-xl text-neutral-300" on:click={() => (showManager = false)} aria-label={$t("settings.close")}>✕</button>
		</div>
		<p class="mt-1 mb-3 text-xs text-neutral-400">{$t("packs.manage.hint")}</p>
		{#each $packs as pack (pack.id)}
			<div class="flex items-center gap-2.5 my-2">
				<img class="w-[30px] h-[30px] rounded-lg bg-[#2f2f36] p-0.5" src={getWebserverUrl(pack.icon)} alt="" />
				<div class="grow min-w-0 text-neutral-300 truncate">
					{packName(pack)}
					<span class="text-[11px] text-neutral-400">· {$t("packs.actions", { n: pack.actions.length })}{pack.registered ? "" : ` · ⚠ ${$t("packs.not_running")}`}</span>
				</div>
				{#if !pack.builtin}
					<button class="btn text-red-400 w-24 whitespace-nowrap" class:armed={armed == pack.id} on:click={() => remove(pack.id)} on:blur={() => armed == pack.id && (armed = null)}>
						{armed == pack.id ? $t("profile.confirm_delete") : $t("plugin_manager.remove")}
					</button>
				{/if}
			</div>
		{/each}
		<div class="flex items-center justify-between gap-2 mt-4 pt-3 border-t border-[#3a3a40]">
			<button class="btn border-[#4a5a86]" on:click={() => invoke("open_url", { url: AUTHOR_GUIDE_URL })}>✨ {$t("packs.ai_author")} ↗</button>
			<button class="btn" on:click={() => invoke("open_config_directory")}>{$t("packs.open_dir")}</button>
			<button class="btn min-w-28" on:click={reload}>{reloadLabel ? `✓ ${reloadLabel}` : `🔄 ${$t("packs.reload")}`}</button>
			<button class="btn primary" on:click={() => (showManager = false)}>{$t("packs.done")}</button>
		</div>
	</div>
</Popup>

<style>
	.gear {
		padding: 1px 5px;
		font-size: 13px;
		color: #d4d4d8;
		background: #2b2b30;
		border: 1px solid #3a3a40;
		border-radius: 6px;
	}
	.gear:hover {
		background: #3a3a42;
	}
	.it {
		display: flex;
		align-items: center;
		gap: 7px;
		width: calc(100% - 12px);
		height: 40px;
		margin: 3px 6px;
		padding: 5px 6px;
		text-align: left;
		color: #8b8b94;
		border: 1px solid transparent;
		border-left: 3px solid transparent;
		border-radius: 9px;
	}
	.it:hover {
		background: #2d2d32;
	}
	.it.on {
		color: #fff;
		background: #242c3d;
		border-color: #33415f;
		border-left-color: #3b82f6;
	}
	.bd {
		flex: none;
		width: 26px;
		height: 26px;
		padding: 2px;
		background: #2f2f36;
		border-radius: 7px;
	}
	.tx {
		min-width: 0;
		display: flex;
		flex-direction: column;
		line-height: 1.25;
	}
	.tt,
	.sb {
		overflow: hidden;
		white-space: nowrap;
		text-overflow: ellipsis;
	}
	.tt {
		font-size: 12px;
	}
	.sb {
		font-size: 9.5px;
		color: #6f6f78;
	}
	.it.on .sb {
		color: #8fa3c8;
	}
	.btn {
		padding: 6px 10px;
		font-size: 12px;
		color: #d4d4d8;
		background: #2b2b30;
		border: 1px solid #3a3a40;
		border-radius: 6px;
	}
	.btn.armed {
		color: #fff;
		background: #7f1d1d;
	}
	.btn.primary {
		color: #fff;
		background: #3b82f6;
		border-color: #3b82f6;
		width: 80px;
	}
</style>
