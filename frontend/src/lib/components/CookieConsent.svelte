<script lang="ts">
	/**
	 * Cookie / local-storage banner.
	 *
	 * Shows the short prompt on the first visit and a category panel when the
	 * visitor asks to choose. "Only necessary" and "Accept all" are equally
	 * prominent buttons — a refusal is never harder than a consent.
	 */
	import { onMount } from 'svelte';
	import Icon from './Icon.svelte';
	import { consent } from '#lib/consent.svelte';
	import { i18n } from '#lib/i18n.svelte';
	import { toasts } from '#lib/toast.svelte';

	let preferences = $state(true);

	onMount(() => {
		consent.init();
		preferences = consent.allows('preferences');
	});

	function choose(): void {
		consent.detailed = !consent.detailed;
	}

	function acceptAll(): void {
		consent.acceptAll();
		toasts.success(i18n.t('consent.saved'));
	}

	function rejectOptional(): void {
		consent.rejectOptional();
		toasts.success(i18n.t('consent.saved'));
	}

	function save(): void {
		consent.save({ preferences });
		toasts.success(i18n.t('consent.saved'));
	}
</script>

{#if consent.open}
	<section
		class="fixed inset-x-0 bottom-0 z-50 border-t border-slate-200 bg-white/95 shadow-[0_-8px_30px_rgba(15,23,42,0.08)] backdrop-blur-md"
		aria-labelledby="consent-title"
	>
		<div class="mx-auto w-full max-w-[1400px] px-4 py-4 sm:px-6 lg:px-8">
			<div class="flex flex-col gap-4 lg:flex-row lg:items-start">
				<span
					class="hidden size-10 shrink-0 place-items-center rounded-xl bg-brand-50 text-brand-700 sm:grid"
				>
					<Icon name="alert" class="size-5" />
				</span>

				<div class="min-w-0 flex-1">
					<h2 id="consent-title" class="text-sm font-semibold text-slate-900">
						{i18n.t('consent.title')}
					</h2>
					<p class="mt-1 text-xs leading-relaxed text-slate-600">{i18n.t('consent.body')}</p>

					{#if consent.detailed}
						<ul class="mt-3 space-y-2">
							<li
								class="flex items-start gap-3 rounded-lg border border-slate-200 bg-slate-50/70 px-3 py-2"
							>
								<input
									type="checkbox"
									class="mt-0.5 size-4 rounded border-slate-300 text-brand-600"
									checked
									disabled
									aria-label={i18n.t('consent.category.necessary')}
									aria-describedby="consent-necessary-hint"
								/>
								<span class="min-w-0">
									<span class="flex items-center gap-2 text-xs font-semibold text-slate-800">
										{i18n.t('consent.category.necessary')}
										<span
											class="rounded-full bg-slate-200 px-1.5 py-0.5 text-[10px] font-bold tracking-wide text-slate-600 uppercase"
										>
											{i18n.t('consent.alwaysOn')}
										</span>
									</span>
									<span
										id="consent-necessary-hint"
										class="mt-0.5 block text-[11px] leading-relaxed text-slate-500"
									>
										{i18n.t('consent.category.necessaryHint')}
									</span>
								</span>
							</li>
							<li class="flex items-start gap-3 rounded-lg border border-slate-200 px-3 py-2">
								<input
									id="consent-preferences"
									type="checkbox"
									class="mt-0.5 size-4 rounded border-slate-300 text-brand-600"
									bind:checked={preferences}
									aria-describedby="consent-preferences-hint"
								/>
								<span class="min-w-0">
									<label
										for="consent-preferences"
										class="block text-xs font-semibold text-slate-800"
									>
										{i18n.t('consent.category.preferences')}
									</label>
									<span
										id="consent-preferences-hint"
										class="mt-0.5 block text-[11px] leading-relaxed text-slate-500"
									>
										{i18n.t('consent.category.preferencesHint')}
									</span>
								</span>
							</li>
						</ul>
					{/if}
				</div>

				<div class="flex shrink-0 flex-wrap items-center gap-2">
					{#if consent.detailed}
						<button type="button" class="btn btn-primary px-3 py-2 text-xs" onclick={save}>
							{i18n.t('consent.save')}
						</button>
					{:else}
						<button type="button" class="btn btn-primary px-3 py-2 text-xs" onclick={acceptAll}>
							{i18n.t('consent.acceptAll')}
						</button>
						<button
							type="button"
							class="btn btn-secondary px-3 py-2 text-xs"
							onclick={rejectOptional}
						>
							{i18n.t('consent.rejectOptional')}
						</button>
						<button type="button" class="btn btn-ghost px-3 py-2 text-xs" onclick={choose}>
							{i18n.t('consent.customize')}
						</button>
					{/if}
				</div>
			</div>
		</div>
	</section>
{/if}
