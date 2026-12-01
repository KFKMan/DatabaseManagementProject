<script lang="ts">
	import Icon from './Icon.svelte';
	import { i18n } from '../i18n.svelte';

	interface Props {
		message: string;
		onretry?: () => void;
	}

	let { message, onretry }: Props = $props();
</script>

<div
	class="flex flex-col gap-3 rounded-xl border border-rose-200 bg-rose-50/70 px-4 py-3 text-sm text-rose-800 sm:flex-row sm:items-center"
	role="alert"
>
	<span class="flex min-w-0 items-start gap-2.5">
		<Icon name="alert" class="mt-0.5 size-4 shrink-0 text-rose-600" />
		<span class="min-w-0 break-words">{i18n.message(message)}</span>
	</span>
	{#if onretry}
		<button
			type="button"
			class="btn btn-secondary ml-auto shrink-0 px-3 py-1.5 text-xs"
			onclick={onretry}
		>
			<Icon name="refresh" class="size-3.5" />
			{i18n.t('common.retry')}
		</button>
	{/if}
</div>
