<script lang="ts">
	import type { Snippet } from 'svelte';
	import Icon from './Icon.svelte';
	import { focusFirst, trapTabKey } from '../focus';
	import { i18n } from '../i18n.svelte';
	import { lockScroll } from '../scroll-lock';

	interface Props {
		open: boolean;
		title: string;
		subtitle?: string;
		size?: 'sm' | 'md' | 'lg' | 'xl';
		onclose: () => void;
		children: Snippet;
		footer?: Snippet;
	}

	let { open, title, subtitle, size = 'md', onclose, children, footer }: Props = $props();

	const widths = {
		sm: 'max-w-md',
		md: 'max-w-xl',
		lg: 'max-w-3xl',
		xl: 'max-w-5xl'
	};

	let panel = $state<HTMLDivElement | null>(null);
	const uid = $props.id();
	const titleId = `${uid}-title`;
	const subtitleId = `${uid}-subtitle`;

	// Lock the page behind the panel, move focus inside it and give focus back
	// to the trigger on close. `open` is read first so the effect re-runs only
	// when the dialog is opened or closed.
	$effect(() => {
		if (!open) return;
		const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
		const releaseScroll = lockScroll();

		const timer = setTimeout(() => {
			focusFirst(panel);
		}, 30);

		return () => {
			clearTimeout(timer);
			releaseScroll();
			previous?.focus();
		};
	});

	// Tab cycles inside the panel instead of escaping to the page.
	function onKeydown(event: KeyboardEvent): void {
		trapTabKey(event, panel);
	}

	// Escape is handled on the window: the panel takes over focus a moment after
	// opening, and a key pressed in that gap must still close the dialog.
	function onWindowKeydown(event: KeyboardEvent): void {
		if (!open || event.key !== 'Escape') return;
		event.preventDefault();
		onclose();
	}
</script>

<svelte:window onkeydown={onWindowKeydown} />

{#if open}
	<div class="fixed inset-0 z-50 flex items-end justify-center p-0 sm:items-center sm:p-6">
		<!-- Mouse-only dismiss target; the labelled close button below is the
		     keyboard equivalent, so this stays out of the tab order. -->
		<button
			type="button"
			tabindex="-1"
			aria-hidden="true"
			class="overlay-in absolute inset-0 cursor-default bg-slate-950/50 backdrop-blur-sm"
			onclick={onclose}
		></button>

		<div
			bind:this={panel}
			role="dialog"
			aria-modal="true"
			aria-labelledby={titleId}
			aria-describedby={subtitle ? subtitleId : undefined}
			tabindex="-1"
			onkeydown={onKeydown}
			class="panel-in relative flex max-h-[92dvh] w-full {widths[
				size
			]} flex-col overflow-hidden rounded-t-3xl border border-slate-200/80 bg-white shadow-[0_40px_120px_-40px_rgb(15_23_42/0.55)] sm:rounded-3xl"
		>
			<header
				class="flex items-start justify-between gap-4 border-b border-slate-100 px-5 py-4 sm:px-6"
			>
				<div>
					<h2 id={titleId} class="text-lg font-semibold text-slate-900">{title}</h2>
					{#if subtitle}
						<p id={subtitleId} class="mt-1 text-sm text-slate-500">{subtitle}</p>
					{/if}
				</div>
				<button
					type="button"
					class="btn-icon shrink-0"
					aria-label={i18n.t('common.close')}
					onclick={onclose}
				>
					<Icon name="close" class="size-5" />
				</button>
			</header>

			<div class="flex-1 overflow-y-auto px-5 py-5 sm:px-6">
				{@render children()}
			</div>

			{#if footer}
				<footer
					class="border-t border-slate-100 bg-slate-50/70 px-5 py-4 pb-[max(1rem,env(safe-area-inset-bottom))] sm:px-6"
				>
					{@render footer()}
				</footer>
			{/if}
		</div>
	</div>
{/if}
