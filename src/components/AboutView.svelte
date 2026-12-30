<script lang="ts">
	import Popup from "./Popup.svelte";

	import { t } from "$lib/i18n";
	import { PRODUCT_NAME } from "$lib/singletons";

	import { getVersion } from "@tauri-apps/api/app";
	import { invoke } from "@tauri-apps/api/core";
	import { check, type Update } from "@tauri-apps/plugin-updater";

	export let show = false;

	const REPO_URL = "https://github.com/aoyamashou/m18deck";
	const CREDITS: [string, string, string][] = [
		["OpenDeck", "https://github.com/nekename/OpenDeck", "GPL-3.0"],
		["opendeck-m18", "https://github.com/ibanks42/opendeck-m18", "GPL-3.0"],
		["Tinycast", "https://github.com/abue-ammar/tinycast", "GPL-3.0"],
	];

	let version = "";
	getVersion().then((v) => (version = v));

	type State = "idle" | "checking" | "latest" | "available" | "downloading" | "error";
	let state: State = "idle";
	let update: Update | null = null;
	let detail = "";

	async function checkForUpdate() {
		state = "checking";
		try {
			update = await check();
			state = update ? "available" : "latest";
		} catch (error) {
			detail = String(error);
			state = "error";
		}
	}

	async function install() {
		if (!update) return;
		state = "downloading";
		try {
			await update.downloadAndInstall();
			await invoke("restart");
		} catch (error) {
			detail = String(error);
			state = "error";
		}
	}
</script>

<Popup {show} label={$t("about.title")}>
	<div class="flex flex-col items-center mt-4 space-y-1">
		<img src="/about-icon.png" alt="" class="w-16 h-16" />
		<h2 class="text-lg font-semibold text-neutral-200">{PRODUCT_NAME}</h2>
		<span class="text-sm text-neutral-400">{$t("about.version")} {version} · Build {__BUILD__}</span>
		<span class="text-xs text-neutral-500">{$t("about.tagline")}</span>
	</div>

	<div class="flex flex-col items-center mt-4 space-y-2 text-sm">
		{#if state == "available" && update}
			<span class="text-neutral-300">{$t("about.update.available", { version: update.version })}</span>
			<button class="px-3 py-1 text-neutral-200 bg-blue-700 hover:bg-blue-600 rounded-lg" on:click={install}>{$t("about.update.install")}</button>
		{:else}
			<button
				class="px-3 py-1 text-neutral-300 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg disabled:opacity-50"
				disabled={state == "checking" || state == "downloading"}
				on:click={checkForUpdate}
			>
				{state == "checking" ? $t("about.update.checking") : state == "downloading" ? $t("about.update.downloading") : $t("about.update.check")}
			</button>
			{#if state == "latest"}<span class="text-green-400">{$t("about.update.latest")}</span>{/if}
			{#if state == "error"}<span class="text-xs text-red-400 max-w-[28rem] break-words">{$t("about.update.error")} {detail}</span>{/if}
		{/if}
	</div>

	<div class="mt-5 mx-auto max-w-sm text-xs text-neutral-400 space-y-1">
		<p>{$t("about.license")}</p>
		<p>{$t("about.credits")}</p>
		<ul class="list-disc ml-5">
			{#each CREDITS as [name, url, license]}
				<li><button class="text-blue-400 hover:underline" on:click={() => invoke("open_url", { url })}>{name}</button> ({license})</li>
			{/each}
		</ul>
		<p>
			<button class="text-blue-400 hover:underline" on:click={() => invoke("open_url", { url: REPO_URL })}>{$t("about.source")}</button>
		</p>
	</div>

	<div class="mt-5 text-center">
		<button class="px-3 py-1 text-sm text-neutral-300 bg-neutral-700 hover:bg-neutral-600 border border-neutral-600 rounded-lg" on:click={() => (show = false)}>
			{$t("about.close")}
		</button>
	</div>
</Popup>
