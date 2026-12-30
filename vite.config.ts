// @ts-ignore node builtin, typed only when @types/node is present
import { execSync } from "node:child_process";
import { defineConfig } from "vite";

import { sveltekit } from "@sveltejs/kit/vite";
import tailwindcss from "@tailwindcss/vite";

// Build number = number of commits (monotonic, shown in the window title).
const build = (() => {
	try {
		return execSync("git rev-list --count HEAD").toString().trim();
	} catch {
		return "0";
	}
})();

export default defineConfig({
	define: { __BUILD__: JSON.stringify(build) },
	plugins: [sveltekit(), tailwindcss()],
	css: {
		transformer: "lightningcss",
	},
	clearScreen: false,
	server: {
		watch: {
			ignored: ["**/src-tauri/**", "**/target/**"],
		},
		fs: {
			allow: ["./translations"],
		},
	},
});
