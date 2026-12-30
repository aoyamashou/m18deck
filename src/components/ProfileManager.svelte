<script lang="ts">
	import type { DeviceInfo } from "$lib/DeviceInfo";
	import type { Profile } from "$lib/Profile";

	import Popup from "./Popup.svelte";

	import { t } from "$lib/i18n";
	import { inspectedInstance } from "$lib/propertyInspector";

	import { invoke } from "@tauri-apps/api/core";
	import { listen } from "@tauri-apps/api/event";
	import { message } from "@tauri-apps/plugin-dialog";
	import { onDestroy } from "svelte";

	export let device: DeviceInfo;
	export let profile: Profile;

	const DEFAULT_APP = "opendeck_default";

	let ids: string[] = [];
	async function loadProfiles() {
		const got = (await invoke("get_profiles", { device: device.id })) as string[];
		// The backend also lists .bak/.temp leftovers, so the same profile can appear more than once.
		ids = [...new Set(got)].sort();
		profile = await invoke("get_selected_profile", { device: device.id });
	}
	loadProfiles();

	let switchSeq = 0;
	export async function setProfile(id: string) {
		if (!device || !id) return;
		const seq = ++switchSeq;
		await invoke("set_selected_profile", { device: device.id, id });
		const selected: Profile = await invoke("get_selected_profile", { device: device.id });
		if (seq != switchSeq) return;
		profile = selected;
		if (!ids.includes(id)) ids = [...ids, id].sort();
		$inspectedInstance = null;
	}

	listen("rerender_images", async () => {
		try {
			profile = await invoke("get_selected_profile", { device: device.id });
		} catch {}
	});

	// ---- App bindings: appName -> { deviceId -> profileId } ----
	let applications: string[] = [];
	let applicationProfiles: { [appName: string]: { [device: string]: string } } = {};
	(async () => {
		applications = await invoke("get_applications");
		applicationProfiles = await invoke("get_application_profiles");
	})();
	listen("applications", ({ payload }: { payload: string[] }) => (applications = payload));

	const boundApp = (id: string, map = applicationProfiles) => Object.entries(map).find(([, devices]) => devices[device.id] == id)?.[0] ?? "";
	// Re-evaluated whenever the bindings change.
	$: subtitles = Object.fromEntries(
		ids.map((id) => {
			const app = boundApp(id, applicationProfiles);
			return [id, app == "" ? $t("profile.unbound") : app == DEFAULT_APP ? $t("profile.default_binding") : `→ ${app}`];
		}),
	);

	function bind(id: string, app: string) {
		const next = structuredClone(applicationProfiles);
		for (const devices of Object.values(next)) if (devices[device.id] == id) delete devices[device.id];
		if (app) (next[app] ||= {})[device.id] = id;
		applicationProfiles = Object.fromEntries(Object.entries(next).filter(([, devices]) => Object.keys(devices).length > 0));
		invoke("set_application_profiles", { value: applicationProfiles });
	}

	// ---- Manager dialog ----
	let showManager = false;
	$: invoke("set_application_manager_open", { open: showManager });
	// Refresh the running-apps list each time the dialog opens.
	$: if (showManager) invoke("get_applications").then((list) => (applications = list as string[]));
	onDestroy(() => invoke("set_application_manager_open", { open: false }));

	// Options for the app selector: running apps plus whatever is already bound.
	$: appOptions = [...new Set([...applications, ...Object.keys(applicationProfiles)])].filter((a) => a != DEFAULT_APP).sort((a, b) => a.localeCompare(b));

	let renameValues: { [id: string]: string } = {};
	$: if (showManager) for (const id of ids) renameValues[id] ??= id;

	const fail = (error: any, title: string) => message(String(error), { title, buttons: { ok: $t("dialog.ok") } });

	async function rename(oldId: string) {
		const newId = (renameValues[oldId] ?? "").trim();
		if (!newId || newId == oldId) return (renameValues[oldId] = oldId);
		if (ids.includes(newId)) {
			renameValues[oldId] = oldId;
			return fail($t("profile_manager.rename.exists", { id: newId }), $t("profile_manager.rename.failed"));
		}
		const wasCurrent = profile.id == oldId;
		try {
			// A profile that is selected cannot be moved, so step away from it first.
			if (wasCurrent) await setProfile(ids.find((id) => id != oldId) ?? oldId);
			await invoke("rename_profile", { device: device.id, oldId, newId, retain: false });
		} catch (error) {
			renameValues[oldId] = oldId;
			return fail(error, $t("profile_manager.rename.failed"));
		}
		const app = boundApp(oldId);
		if (app) bind(oldId, "");
		if (app) bind(newId, app);
		delete renameValues[oldId];
		renameValues[newId] = newId;
		ids = ids.map((id) => (id == oldId ? newId : id)).sort();
		if (wasCurrent) await setProfile(newId);
	}

	let armed: string | null = null;
	async function remove(id: string) {
		if (ids.length < 2) return;
		if (armed != id) return (armed = id);
		armed = null;
		if (profile.id == id) await setProfile(ids.find((x) => x != id)!);
		bind(id, "");
		await invoke("delete_profile", { device: device.id, profile: id });
		ids = ids.filter((x) => x != id);
	}

	async function duplicate(id: string) {
		let newId = id + $t("profile_manager.duplicate.suffix");
		for (let n = 2; ids.includes(newId); n++) newId = `${id}${$t("profile_manager.duplicate.suffix")} ${n}`;
		await invoke("rename_profile", { device: device.id, oldId: id, newId, retain: true });
		await loadProfiles();
	}

	let newName = "";
	async function create() {
		const name = newName.trim();
		if (!name || ids.includes(name)) return;
		newName = "";
		await setProfile(name);
	}

	const hue = (n: string) => [...n].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);
