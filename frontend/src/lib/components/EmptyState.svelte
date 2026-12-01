<script lang="ts">
	import type { Snippet } from 'svelte';
	import Icon from './Icon.svelte';

	interface Props {
		icon?: string;
		title: string;
		hint?: string;
		action?: Snippet;
	}

	let { icon = 'search', title, hint, action }: Props = $props();
</script>

<div class="flex flex-col items-center justify-center px-6 py-14 text-center">
	<span class="grid size-14 place-items-center rounded-2xl bg-slate-100 text-slate-500">
		<Icon name={icon} class="size-6" />
	</span>
	<p class="mt-4 text-sm font-semibold text-slate-800">{title}</p>
	{#if hint}
		<p class="mt-1 max-w-sm text-sm text-slate-500">{hint}</p>
	{/if}
	{#if action}
		<div class="mt-5">{@render action()}</div>
	{/if}
</div>
