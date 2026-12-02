<script lang="ts">
	const paths: Record<string, string[]> = {
		dashboard: ['M4 4h6v6H4z', 'M14 4h6v6h-6z', 'M4 14h6v6H4z', 'M14 14h6v6h-6z'],
		box: ['M21 8 12 3 3 8v8l9 5 9-5z', 'M3 8l9 5 9-5', 'M12 13v8'],
		users: [
			'M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2',
			'M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8',
			'M22 21v-2a4 4 0 0 0-3-3.87',
			'M16 3.13a4 4 0 0 1 0 7.75'
		],
		cart: [
			'M6 6h15l-1.5 8h-12z',
			'M6 6 5 3H2',
			'M9 20a1 1 0 1 0 0-2 1 1 0 0 0 0 2',
			'M18 20a1 1 0 1 0 0-2 1 1 0 0 0 0 2'
		],
		chart: ['M4 20V10', 'M10 20V4', 'M16 20v-6', 'M22 20H2'],
		tag: [
			'M20.6 13.4 13.4 20.6a2 2 0 0 1-2.8 0L3 13V3h10l7.6 7.6a2 2 0 0 1 0 2.8z',
			'M7.5 7.5h.01'
		],
		menu: ['M4 6h16', 'M4 12h16', 'M4 18h16'],
		close: ['M18 6 6 18', 'M6 6l12 12'],
		plus: ['M12 5v14', 'M5 12h14'],
		search: ['M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16z', 'M21 21l-4.3-4.3'],
		download: ['M12 3v12', 'M7 10l5 5 5-5', 'M5 21h14'],
		print: [
			'M6 9V3h12v6',
			'M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2',
			'M6 14h12v7H6z'
		],
		edit: ['M12 20h9', 'M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z'],
		trash: ['M3 6h18', 'M8 6V4h8v2', 'M19 6l-1 14H6L5 6', 'M10 11v6', 'M14 11v6'],
		chevronLeft: ['M15 18l-6-6 6-6'],
		chevronRight: ['M9 18l6-6-6-6'],
		chevronUp: ['M18 15l-6-6-6 6'],
		chevronDown: ['M6 9l6 6 6-6'],
		sort: ['M8 7l4-4 4 4', 'M8 17l4 4 4-4', 'M12 3v18'],
		rows: ['M4 6h16', 'M4 12h16', 'M4 18h16'],
		grid: ['M4 4h6v6H4z', 'M14 4h6v6h-6z', 'M4 14h6v6H4z', 'M14 14h6v6h-6z'],
		globe: [
			'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z',
			'M3 12h18',
			'M12 3a15 15 0 0 1 0 18',
			'M12 3a15 15 0 0 0 0 18'
		],
		external: [
			'M14 3h7v7',
			'M21 3l-9 9',
			'M21 14v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5'
		],
		alert: [
			'M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z',
			'M12 9v4',
			'M12 17h.01'
		],
		check: ['M20 6 9 17l-5-5'],
		arrowUpRight: ['M7 17 17 7', 'M7 7h10v10'],
		arrowLeft: ['M19 12H5', 'M12 19l-7-7 7-7'],
		refresh: ['M21 12a9 9 0 1 1-2.6-6.4', 'M21 3v6h-6'],
		filter: ['M3 5h18', 'M6 12h12', 'M10 19h4'],
		mail: ['M4 4h16v16H4z', 'M4 6l8 6 8-6'],
		phone: [
			'M22 16.9v3a2 2 0 0 1-2.2 2 19.8 19.8 0 0 1-8.6-3.1 19.5 19.5 0 0 1-6-6A19.8 19.8 0 0 1 2.1 4.2 2 2 0 0 1 4.1 2h3a2 2 0 0 1 2 1.7c.1 1 .4 1.9.7 2.8a2 2 0 0 1-.5 2.1L8.1 9.9a16 16 0 0 0 6 6l1.3-1.2a2 2 0 0 1 2.1-.5c.9.3 1.8.6 2.8.7a2 2 0 0 1 1.7 2z'
		],
		store: ['M3 9l1.5-5h15L21 9', 'M4 9v11h16V9', 'M3 9a3 3 0 0 0 6 0 3 3 0 0 0 6 0 3 3 0 0 0 6 0'],
		coins: ['M9 18a6 6 0 1 0 0-12 6 6 0 0 0 0 12', 'M15 6a6 6 0 1 0 0 12 6 6 0 0 0 0-12'],
		spark: [
			'M12 3v4',
			'M12 17v4',
			'M3 12h4',
			'M17 12h4',
			'M5.6 5.6l2.8 2.8',
			'M15.6 15.6l2.8 2.8',
			'M18.4 5.6l-2.8 2.8',
			'M8.4 15.6l-2.8 2.8'
		],
		sun: [
			'M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8z',
			'M12 2v2',
			'M12 20v2',
			'M4.9 4.9l1.4 1.4',
			'M17.7 17.7l1.4 1.4',
			'M2 12h2',
			'M20 12h2',
			'M4.9 19.1l1.4-1.4',
			'M17.7 6.3l1.4-1.4'
		],
		moon: ['M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z'],
		monitor: ['M3 5h18v11H3z', 'M8 20h8', 'M12 16v4']
	};

	interface Props {
		name: string;
		class?: string;
		strokeWidth?: number;
	}

	let { name, class: className = 'size-5', strokeWidth = 1.8 }: Props = $props();
	let segments = $derived(paths[name] ?? paths.box);
</script>

<svg
	xmlns="http://www.w3.org/2000/svg"
	viewBox="0 0 24 24"
	fill="none"
	stroke="currentColor"
	stroke-width={strokeWidth}
	stroke-linecap="round"
	stroke-linejoin="round"
	class={className}
	aria-hidden="true"
>
	{#each segments as segment (segment)}
		<path d={segment} />
	{/each}
</svg>
