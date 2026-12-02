<script lang="ts">
	import { api } from '#lib/api';
	import { describeProblem, fieldProblem } from '#lib/problems';
	import { currency } from '#lib/currency.svelte';
	import { formatMoney, moneyMeta, type MoneyMeta } from '#lib/format';
	import { i18n } from '#lib/i18n.svelte';
	import { toasts } from '#lib/toast.svelte';
	import type { Customer, Product } from '#lib/types';
	import {
		hasErrors,
		validateOrderForm,
		type FieldErrors,
		type OrderFormValues,
		type OrderLineValues
	} from '#lib/validation';
	import Icon from '#lib/components/Icon.svelte';
	import Modal from '#lib/components/Modal.svelte';

	interface Props {
		/** Whether the wizard is on screen; the component resets itself when it opens. */
		open?: boolean;
		customers: Customer[];
		products: Product[];
		/** Fired after a successful create so the caller can reload its lists. */
		oncreated?: () => void;
	}

	let { open = $bindable(false), customers, products, oncreated }: Props = $props();

	const MAX_LINES = 50;

	let step = $state(1);
	let form = $state<OrderFormValues>({ customer_id: null, items: [emptyLine()] });
	let fieldErrors = $state<FieldErrors>({});
	let saving = $state(false);

	/** A fresh wizard every time: no leftover customer, lines or field errors. */
	$effect(() => {
		if (open) {
			form = { customer_id: null, items: [emptyLine()] };
			orderCurrency = currency.base.code;
			fieldErrors = {};
			step = 1;
		}
	});

	function emptyLine(): OrderLineValues {
		return { product_id: null, quantity: '1' };
	}

	/**
	 * The currency of this order. The API derives the order currency from its
	 * products and rejects mixed lines, so the picker below is filtered to one
	 * currency at a time and every total uses that currency's scale.
	 */
	let orderCurrency = $state('');
	let currencyOptions = $derived(currency.list.length > 0 ? currency.list : [currency.base]);
	let activeCurrency = $derived(
		currencyOptions.find((row) => row.code === orderCurrency) ?? currency.base
	);
	let availableProducts = $derived(
		products.filter((product) => product.currency === activeCurrency.code)
	);

	let orderTotal = $derived(form.items.reduce((sum, line) => sum + lineTotal(line), 0));
	let orderMeta = $derived<MoneyMeta>({
		currency: activeCurrency.code,
		minor_unit: activeCurrency.minor_unit
	});

	/** The chosen customer, resolved for the review step. */
	const wizardCustomer = $derived(customers.find((row) => row.id === form.customer_id) ?? null);

	/**
	 * Advance the wizard. Each step validates only what it owns: step 1
	 * needs a customer, step 2 needs every line to pass the shared Zod
	 * schema. The same validation runs again on submit, so the payload can
	 * never leave the wizard half-filled.
	 */
	function goNext(): void {
		const errors = validateOrderForm(form);
		if (step === 1) {
			fieldErrors = { customer_id: errors.customer_id };
			if (errors.customer_id) {
				toasts.error(i18n.t('validation.fixErrors'));
				return;
			}
			fieldErrors = {};
			step = 2;
			return;
		}
		if (step === 2) {
			if (availableProducts.length === 0) {
				toasts.error(i18n.t('orders.noProductsInCurrency', { currency: orderCurrency }));
				return;
			}
			const itemErrors = Object.fromEntries(
				Object.entries(errors).filter(([key]) => key.startsWith('items.'))
			);
			fieldErrors = itemErrors;
			if (Object.keys(itemErrors).length > 0) {
				toasts.error(i18n.t('validation.fixErrors'));
				return;
			}
			fieldErrors = {};
			step = 3;
		}
	}

	/** Move back one step, clearing any errors shown for the current one. */
	function goBack(): void {
		if (step > 1) {
			fieldErrors = {};
			step -= 1;
		}
	}

	function close(): void {
		if (saving) return;
		open = false;
	}

	function addLine(): void {
		if (form.items.length >= MAX_LINES) {
			toasts.error(i18n.t('orders.maxLines'));
			return;
		}
		form.items = [...form.items, emptyLine()];
	}

	function removeLine(index: number): void {
		form.items = form.items.filter((_, position) => position !== index);
		fieldErrors = {};
	}

	/** Switching currency drops lines whose product is not priced in it. */
	function changeCurrency(code: string): void {
		orderCurrency = code;
		const usable = new Set(
			products.filter((product) => product.currency === code).map((product) => product.id)
		);
		const kept = form.items.filter(
			(line) => line.product_id === null || usable.has(line.product_id)
		);
		form.items = kept.length > 0 ? kept : [emptyLine()];
		fieldErrors = {};
	}

	function lineTotal(line: OrderLineValues): number {
		const product = products.find((item) => item.id === line.product_id);
		if (!product) return 0;
		const quantity = Number.parseInt(line.quantity, 10);
		// Integer minor units in, integer minor units out — no float multiplication.
		return product.price_minor * (Number.isFinite(quantity) ? quantity : 0);
	}

	function lineMeta(line: OrderLineValues): MoneyMeta {
		const product = products.find((item) => item.id === line.product_id);
		return product ? moneyMeta(product) : currency.meta();
	}

	function selectedProduct(line: OrderLineValues): Product | undefined {
		return products.find((item) => item.id === line.product_id);
	}

	async function submit(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		const errors = validateOrderForm(form);
		fieldErrors = errors;
		if (hasErrors(errors)) {
			toasts.error(i18n.t('validation.fixErrors'));
			return;
		}

		saving = true;
		try {
			await api.createOrder({
				customer_id: form.customer_id as number,
				items: form.items.map((line) => ({
					product_id: line.product_id as number,
					quantity: Number.parseInt(line.quantity, 10)
				}))
			});
			toasts.success(i18n.t('orders.created'));
			open = false;
			oncreated?.();
		} catch (cause) {
			const field = fieldProblem(cause);
			if (field) fieldErrors = { ...fieldErrors, [field.field]: field.message };
			toasts.error(describeProblem(cause));
		} finally {
			saving = false;
		}
	}
