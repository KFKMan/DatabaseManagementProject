<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api';
	import { FIELD_LIMITS, LOW_STOCK_THRESHOLD, REFERENCE_PICKER_LIMIT } from '#lib/constants';
	import { currency } from '#lib/currency.svelte';
	import { CrudStore, type CrudForm } from '#lib/crudStore.svelte';
	import { describeProblem } from '#lib/problems';
	import Alert from '#lib/components/Alert.svelte';
	import BulkBar from '#lib/components/BulkBar.svelte';
	import ConfirmDelete from '#lib/components/ConfirmDelete.svelte';
	import DensityToggle from '#lib/components/DensityToggle.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import Modal from '#lib/components/Modal.svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import Pagination from '#lib/components/Pagination.svelte';
	import SelectBox from '#lib/components/SelectBox.svelte';
	import SortTh from '#lib/components/SortTh.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import { formatMoney, formatMoneyInput, moneyMeta } from '#lib/format';
	import { i18n } from '#lib/i18n.svelte';
	import { tablePrefs } from '#lib/table-prefs.svelte';
	import { toasts } from '#lib/toast.svelte';
	import type { Category, Product, ProductQuery, Supplier } from '#lib/types';
	import { type ProductFormValues, parseProductForm, validateProductForm } from '#lib/validation';

	// ------------------------------------------------------------------ form

	const productForm: CrudForm<ProductFormValues, Product> = {
		empty(): ProductFormValues {
			return {
				name: '',
				barcode: '',
				price: '',
				currency: currency.base.code,
				stock: '0',
				category_id: null,
				supplier_id: null
			};
		},
		fromItem(product: Product): ProductFormValues {
			return {
				name: product.name,
				barcode: product.barcode,
				// Exact integer → decimal text, with the product's own scale.
				price: formatMoneyInput(product.price_minor, product.minor_unit),
				currency: product.currency,
				stock: String(product.stock),
				category_id: product.category_id,
				supplier_id: product.supplier_id
			};
		},
		validate(values: ProductFormValues): Partial<Record<string, string>> {
			// A product keeps its own currency when edited; creating uses the
			// store's base currency. Parsing with the wrong scale would turn
			// e.g. 12.5 into 1250 instead of 12500 for a 0-decimal currency.
			return validateProductForm(values, formCurrency.minor_unit);
		},
		payload(values: ProductFormValues): unknown {
			const parsed = parseProductForm(values, formCurrency.minor_unit);
			if (!parsed.ok) throw new Error('invalid product form');
			return parsed.value;
		}
	};

	// ------------------------------------------------------------------ store

	const crud: CrudStore<Product, ProductQuery, ProductFormValues> = new CrudStore(
		productForm,
		{
			list: (q) => api.products(q),
			create: (p) => api.createProduct(p as Parameters<typeof api.createProduct>[0]),
			update: (id, p) => api.updateProduct(id, p as Parameters<typeof api.updateProduct>[1]),
			remove: (id) => api.deleteProduct(id),
			detail: (id) => api.product(id),
			references: () => loadFilters()
		},
		() =>
			({
				search: crud.search.trim() || undefined,
				category_id: categoryId ?? undefined,
				supplier_id: supplierId ?? undefined,
				sort: crud.sortKey(),
				page: crud.currentPage,
				per_page: tablePrefs.pageSize
			}) as ProductQuery,
		() => (crud.sortDir === 'asc' ? crud.currentSortField : `${crud.currentSortField}_desc`)
	);

	// ------------------------------------------------------ page-specific state

	let categoryId = $state<number | null>(null);
	let supplierId = $state<number | null>(null);

	let categories = $state<Category[]>([]);
	let suppliers = $state<Supplier[]>([]);

	let filtersActive = $derived(
		crud.search.trim() !== '' ||
			categoryId !== null ||
			supplierId !== null ||
			crud.currentSortField !== 'name' ||
			crud.sortDir !== 'asc'
	);

	/** The scale of the currency currently selected in the form. */
	let formCurrency = $derived.by(() => {
		const code = crud.form.currency || currency.base.code;
		const row = currency.row(code);
		if (row) return { code: row.code, minor_unit: row.minor_unit };
		// The table has not loaded yet (or the row is unknown): the edited
		// product carries its own scale as the last reliable fallback.
		if (crud.editing?.currency === code) {
			return { code, minor_unit: crud.editing.minor_unit };
		}
		return { code: currency.base.code, minor_unit: currency.base.minor_unit };
	});

	let currencyOptions = $derived(currency.list.length > 0 ? currency.list : [currency.base]);

	/** Refresh the canonical currency row so an edit uses the table's scale. */
	async function openProduct(product: Product): Promise<void> {
		await crud.openEdit(product);
		await currency.detail(product.currency);
	}

	function stockTone(stock: number): string {
		if (stock === 0) return 'bg-rose-50 text-rose-700 ring-rose-600/20';
		if (stock <= LOW_STOCK_THRESHOLD) return 'bg-amber-50 text-amber-700 ring-amber-600/20';
		return 'bg-emerald-50 text-emerald-700 ring-emerald-600/20';
	}

	async function loadFilters(): Promise<void> {
		try {
			const [categoryRows, supplierRows] = await Promise.all([
				api.categories({ per_page: REFERENCE_PICKER_LIMIT }),
				api.suppliers({ per_page: REFERENCE_PICKER_LIMIT })
			]);
			categories = categoryRows.items ?? [];
			suppliers = supplierRows.items ?? [];
		} catch (cause) {
			toasts.error(describeProblem(cause));
		}
	}

	function clearFilters(): void {
		crud.clearSearch();
		categoryId = null;
		supplierId = null;
		crud.load();
	}

	onMount(async () => {
		tablePrefs.init();
		await Promise.all([loadFilters(), crud.load(), currency.load()]);
		if (page.url.searchParams.get('new') === '1') crud.openCreate();
	});

	crud.onSubmitShortcut = () => {
		const event = { preventDefault: () => {} } as unknown as SubmitEvent;
		crud.submit(
			event,
			() => 'products.created',
			() => 'products.updated'
		);
	};
