<script lang="ts">
	import type { Action } from "$lib/Action";

	import { t } from "$lib/i18n";
	import { packs, reloadPacks, selectedPack } from "$lib/packs";
	import { getWebserverUrl } from "$lib/ports";
	import { copiedItem, inspectedInstance, placeAction } from "$lib/propertyInspector";
	import { localisations } from "$lib/settings";

	import { invoke } from "@tauri-apps/api/core";
	import { onMount } from "svelte";

	// Plugins start asynchronously, so their actions may appear shortly after launch.
	onMount(() => {
		searchInput?.focus();
		reloadPacks();
		const timers = [1500, 4000].map((ms) => setTimeout(reloadPacks, ms));
		return () => timers.forEach(clearTimeout);
	});

	// Actions the user chose to hide (AI-generated but unused). Stored in <config dir>/hidden_actions.json.
	const keyOf = (a: Action) => a.plugin + "|" + a.uuid;
	let hidden: string[] = [];
	const saveHidden = () => {
		hidden = hidden;
		invoke("set_hidden_actions", { hidden }).catch(() => {});
	};
	invoke<string[] | null>("get_hidden_actions").then((saved) => {
		if (saved) return (hidden = saved);
		// First run: migrate from the earlier localStorage copy.
		try {
			hidden = JSON.parse(localStorage.getItem("m18deck.hiddenActions") ?? "[]");
			if (hidden.length) saveHidden();
		} catch {}
	});
	let showHidden = false;
	let menu: { x: number; y: number; action: Action; isHidden: boolean } | null = null;
	function openMenu(event: MouseEvent, action: Action, isHidden: boolean) {
		event.preventDefault();
		menu = { x: Math.min(event.clientX, window.innerWidth - 110), y: Math.min(event.clientY, window.innerHeight - 40), action, isHidden };
	}
	function toggleHidden() {
		if (!menu) return;
		const key = keyOf(menu.action);
		if (menu.isHidden) {
			const keys = selected.has(key) ? [...selected] : [key];
			hidden = hidden.filter((k) => !keys.includes(k));
			selected = new Set();
		} else if (!hidden.includes(key)) hidden = [...hidden, key];
		saveHidden();
		menu = null;
	}

	// Multi-select inside the hidden bar (Cmd/Ctrl-click toggles, plain click selects one).
	let selected = new Set<string>();
	$: selected = new Set([...selected].filter((k) => hidden.includes(k)));
	function selectHidden(event: MouseEvent, action: Action) {
		const key = keyOf(action);
		const next = new Set(event.metaKey || event.ctrlKey ? selected : []);
		if (next.has(key)) next.delete(key);
		else next.add(key);
		selected = next;
	}
	function unhideSelected() {
		hidden = hidden.filter((k) => !selected.has(k));
		selected = new Set();
		saveHidden();
	}
	let dropOver = false;
	function dropToHide(event: DragEvent) {
		dropOver = false;
		const raw = event.dataTransfer?.getData("action");
		if (!raw) return;
		const key = keyOf(JSON.parse(raw) as Action);
		if (!hidden.includes(key)) {
			hidden = [...hidden, key];
			saveHidden();
		}
	}

	const actionName = (a: Action) => (($localisations?.[a.plugin]?.[a.uuid]?.Name ?? a.name) as string);

	let query = "";
	let searchInput: HTMLInputElement;
	$: lower = query.toLowerCase().trim();
	$: pack = $packs.find((p) => p.id == $selectedPack);
	$: all = lower
		? $packs.flatMap((p) => p.actions.filter((a) => actionName(a).toLowerCase().includes(lower) || p.name.toLowerCase().includes(lower)))
		: (pack?.actions ?? []);
	$: list = all.filter((a) => !hidden.includes(keyOf(a)));
	$: hiddenList = all.filter((a) => hidden.includes(keyOf(a)));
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
				on:contextmenu={(e) => openMenu(e, action, false)}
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
	<!-- svelte-ignore a11y-no-static-element-interactions -->
	<div
		class="border-t border-[#3a3a40] {dropOver ? 'bg-[#14233a]' : ''}"
		on:dragenter|preventDefault={() => ((dropOver = true), (showHidden = true))}
		on:dragover|preventDefault={() => (dropOver = true)}
		on:dragleave={(e) => e.currentTarget == e.target && (dropOver = false)}
		on:drop|preventDefault={dropToHide}
	>
		<div class="flex items-center gap-1.5 px-3 py-1.5">
			<button class="flex-1 text-left text-[11px] text-neutral-400 hover:text-neutral-200" on:click={() => (showHidden = !showHidden)}>
				{showHidden ? "▾" : "▸"} {$t("action_list.hidden", { n: hiddenList.length })}
				{#if !hiddenList.length}<span class="text-neutral-600">· {$t("action_list.hidden_drop")}</span>{/if}
			</button>
			{#if showHidden && hiddenList.length}
				<button class="hbtn" on:click={() => (selected = new Set(hiddenList.map(keyOf)))}>{$t("action_list.select_all")}</button>
				<button class="hbtn" disabled={!selected.size} on:click={unhideSelected}>{$t("action_list.unhide_selected", { n: selected.size })}</button>
			{/if}
		</div>
		{#if showHidden}
			<div class="min-h-[40px] max-h-[180px] overflow-auto px-2.5 pb-2 grid gap-2 content-start" style="grid-template-columns: repeat(auto-fill, 72px)">
				{#each hiddenList as action (action.plugin + action.uuid)}
					<div
						class="act opacity-60"
						class:sel={selected.has(keyOf(action))}
						role="button"
						tabindex="0"
						title={$t("action_list.unhide_hint")}
						on:click={(e) => selectHidden(e, action)}
						on:keydown={() => {}}
						on:contextmenu={(e) => openMenu(e, action, true)}
					>
						<img src={getWebserverUrl(action.icon)} alt="" class="w-7 h-7 pointer-events-none" />
						<span class="nm">{actionName(action)}</span>
					</div>
				{/each}
			</div>
		{/if}
	</div>
	<div class="px-3 py-2 text-[11px] text-neutral-400 border-t border-[#3a3a40]">{$t("action_list.place_hint")}</div>
</section>

<svelte:window on:click={() => (menu = null)} on:contextmenu|capture={(e) => !(e.target instanceof Element && e.target.closest(".act")) && (menu = null)} on:keydown={(e) => e.key == "Escape" && (menu = null)} />
{#if menu}
	<div class="fixed z-50 min-w-[100px] py-1 bg-[#2a2a2f] border border-[#4b4b55] rounded-lg shadow-lg text-[12px]" style="left:{menu.x}px;top:{menu.y}px">
		<button class="w-full px-3 py-1.5 text-left text-neutral-200 hover:bg-[#3b82f6]" on:click|stopPropagation={toggleHidden}>
			{menu.isHidden ? $t("action_list.unhide") : $t("action_list.hide")}
		</button>
	</div>
{/if}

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
	.act.sel {
		border-color: #3b82f6;
		background: #1c2a44;
	}
	.hbtn {
		padding: 1px 8px;
		font-size: 11px;
		color: #d4d4d8;
		background: #2a2a2f;
		border: 1px solid #4b4b55;
		border-radius: 6px;
	}
	.hbtn:disabled {
		opacity: 0.4;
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