</script>

<Modal {open} title={i18n.t('orders.createTitle')} size="lg" onclose={close}>
	<form class="space-y-5" onsubmit={submit} novalidate>
		{#if customers.length === 0 || products.length === 0}
			<div class="rounded-xl border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-800">
				{customers.length === 0 ? i18n.t('orders.noCustomers') : i18n.t('orders.noProducts')}
			</div>
		{/if}

		<!-- Wizard progress: three labelled steps, current one highlighted. -->
		<ol class="flex items-center gap-2" aria-label={i18n.t('orders.wizard.label')}>
			{#each [1, 2, 3] as number (number)}
				<li class="flex min-w-0 flex-1 items-center gap-2">
					<span
						class="grid size-7 shrink-0 place-items-center rounded-full text-xs font-semibold transition-colors duration-200 {step >=
						number
							? 'bg-brand-600 text-white'
							: 'bg-slate-100 text-slate-500'}"
						aria-current={step === number ? 'step' : undefined}
					>
						{number}
					</span>
					<span
						class="hidden truncate text-xs font-medium {step === number
							? 'text-slate-900'
							: 'text-slate-400'} sm:block"
					>
						{i18n.t(
							(number === 1
								? 'orders.wizard.step1'
								: number === 2
									? 'orders.wizard.step2'
									: 'orders.wizard.step3') as Parameters<typeof i18n.t>[0]
						)}
					</span>
					{#if number < 3}
						<span
							class="h-px flex-1 {step > number ? 'bg-brand-500' : 'bg-slate-200'}"
							aria-hidden="true"
						></span>
					{/if}
				</li>
			{/each}
		</ol>

		{#if step === 1}
			<div>
				<label class="label" for="order-customer">
					{i18n.t('orders.table.customer')}<span class="text-rose-500">*</span>
				</label>
				<select
					id="order-customer"
					class="input"
					class:input-error={fieldErrors.customer_id}
					bind:value={form.customer_id}
				>
					<option value={null}>{i18n.t('orders.selectCustomer')}</option>
					{#each customers as customer (customer.id)}
						<option value={customer.id}>
							{customer.first_name}
							{customer.last_name} — {customer.email}
						</option>
					{/each}
				</select>
				{#if fieldErrors.customer_id}
					<p class="mt-1.5 text-xs font-medium text-rose-600">
						{i18n.message(fieldErrors.customer_id)}
					</p>
				{/if}
			</div>
		{/if}

		{#if step === 2}
			<div class="space-y-3">
				<div class="grid gap-2 sm:grid-cols-[minmax(0,14rem)_1fr] sm:items-end">
					<div>
						<label class="label" for="order-currency">{i18n.t('orders.currency')}</label>
						<select
							id="order-currency"
							class="input py-2 text-sm"
							bind:value={orderCurrency}
							onchange={(event) => changeCurrency(event.currentTarget.value)}
						>
							{#each currencyOptions as row (row.code)}
								<option value={row.code}>{row.code} — {row.name} ({row.symbol})</option>
							{/each}
						</select>
					</div>
					<p class="text-xs leading-relaxed text-slate-500 sm:pb-2">
						{i18n.t('orders.currencyHint')}
					</p>
				</div>

				{#if availableProducts.length === 0}
					<p
						class="rounded-xl border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-800"
					>
						{i18n.t('orders.noProductsInCurrency', { currency: orderCurrency })}
					</p>
				{/if}

				<div class="flex items-center justify-between">
					<h3 class="text-sm font-semibold text-slate-900">{i18n.t('orders.itemsTitle')}</h3>
					<button
						type="button"
						class="btn btn-secondary px-3 py-1.5 text-xs"
						onclick={addLine}
						disabled={form.items.length >= MAX_LINES}
					>
						<Icon name="plus" class="size-3.5" />
						{i18n.t('orders.addLine')}
					</button>
				</div>

				{#each form.items as line, index (index)}
					{@const product = selectedProduct(line)}
					<div class="rounded-xl border border-slate-200 p-3">
						<div class="flex items-center justify-between gap-2">
							<p class="text-[11px] font-semibold tracking-wider text-slate-500 uppercase">
								{i18n.t('orders.line', { number: index + 1 })}
							</p>
							{#if form.items.length > 1}
								<button
									type="button"
									class="btn-icon size-7 hover:bg-rose-50 hover:text-rose-600"
									title={i18n.t('common.remove')}
									aria-label={`${i18n.t('common.remove')}: ${index + 1}`}
									onclick={() => removeLine(index)}
								>
									<Icon name="close" class="size-3.5" />
								</button>
							{/if}
						</div>

						<div class="mt-2 grid gap-2 sm:grid-cols-[1fr_6.5rem_7rem]">
							<div>
								<select
									class="input py-2 text-sm"
									class:input-error={fieldErrors[`items.${index}.product_id`]}
									aria-label={i18n.t('orders.product')}
									bind:value={line.product_id}
								>
									<option value={null}>{i18n.t('orders.selectProduct')}</option>
									{#each availableProducts as item (item.id)}
										<option value={item.id}>
											{item.name} — {formatMoney(item.price_minor, moneyMeta(item), i18n.locale)}
										</option>
									{/each}
								</select>
								{#if product}
									<p class="mt-1 text-[11px] text-slate-500">
										{i18n.t('orders.stockAvailable', { stock: product.stock })}
									</p>
								{/if}
								{#if fieldErrors[`items.${index}.product_id`]}
									<p class="mt-1 text-xs font-medium text-rose-600">
										{i18n.message(fieldErrors[`items.${index}.product_id`] ?? '')}
									</p>
								{/if}
							</div>

							<div>
								<input
									type="number"
									class="input py-2 text-sm"
									class:input-error={fieldErrors[`items.${index}.quantity`]}
									min="1"
									max="10000"
									step="1"
									aria-label={i18n.t('orders.quantity')}
									bind:value={line.quantity}
								/>
								{#if fieldErrors[`items.${index}.quantity`]}
									<p class="mt-1 text-xs font-medium text-rose-600">
										{i18n.message(fieldErrors[`items.${index}.quantity`] ?? '')}
									</p>
								{/if}
							</div>

							<div
								class="flex items-center justify-end text-sm font-semibold text-slate-800 sm:pr-1"
							>
								{formatMoney(lineTotal(line), lineMeta(line), i18n.locale)}
							</div>
						</div>
					</div>
				{/each}
			</div>
		{/if}

		{#if step === 3 && wizardCustomer}
			<!-- Review: everything the buyer is about to confirm in one card. -->
			<div class="space-y-3">
				<div class="rounded-xl bg-slate-50 px-4 py-3">
					<p class="text-sm font-semibold text-slate-900">
						{wizardCustomer.first_name}
						{wizardCustomer.last_name}
					</p>
					<p class="text-xs text-slate-500">{wizardCustomer.email}</p>
				</div>

				<ul class="divide-y divide-slate-100 rounded-xl border border-slate-200">
					{#each form.items as line (form.items.indexOf(line))}
						{@const product = selectedProduct(line)}
						<li class="flex items-center justify-between gap-3 px-4 py-2.5 text-sm">
							<span class="min-w-0 flex-1 truncate text-slate-700">
								{product?.name ?? '—'}
							</span>
							<span class="text-slate-500 tabular-nums">
								{line.quantity} ×
								{product ? formatMoney(product.price_minor, moneyMeta(product), i18n.locale) : '—'}
							</span>
							<span class="w-24 text-right font-semibold text-slate-900 tabular-nums">
								{formatMoney(lineTotal(line), lineMeta(line), i18n.locale)}
							</span>
						</li>
					{/each}
				</ul>
				<p class="text-xs text-slate-500">{i18n.t('orders.wizard.reviewNote')}</p>
			</div>
		{/if}

		{#if step >= 2}
			<div class="flex items-center justify-between rounded-xl bg-slate-50 px-4 py-3">
				<span class="text-sm font-medium text-slate-600">{i18n.t('orders.orderTotal')}</span>
				<span class="text-lg font-semibold text-slate-900"
					>{formatMoney(orderTotal, orderMeta, i18n.locale)}</span
				>
			</div>
		{/if}

		<div class="flex items-center justify-between gap-2">
			<span class="text-xs text-slate-500 tabular-nums">
				{i18n.t('orders.wizard.stepOf', { current: step, total: 3 })}
			</span>
			<div class="flex gap-2">
				{#if step > 1}
					<button type="button" class="btn btn-secondary" onclick={goBack} disabled={saving}>
						<Icon name="chevronLeft" class="size-4" />
						{i18n.t('orders.wizard.back')}
					</button>
				{:else}
					<button type="button" class="btn btn-secondary" onclick={close} disabled={saving}>
						{i18n.t('common.cancel')}
					</button>
				{/if}
				{#if step < 3}
					<button
						type="button"
						class="btn btn-primary"
						onclick={goNext}
						disabled={customers.length === 0 ||
							products.length === 0 ||
							(step === 2 && availableProducts.length === 0)}
					>
						{i18n.t('orders.wizard.next')}
						<Icon name="chevronRight" class="size-4" />
					</button>
				{:else}
					<button
						type="submit"
						class="btn btn-primary"
						disabled={saving ||
							customers.length === 0 ||
							products.length === 0 ||
							availableProducts.length === 0}
					>
						{#if saving}
							<Icon name="refresh" class="size-4 animate-spin" />
							{i18n.t('common.saving')}
						{:else}
							<Icon name="check" class="size-4" />
							{i18n.t('common.create')}
						{/if}
					</button>
				{/if}
			</div>
		</div>
	</form>
</Modal>
