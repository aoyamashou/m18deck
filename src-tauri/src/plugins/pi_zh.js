(() => {
	const dict = __DICT__;
	const norm = (h) => h.replace(/\s+/g, " ").trim();
	const strip = (h) => norm(h).replace(/<(\w+)[^>]*>/g, "<$1>");
	const map = new Map();
	const tmp = document.createElement("div");
	for (const key in dict) {
		tmp.innerHTML = key;
		map.set(strip(tmp.innerHTML), dict[key]);
	}
	const INLINE = new Set(["CODE", "A", "B", "I", "KBD", "SPAN", "EM", "STRONG", "U", "SMALL", "BR"]);
	function translate(el) {
		for (const attr of ["placeholder", "title", "aria-label"]) {
			const v = el.getAttribute?.(attr);
			if (v && map.has(norm(v))) el.setAttribute(attr, map.get(norm(v)));
		}
		if (["SCRIPT", "STYLE", "INPUT", "TEXTAREA", "SELECT", "CODE"].includes(el.tagName)) return;
		const inlineOnly = [...el.children].every((c) => INLINE.has(c.tagName));
		if (inlineOnly && el.innerHTML.trim()) {
			const zh = map.get(strip(el.innerHTML));
			if (zh) {
				const originals = [...el.children];
				const box = document.createElement("div");
				box.innerHTML = zh;
				[...box.children].forEach((c, i) => {
					const o = originals[i];
					if (o && o.tagName == c.tagName) for (const a of o.attributes) c.setAttribute(a.name, a.value);
				});
				el.innerHTML = box.innerHTML;
				return;
			}
		}
		for (const node of el.childNodes) {
			if (node.nodeType == 3) {
				const zh = map.get(norm(node.nodeValue));
				if (zh) node.nodeValue = node.nodeValue.replace(norm(node.nodeValue), zh);
			}
		}
	}
	let queued = false;
	function run() {
		queued = false;
		document.querySelectorAll("*").forEach(translate);
	}
	function schedule() {
		if (!queued) {
			queued = true;
			requestAnimationFrame(run);
		}
	}
	run();
	document.addEventListener("DOMContentLoaded", run);
	new MutationObserver(schedule).observe(document.documentElement, { childList: true, subtree: true, characterData: true });
})();
