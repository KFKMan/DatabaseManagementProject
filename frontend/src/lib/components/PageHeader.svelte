<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		subtitle?: string;
		eyebrow?: string;
		actions?: Snippet;
	}

	let { title, subtitle, eyebrow, actions }: Props = $props();
</script>

<div class="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
	<div class="min-w-0">
		{#if eyebrow}
			<p class="page-eyebrow mb-2.5">{eyebrow}</p>
		{/if}
		<h2 class="page-title">{title}</h2>
		{#if subtitle}
			<p class="mt-1.5 max-w-2xl text-sm leading-relaxed text-slate-500">{subtitle}</p>
		{/if}
	</div>
	{#if actions}
		<div class="flex shrink-0 flex-wrap items-center gap-2">{@render actions()}</div>
	{/if}
</div>
