<script lang="ts">
	import Icon from './Icon.svelte';

	type Tone = 'brand' | 'sky' | 'violet' | 'amber' | 'slate';

	interface Props {
		label: string;
		value: string;
		hint?: string;
		icon: string;
		tone?: Tone;
	}

	let { label, value, hint, icon, tone = 'brand' }: Props = $props();

	const tones: Record<Tone, { icon: string; ring: string }> = {
		brand: { icon: 'bg-brand-100 text-brand-700', ring: 'from-brand-500/10' },
		sky: { icon: 'bg-sky-100 text-sky-700', ring: 'from-sky-500/10' },
		violet: { icon: 'bg-violet-100 text-violet-700', ring: 'from-violet-500/10' },
		amber: { icon: 'bg-amber-100 text-amber-700', ring: 'from-amber-500/10' },
		slate: { icon: 'bg-slate-100 text-slate-700', ring: 'from-slate-500/10' }
	};
</script>

<div class="card card-interactive group relative overflow-hidden p-5">
	<div
		class="pointer-events-none absolute inset-x-0 top-0 h-24 bg-gradient-to-br {tones[tone]
			.ring} to-transparent"
	></div>
	<div class="relative flex items-start justify-between gap-3">
		<div class="min-w-0">
			<p class="truncate text-sm font-medium text-slate-500">{label}</p>
			<p
				class="value-in mt-2 text-2xl font-semibold tracking-tight text-slate-900 tabular-nums sm:text-3xl"
			>
				{value}
			</p>
			{#if hint}
				<p class="mt-1 text-xs text-slate-500">{hint}</p>
			{/if}
		</div>
		<span
			class="grid size-11 shrink-0 place-items-center rounded-xl transition duration-300 group-hover:scale-110 {tones[
				tone
			].icon}"
		>
			<Icon name={icon} class="size-5" />
		</span>
	</div>
</div>