</script>

<svelte:window onkeydown={(event) => crud.handleKeydown(event)} />

<div class="animate-fade-up space-y-5">
	<PageHeader title={i18n.t('products.title')} subtitle={i18n.t('products.subtitle')}>
		{#snippet actions()}
			<a href={resolve('/catalog')} class="btn btn-secondary">
				<Icon name="tag" class="size-4" />
				{i18n.t('nav.catalog')}
			</a>
			<button type="button" class="btn btn-primary" onclick={() => crud.openCreate()}>
				<Icon name="plus" class="size-4" />
				{i18n.t('products.new')}
			</button>
		{/snippet}
	</PageHeader>

	{#if crud.error}
		<Alert message={crud.error} onretry={() => crud.load()} />
	{/if}

	{#if categories.length === 0 || suppliers.length === 0}
		<div
			class="flex flex-wrap items-center gap-2 rounded-xl border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-800"
		>
			<Icon name="alert" class="size-4 shrink-0" />
			<span>{i18n.t('products.noFilters')}</span>
			<a href={resolve('/catalog')} class="ml-auto font-semibold underline underline-offset-2">
				{i18n.t('nav.catalog')}
			</a>
		</div>
	{/if}

	<section class="card overflow-hidden">
		<div class="border-b border-slate-100 p-4">
			<div class="flex flex-col gap-3 lg:flex-row lg:items-center">
				<div class="relative flex-1 lg:max-w-sm">
					<Icon
						name="search"
						class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-slate-500"
					/>
					<input
						type="search"
						class="input pl-9"
						placeholder={i18n.t('products.searchPlaceholder')}
						aria-label={i18n.t('common.search')}
						bind:value={crud.search}
						oninput={() => crud.onSearchInput()}
					/>
				</div>

				<div class="flex flex-wrap items-center gap-2 lg:ml-auto">
					<span class="mr-1 hidden text-xs font-medium text-slate-500 tabular-nums md:inline">
						{i18n.t('table.records', { count: crud.total })}
					</span>
					<select
						class="input w-full py-2 text-xs sm:w-auto sm:min-w-36"
						aria-label={i18n.t('products.category')}
						bind:value={categoryId}
						onchange={() => crud.load()}
					>
						<option value={null}>{i18n.t('products.category')}: {i18n.t('common.all')}</option>
						{#each categories as category (category.id)}
							<option value={category.id}>{category.name}</option>
						{/each}
					</select>

					<select
						class="input w-full py-2 text-xs sm:w-auto sm:min-w-36"
						aria-label={i18n.t('products.supplier')}
						bind:value={supplierId}
						onchange={() => crud.load()}
					>
						<option value={null}>{i18n.t('products.supplier')}: {i18n.t('common.all')}</option>
						{#each suppliers as supplier (supplier.id)}
							<option value={supplier.id}>{supplier.name}</option>
						{/each}
					</select>

					<DensityToggle />

					{#if filtersActive}
						<button type="button" class="btn btn-ghost px-2.5 py-2 text-xs" onclick={clearFilters}>
							<Icon name="close" class="size-3.5" />
							{i18n.t('common.clear')}
						</button>
					{/if}
				</div>
			</div>
		</div>

		{#if crud.loading && crud.items.length === 0}
			<div class="space-y-2 p-4">
				{#each Array(6) as _, index (index)}
					<div class="skeleton h-12 w-full"></div>
				{/each}
			</div>
		{:else if crud.items.length === 0}
			<EmptyState icon="box" title={i18n.t('products.empty')} hint={i18n.t('products.emptyHint')}>
				{#snippet action()}
					<button type="button" class="btn btn-primary" onclick={() => crud.openCreate()}>
						<Icon name="plus" class="size-4" />
						{i18n.t('products.new')}
					</button>
				{/snippet}
			</EmptyState>
		{:else}
			<div
				class="table-scroll table-sticky"
				class:table-compact={tablePrefs.density === 'compact'}
				class:opacity-60={crud.loading}
				role="region"
				aria-busy={crud.loading}
				aria-label={i18n.t('products.title')}
			>
				<table class="w-full min-w-[620px] border-collapse sm:min-w-[760px]">
					<thead class="bg-slate-50/80">
						<tr>
							<th class="table-th w-10 pr-0">
								<SelectBox
									checked={crud.allSelected}
									indeterminate={crud.someSelected}
									label={i18n.t('table.selectAll')}
									onchange={() => crud.toggleAll()}
								/>
							</th>
							<SortTh
								label={i18n.t('products.table.product')}
								field="name"
								sort={crud.currentSortField}
								dir={crud.sortDir}
								onsort={(field) => crud.toggleSort(field)}
							/>
							<th class="table-th hidden sm:table-cell">{i18n.t('products.category')}</th>
							<th class="table-th hidden lg:table-cell">{i18n.t('products.supplier')}</th>
							<SortTh
								label={i18n.t('products.table.price')}
								field="price"
								sort={crud.currentSortField}
								dir={crud.sortDir}
								onsort={(field) => crud.toggleSort(field)}
								align="right"
							/>
							<SortTh
								label={i18n.t('products.table.stock')}
								field="stock"
								sort={crud.currentSortField}
								dir={crud.sortDir}
								onsort={(field) => crud.toggleSort(field)}
								align="center"
							/>
							<th class="table-th text-right">{i18n.t('common.actions')}</th>
						</tr>
					</thead>
					<tbody class="divide-y divide-slate-100">
						{#each crud.items as product, index (product.id)}
							<tr
								class="table-row transition-colors duration-150 hover:bg-brand-50/50"
								style="--row: {index}"
								data-selected={crud.selected.includes(product.id)}
							>
								<td class="table-td w-10 pr-0">
									<SelectBox
										checked={crud.selected.includes(product.id)}
										label={i18n.t('table.selectRow', { name: product.name })}
										onchange={() => crud.toggleRow(product.id)}
									/>
								</td>
								<td class="table-td">
									<p class="font-medium text-slate-900">{product.name}</p>
									<p class="mt-0.5 font-mono text-xs text-slate-500">{product.barcode}</p>
								</td>
								<td class="table-td hidden sm:table-cell">
									<span class="chip">{product.category_name}</span>
								</td>
								<td class="table-td hidden text-slate-600 lg:table-cell">{product.supplier_name}</td
								>
								<td class="table-td text-right font-semibold text-slate-900">
									{formatMoney(product.price_minor, moneyMeta(product), i18n.locale)}
									<span class="ml-1 text-[11px] font-medium text-slate-500">{product.currency}</span
									>
								</td>
								<td class="table-td text-center">
									<span
										class="inline-flex rounded-full px-2.5 py-1 text-xs font-semibold ring-1 ring-inset {stockTone(
											product.stock
										)}"
									>
										{product.stock}
									</span>
								</td>
								<td class="table-td">
									<div class="flex items-center justify-end gap-1">
										<button
											type="button"
											class="btn-icon"
											title={i18n.t('common.edit')}
											aria-label={`${i18n.t('common.edit')}: ${product.name}`}
											onclick={() => openProduct(product)}
										>
											<Icon name="edit" class="size-4" />
										</button>
										<button
											type="button"
											class="btn-icon hover:bg-rose-50 hover:text-rose-600"
											title={i18n.t('common.delete')}
											aria-label={`${i18n.t('common.delete')}: ${product.name}`}
											onclick={() => (crud.deleteTarget = product)}
										>
											<Icon name="trash" class="size-4" />
										</button>
									</div>
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>

			<Pagination
				page={crud.currentPage}
				perPage={tablePrefs.pageSize}
				total={crud.total}
				onpage={(next) => {
					crud.currentPage = next;
					crud.load();
				}}
				onperpage={(size) => {
					tablePrefs.setPageSize(size);
					crud.currentPage = 1;
					crud.load();
				}}
			/>
		{/if}
	</section>
</div>

<Modal
	open={crud.modalOpen}
	title={crud.editing ? i18n.t('products.editTitle') : i18n.t('products.createTitle')}
	onclose={() => crud.closeModal()}
>
	<form
		id="product-form"
		class="space-y-4"
		onsubmit={(event) =>
			crud.submit(
				event,
				() => 'products.created',
				() => 'products.updated'
			)}
		novalidate
	>
		<TextField
			label={i18n.t('products.form.name')}
			placeholder="Milk 1L"
			bind:value={crud.form.name}
			error={crud.fieldErrors.name}
			hint={i18n.t('products.nameHint')}
			required
			maxlength={FIELD_LIMITS.name}
		/>

		<div class="grid gap-4 sm:grid-cols-2">
			<TextField
				label={i18n.t('products.form.barcode')}
				placeholder="8690000000018"
				bind:value={crud.form.barcode}
				error={crud.fieldErrors.barcode}
				hint="6–32 digits"
				inputmode="numeric"
				required
			/>
			<TextField
				label={i18n.t('products.form.price', { currency: formCurrency.code })}
				placeholder={formatMoneyInput(2499, formCurrency.minor_unit)}
				bind:value={crud.form.price}
				error={crud.fieldErrors.price}
				inputmode="decimal"
				required
			/>
			<div>
				<label class="label" for="product-currency">
					{i18n.t('products.form.currency')}<span class="text-rose-500">*</span>
				</label>
				<select
					id="product-currency"
					class="input"
					class:input-error={crud.fieldErrors.currency}
					bind:value={crud.form.currency}
				>
					{#each currencyOptions as row (row.code)}
						<option value={row.code}>{row.code} — {row.name} ({row.symbol})</option>
					{/each}
				</select>
				<p class="mt-1.5 text-xs text-slate-500">
					{i18n.t('products.form.currencyHint', { digits: formCurrency.minor_unit })}
				</p>
			</div>
			<TextField
				label={i18n.t('products.form.stock')}
				placeholder="0"
				bind:value={crud.form.stock}
				error={crud.fieldErrors.stock}
				inputmode="numeric"
				required
			/>
		</div>

		<div class="grid gap-4 sm:grid-cols-2">
			<div>
				<label class="label" for="product-category">
					{i18n.t('products.form.category')}<span class="text-rose-500">*</span>
				</label>
				<select
					id="product-category"
					class="input"
					class:input-error={crud.fieldErrors.category_id}
					bind:value={crud.form.category_id}
				>
					<option value={null}>{i18n.t('products.selectCategory')}</option>
					{#each categories as category (category.id)}
						<option value={category.id}>{category.name}</option>
					{/each}
				</select>
				{#if crud.fieldErrors.category_id}
					<p class="mt-1.5 text-xs font-medium text-rose-600">
						{i18n.message(crud.fieldErrors.category_id)}
					</p>
				{/if}
			</div>

			<div>
				<label class="label" for="product-supplier">
					{i18n.t('products.form.supplier')}<span class="text-rose-500">*</span>
				</label>
				<select
					id="product-supplier"
					class="input"
					class:input-error={crud.fieldErrors.supplier_id}
					bind:value={crud.form.supplier_id}
				>
					<option value={null}>{i18n.t('products.selectSupplier')}</option>
					{#each suppliers as supplier (supplier.id)}
						<option value={supplier.id}>{supplier.name}</option>
					{/each}
				</select>
				{#if crud.fieldErrors.supplier_id}
					<p class="mt-1.5 text-xs font-medium text-rose-600">
						{i18n.message(crud.fieldErrors.supplier_id)}
					</p>
				{/if}
			</div>
		</div>

		<div class="flex justify-end gap-2 pt-2">
			<button
				type="button"
				class="btn btn-secondary"
				onclick={() => crud.closeModal()}
				disabled={crud.saving}
			>
				{i18n.t('common.cancel')}
			</button>
			<button type="submit" class="btn btn-primary" disabled={crud.saving}>
				{#if crud.saving}
					<Icon name="refresh" class="size-4 animate-spin" />
					{i18n.t('common.saving')}
				{:else}
					<Icon name="check" class="size-4" />
					{crud.editing ? i18n.t('common.save') : i18n.t('common.create')}
				{/if}
			</button>
		</div>
	</form>
</Modal>

<ConfirmDelete
	open={crud.deleteTarget !== null}
	title={i18n.t('products.deleteTitle')}
	message={i18n.t('products.deleteMessage', { name: crud.deleteTarget?.name ?? '' })}
	busy={crud.deleting}
	onclose={() => (crud.deleteTarget = null)}
	onconfirm={() => crud.confirmDelete()}
/>

<BulkBar count={crud.selected.length} onclear={() => (crud.selected = [])}>
	<button
		type="button"
		class="bulk-btn bulk-btn-danger"
		disabled={crud.bulkBusy}
		onclick={() => (crud.bulkDeleteOpen = true)}
	>
		{#if crud.bulkBusy}
			<Icon name="refresh" class="size-3.5 animate-spin" />
		{:else}
			<Icon name="trash" class="size-3.5" />
		{/if}
		{i18n.t('bulk.delete')}
	</button>
</BulkBar>

<ConfirmDelete
	open={crud.bulkDeleteOpen}
	title={i18n.t('bulk.deleteTitle')}
	message={i18n.t('bulk.deleteMessage', { count: crud.selected.length })}
	busy={crud.bulkBusy}
	onclose={() => (crud.bulkDeleteOpen = false)}
	onconfirm={() => crud.confirmBulkDelete()}
/>
