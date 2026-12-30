<script lang="ts">
	import type { Action } from "$lib/Action";

	import MagnifyingGlass from "phosphor-svelte/lib/MagnifyingGlass";

	import { t } from "$lib/i18n";
	import { getWebserverUrl } from "$lib/ports";
	import { copiedItem, inspectedInstance, placeAction } from "$lib/propertyInspector";
	import { localisations } from "$lib/settings";
	import { PRODUCT_NAME } from "$lib/singletons";

	import { invoke } from "@tauri-apps/api/core";
	import { onMount } from "svelte";

	let categories: { [name: string]: { icon?: string; actions: Action[] } } = {};
	let plugins: any[] = [];
	export async function reload() {
		categories = await invoke("get_categories");
		plugins = await invoke("list_plugins");
	}
	reload();

	// Recently used actions (most recent first), kept across restarts.
	const RECENT_KEY = "m18deck.recentActions";
	const RECENT_MAX = 6;
	type ActionRef = { plugin: string; uuid: string };
	let recent: ActionRef[] = [];
	try {
		recent = JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
	} catch {}
	function recordRecent(action: Action) {
		recent = [{ plugin: action.plugin, uuid: action.uuid }, ...recent.filter((r) => r.uuid != action.uuid || r.plugin != action.plugin)].slice(0, RECENT_MAX);
		localStorage.setItem(RECENT_KEY, JSON.stringify(recent));
	}

	// Place an action into the selected empty key.
	async function place(action: Action) {
		const target = $inspectedInstance;
		if (!target || typeof target == "string" || !$placeAction) return;
		recordRecent(action);
		await $placeAction(target, action);
	}

	let query: string = "";
	let searchInput: HTMLInputElement;
	onMount(() => searchInput?.focus());

	type Section = { name: string; icon?: string; actions: Action[]; recent: boolean };
	let sections: Section[] = [];
	$: {
		let lowerCaseQuery = query.toLowerCase().trim();
		const filtered: Section[] = Object.entries(categories)
			.sort((a, b) => (a[0] == PRODUCT_NAME ? -1 : b[0] == PRODUCT_NAME ? 1 : a[0].localeCompare(b[0])))
			.map(([name, { icon, actions }]) => {
				if (!name.toLowerCase().includes(lowerCaseQuery)) {
					actions = actions.filter((action) =>
						(($localisations?.[action.plugin]?.[action.uuid]?.Name ?? action.name) as string).toLowerCase().includes(lowerCaseQuery),
					);
				}
				return { name, icon, actions, recent: false };
			})
			.filter(({ actions }) => actions.length > 0);
		const all = Object.values(categories).flatMap((c) => c.actions);
		const recentActions = recent.map((r) => all.find((a) => a.plugin == r.plugin && a.uuid == r.uuid)).filter((a): a is Action => !!a);
		sections = !lowerCaseQuery && recentActions.length ? [{ name: $t("action_list.recent"), actions: recentActions, recent: true }, ...filtered] : filtered;
	}

	function handleSearchKeydown(event: KeyboardEvent) {
		if (event.key == "Enter") {
			const first = sections.find((s) => !s.recent)?.actions[0];
			if (first) place(first);
		}
	}

	function handleListKeydown(event: KeyboardEvent) {
		if (!["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
		const list = event.currentTarget as HTMLElement;
		const items = Array.from(list.querySelectorAll("[role='option']"));
		const currentIndex = items.indexOf(event.target as Element);
		if (currentIndex == -1) return;

		event.preventDefault();

		let newIndex = currentIndex;
		switch (event.key) {
			case "ArrowDown":
				newIndex = Math.min(currentIndex + 1, items.length - 1);
				break;
			case "ArrowUp":
				newIndex = Math.max(currentIndex - 1, 0);
				break;
			case "Home":
				newIndex = 0;
				break;
			case "End":
				newIndex = items.length - 1;
				break;
		}

		if (newIndex == currentIndex) return;
		(items[currentIndex] as HTMLElement).tabIndex = -1;
		(items[newIndex] as HTMLElement).tabIndex = 0;
		(items[newIndex] as HTMLElement).focus();
	}

	function handleListFocusin(event: FocusEvent) {
		const list = event.currentTarget as HTMLElement;
		const items = Array.from(list.querySelectorAll("[role='option']"));
		const index = items.indexOf(event.target as Element);
		if (index == -1) return;
		for (let i = 0; i < items.length; i++) {
			(items[i] as HTMLElement).tabIndex = i == index ? 0 : -1;
		}
	}
</script>

<div class="flex flex-col w-[18rem] h-full bg-neutral-900 border-l border-neutral-700">
	<div class="flex flex-row items-center m-2 bg-neutral-700 border border-neutral-600 rounded-lg">
		<MagnifyingGlass size="13" class="ml-2 mr-1 text-neutral-300" />
		<input
			bind:this={searchInput}
			bind:value={query}
			on:keydown={handleSearchKeydown}
			class="w-full p-1 text-sm text-neutral-300"
			placeholder={$t("action_list.search_placeholder")}
			type="search"
			spellcheck="false"
		/>
	</div>

	<span id="action-list-hint" class="sr-only">{$t("action_list.hint")}</span>
	<span class="mx-3 mb-1 text-xs text-neutral-500">{$t("action_list.place_hint")}</span>
	<div class="grow overflow-auto select-none divide-y divide-neutral-800!">
		{#each sections as { name, icon, actions, recent: isRecent }}
			<details open={isRecent || query.trim() != ""}>
				<summary class="pl-4 py-3 text-lg font-semibold text-neutral-300 hover:bg-neutral-800 transition-colors cursor-pointer">
					{#if !isRecent && (icon || (actions[0] && plugins.find((x) => x.id == actions[0].plugin) && categories[name].actions.every((x) => x.plugin == actions[0].plugin)))}
						<img
							src={icon
								? !icon.startsWith("opendeck/")
									? getWebserverUrl(icon)
									: icon.replace("opendeck", "")
								: getWebserverUrl(plugins.find((x) => x.id == actions[0].plugin).icon)}
							alt={name}
							class="w-5 h-5 rounded-xs ml-1 -mt-1 inline"
						/>
					{/if}
					<span class="ml-1">{name}</span>
				</summary>
				<div role="listbox" aria-label={name} aria-describedby="action-list-hint" tabindex="-1" on:keydown={handleListKeydown} on:focusin={handleListFocusin}>
					{#each actions as action, i}
						<div
							class="flex flex-row items-center p-2 pl-6 bg-neutral-950 hover:bg-neutral-900 transition-colors border-t border-neutral-800 cursor-grab active:cursor-grabbing"
							draggable="true"
							title={$localisations?.[action.plugin]?.[action.uuid]?.Tooltip ?? action.tooltip}
							role="option"
							aria-selected="false"
							tabindex={i == 0 ? 0 : -1}
							aria-label={$localisations?.[action.plugin]?.[action.uuid]?.Name ?? action.name}
							on:dragstart={(event) => {
								if (!event.dataTransfer) return;
								event.dataTransfer.effectAllowed = "copy";
								event.dataTransfer.setData("action", JSON.stringify(action));
								recordRecent(action);
							}}
							on:dblclick={() => place(action)}
							on:keydown={(event) => {
								if ((event.ctrlKey || event.metaKey) && event.key == "c") {
									copiedItem.set({ type: "action", action });
								}
							}}
						>
							<img
								src={!action.icon.startsWith("opendeck/") ? getWebserverUrl(action.icon) : action.icon.replace("opendeck", "")}
								alt=""
								class="m-0.5 mr-3 w-11 h-11 rounded-lg border border-neutral-700 pointer-events-none"
							/>
							<span class="text-neutral-400">{$localisations?.[action.plugin]?.[action.uuid]?.Name ?? action.name}</span>
						</div>
					{/each}
				</div>
			</details>
		{/each}
	</div>
</div>
