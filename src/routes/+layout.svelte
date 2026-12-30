<script lang="ts">
	import "../app.css";
	import { invoke } from "@tauri-apps/api/core";

	// Forward frontend errors to the app log so they can be diagnosed.
	const report = (message: string) => invoke("plugin:log|log", { level: 5, message: `[frontend] ${message}` }).catch(() => {});
	window.addEventListener("error", (e) => report(`${e.message} @ ${e.filename}:${e.lineno}`));
	window.addEventListener("unhandledrejection", (e) => report(`unhandled rejection: ${e.reason?.message ?? e.reason}`));
</script>

<slot />
