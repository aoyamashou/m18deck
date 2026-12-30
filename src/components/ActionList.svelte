<script lang="ts">
	import type { Action } from "$lib/Action";

	import { t } from "$lib/i18n";
	import { packs, reloadPacks, selectedPack } from "$lib/packs";
	import { getWebserverUrl } from "$lib/ports";
	import { copiedItem, inspectedInstance, placeAction } from "$lib/propertyInspector";
	import { localisations } from "$lib/settings";

	import { onMount } from "svelte";

	// Plugins start asynchronously, so their actions may appear shortly after launch.
	onMount(() => {
		searchInput?.focus();
		reloadPacks();
		const timers = [1500, 4000].map((ms) => setTimeout(reloadPacks, ms));
		return () => timers.forEach(clearTimeout);
	});

	const actionName = (a: Action) => (($localisations?.[a.plugin]?.[a.uuid]?.Name ?? a.name) as string);

	let query = "";
	let searchInput: HTMLInputElement;
	$: lower = query.toLowerCase().trim();
	$: pack = $packs.find((p) => p.id == $selectedPack);
	$: list = lower
		? $packs.flatMap((p) => p.actions.filter((a) => actionName(a).toLowerCase().includes(lower) || p.name.toLowerCase().includes(lower)))
		: (pack?.actions ?? []);
	$: title = lower ? $t("action_list.search_result", { n: list.length }) : `${pack?.name ?? ""} · ${$t("action_list.count", { n: list.length })}`;

	// Place an action into the selected empty key.
	async function place(action: Action) {
		const target = $inspectedInstance;
		if (!target || typeof target == "string" || !$placeAction) return;
		await $placeAction(target, action);
	}
</script>

<section class="flex flex-col flex-1 min-w-0">
	<h3 class="px-2.5 pt-2.5 pb-1.5 text-[11px] font-semibold text-neutral-400 whitespace-nowrap overflow-hidden text-ellipsis">④ {title}</h3>
	<input
		bind:this={searchInput}
		bind:value={query}
		on:keydown={(e) => e.key == "Enter" && list[0] && place(list[0])}
		class="mx-2.5 mt-1 mb-2 px-2.5 py-1.5 text-[13px] text-neutral-300 bg-[#18181b] border border-[#3a3a40] rounded-lg"
		placeholder={$t("action_list.search_placeholder")}
		type="search"
		spellcheck="false"
	/>
	<div class="flex-1 min-h-0 overflow-auto px-2.5 pb-2.5 grid gap-2 content-start" style="grid-template-columns: repeat(auto-fill, 72px)">
		{#each list as action (action.plugin + action.uuid)}
			<div
				class="act"
				draggable="true"
				title={$localisations?.[action.plugin]?.[action.uuid]?.Tooltip ?? action.tooltip}
				role="button"
				tabindex="0"
				on:dragstart={(event) => {
					if (!event.dataTransfer) return;
					event.dataTransfer.effectAllowed = "copy";
					event.dataTransfer.setData("action", JSON.stringify(action));
				}}
				on:dblclick={() => place(action)}
				on:keydown={(event) => {
					if (event.key == "Enter") place(action);
					else if ((event.ctrlKey || event.metaKey) && event.key == "c") copiedItem.set({ type: "action", action });
				}}
			>
				<img src={getWebserverUrl(action.icon)} alt="" class="w-7 h-7 pointer-events-none" />
				<span class="nm">{actionName(action)}</span>
			</div>
		{/each}
	</div>
	<div class="px-3 py-2 text-[11px] text-neutral-400 border-t border-[#3a3a40]">{$t("action_list.place_hint")}</div>
</section>

<style>
	.act {
		width: 72px;
		min-height: 72px;
		padding: 4px;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 2px;
		overflow: hidden;
		background: #000;
		border: 1px solid #4b4b55;
		border-radius: 12px;
		cursor: grab;
	}
	.act:hover,
	.act:focus-visible {
		background: #14181f;
		border-color: #3b82f6;
		outline: none;
	}
	.nm {
		max-width: 100%;
		overflow-wrap: anywhere;
		text-align: center;
		line-height: 1.2;
		font-size: 10px;
		color: #d4d4d8;
	}
</style>