</script>

<svelte:window on:keydown={(event) => event.key == "Escape" && (showManager = false)} />

<div class="flex items-center justify-between pl-2.5 pr-2 pt-2.5 pb-1 text-[11px] font-semibold text-neutral-400 whitespace-nowrap">
	<span>② {$t("profile.title")}</span>
	<button class="gear" on:click={() => (showManager = true)} title={$t("profile.manage")} aria-label={$t("profile.manage")}>⚙</button>
</div>
<div class="list" role="tablist" aria-label={$t("profile_manager.label")}>
	{#each ids as id (id)}
		<button role="tab" aria-selected={profile.id == id} class="it" class:on={profile.id == id} on:click={() => profile.id != id && setProfile(id)}>
			<span class="bd" style="background: hsl({hue(id)} 45% 42%)">{[...id][0]}</span>
			<span class="tx"><span class="tt">{id}</span><span class="sb">{subtitles[id]}</span></span>
		</button>
	{/each}
</div>

<Popup show={showManager} label={$t("profile.manage")}>
	<div class="p-1">
		<div class="flex items-start justify-between">
			<h2 class="text-[15px] font-semibold text-neutral-200">{$t("profile.manage")}</h2>
			<button class="text-xl text-neutral-300" on:click={() => (showManager = false)} aria-label={$t("settings.close")}>✕</button>
		</div>
		<p class="mt-1 mb-3 text-xs text-neutral-400">{$t("profile.manage.hint")}</p>
		<div class="grid grid-cols-[150px_1fr_auto_auto] gap-2.5 items-center text-[11px] text-neutral-400">
			<span>{$t("profile.name")}</span><span>{$t("profile.bound_app")}</span><span class="col-span-2"></span>
		</div>
		{#each ids as id (id)}
			<div class="grid grid-cols-[150px_1fr_auto_auto] gap-2.5 items-center my-2">
				<input
					class="field"
					bind:value={renameValues[id]}
					on:change={() => rename(id)}
					on:keydown={(e) => e.key == "Enter" && e.currentTarget.blur()}
					aria-label={$t("profile_manager.rename")}
				/>
				<select class="field" value={boundApp(id)} on:change={(e) => bind(id, e.currentTarget.value)} aria-label={$t("profile.bound_app")}>
					<option value="">{$t("profile.no_binding")}</option>
					<option value={DEFAULT_APP}>{$t("profile.default_binding")}</option>
					{#each appOptions as app}<option value={app}>{app}</option>{/each}
				</select>
				<button class="btn" on:click={() => duplicate(id)}>{$t("profile_manager.duplicate")}</button>
				<button class="btn text-red-400 w-24 whitespace-nowrap" class:armed={armed == id} disabled={ids.length < 2} on:click={() => remove(id)} on:blur={() => armed == id && (armed = null)}>
					{armed == id ? $t("profile.confirm_delete") : $t("profile_manager.delete")}
				</button>
			</div>
		{/each}
		<div class="flex gap-2.5 mt-4 pt-3 border-t border-[#3a3a40]">
			<input class="field grow" bind:value={newName} on:keydown={(e) => e.key == "Enter" && create()} placeholder={$t("profile_manager.create.placeholder")} />
			<button class="btn px-4" on:click={create}>{$t("profile_manager.create")}</button>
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
	.list {
		flex: none;
		height: var(--profile-height, 140px);
		overflow-y: auto;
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
		display: flex;
		align-items: center;
		justify-content: center;
		font-size: 14px;
		font-weight: 700;
		color: #fff;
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
	.field {
		padding: 6px 8px;
		font-size: 13px;
		color: #d4d4d8;
		background: #18181b;
		border: 1px solid #3a3a40;
		border-radius: 6px;
	}
	.btn {
		padding: 6px 10px;
		font-size: 12px;
		color: #d4d4d8;
		background: #2b2b30;
		border: 1px solid #3a3a40;
		border-radius: 6px;
	}
	.btn:disabled {
		opacity: 0.4;
		cursor: not-allowed;
	}
	.btn.armed {
		color: #fff;
		background: #7f1d1d;
	}
</style>
