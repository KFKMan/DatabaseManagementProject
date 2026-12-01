<script lang="ts">
	import { fly } from 'svelte/transition';
	import { toasts } from '../toast.svelte';
	import { i18n } from '../i18n.svelte';
	import Icon from './Icon.svelte';

	const styles = {
		success: {
			wrap: 'border-emerald-200 bg-white',
			icon: 'bg-emerald-100 text-emerald-700',
			name: 'check'
		},
		error: { wrap: 'border-rose-200 bg-white', icon: 'bg-rose-100 text-rose-700', name: 'alert' },
		info: { wrap: 'border-sky-200 bg-white', icon: 'bg-sky-100 text-sky-700', name: 'spark' }
	} as const;
</script>

<div
	class="pointer-events-none fixed inset-x-4 bottom-4 z-[60] flex flex-col items-end gap-2 sm:inset-x-auto sm:right-6 sm:bottom-6"
	aria-live="polite"
	aria-atomic="false"
>
	{#each toasts.items as toast (toast.id)}
		<div
			class="pointer-events-auto flex w-full max-w-sm items-start gap-3 rounded-xl border p-3.5 shadow-lg sm:w-auto sm:min-w-80 {styles[
				toast.kind
			].wrap}"
			transition:fly={{ y: 16, duration: 180 }}
			role={toast.kind === 'error' ? 'alert' : 'status'}
		>
			<span class="grid size-8 shrink-0 place-items-center rounded-lg {styles[toast.kind].icon}">
				<Icon name={styles[toast.kind].name} class="size-4" />
			</span>
			<p class="flex-1 pt-1 text-sm font-medium text-slate-700">{i18n.message(toast.message)}</p>
			<button
				type="button"
				class="btn-icon size-7 shrink-0"
				aria-label={i18n.t('common.close')}
				onclick={() => toasts.dismiss(toast.id)}
			>
				<Icon name="close" class="size-4" />
			</button>
		</div>
	{/each}
</div>
