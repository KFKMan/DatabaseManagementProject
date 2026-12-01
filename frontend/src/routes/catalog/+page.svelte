<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api';
	import { FIELD_LIMITS, SEARCH_DEBOUNCE_MS } from '#lib/constants';
	import { describeProblem, fieldProblem } from '#lib/problems';
	import Alert from '#lib/components/Alert.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import Modal from '#lib/components/Modal.svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import { i18n } from '#lib/i18n.svelte';
	import { tablePrefs } from '#lib/table-prefs.svelte';
	import Pagination from '#lib/components/Pagination.svelte';
	import { toasts } from '#lib/toast.svelte';
	import type { Category, Supplier } from '#lib/types';
	import {
		hasErrors,
		validateCategoryForm,
		validateSupplierForm,
		type CategoryFormValues,
		type FieldErrors,
		type SupplierFormValues
	} from '#lib/validation';

	let categories = $state<Category[]>([]);
	let suppliers = $state<Supplier[]>([]);
	// Server-side pagination for both tables, sharing the user's page size.
	let categoryPage = $state(1);
	let categoryTotal = $state(0);
	let supplierPage = $state(1);
	let supplierTotal = $state(0);
	let loading = $state(true);
	let error = $state<string | null>(null);

	// Live search + sorting for both tables — debounced so typing stays
	// smooth and the API only sees settled queries.
	let categorySearch = $state('');
	let categorySort = $state<'name' | 'name_desc' | 'products_asc' | 'products_desc'>('name');
	let supplierSearch = $state('');
	let supplierSort = $state<'name' | 'name_desc' | 'products_asc' | 'products_desc'>('name');
	let categoryTimer: ReturnType<typeof setTimeout> | undefined;
	let supplierTimer: ReturnType<typeof setTimeout> | undefined;

	const SORT_OPTIONS = ['name', 'name_desc', 'products_asc', 'products_desc'] as const;

	let categoryOpen = $state(false);
	let editingCategory = $state<Category | null>(null);
	let categoryForm = $state<CategoryFormValues>({ name: '', description: '' });
	let categoryErrors = $state<FieldErrors>({});
	let categorySaving = $state(false);
	let categoryDelete = $state<Category | null>(null);
	let categoryDeleting = $state(false);

	let supplierOpen = $state(false);
	let editingSupplier = $state<Supplier | null>(null);
	let supplierForm = $state<SupplierFormValues>({
		name: '',
		contact_person: '',
		phone: '',
		email: '',
		address: ''
	});
	let supplierErrors = $state<FieldErrors>({});
	let supplierSaving = $state(false);
	let supplierDelete = $state<Supplier | null>(null);
	let supplierDeleting = $state(false);

	/** Only the newest request may write state (see the debounced searches). */
	let loadToken = 0;

	async function load(): Promise<void> {
		const token = ++loadToken;
		loading = true;
		error = null;
		try {
			const [categoryRows, supplierRows] = await Promise.all([
				api.categories({
					search: categorySearch.trim() || undefined,
					sort: categorySort,
					page: categoryPage,
					per_page: tablePrefs.pageSize
				}),
				api.suppliers({
					search: supplierSearch.trim() || undefined,
					sort: supplierSort,
					page: supplierPage,
					per_page: tablePrefs.pageSize
				})
			]);
			if (token !== loadToken) return;
			categories = categoryRows.items ?? [];
			categoryTotal = categoryRows.total ?? 0;
			suppliers = supplierRows.items ?? [];
			supplierTotal = supplierRows.total ?? 0;
		} catch (cause) {
			if (token !== loadToken) return;
			error = describeProblem(cause);
		} finally {
			if (token === loadToken) loading = false;
		}
	}

	function onCategorySearchInput(): void {
		categoryPage = 1;
		clearTimeout(categoryTimer);
		categoryTimer = setTimeout(load, SEARCH_DEBOUNCE_MS);
	}

	function onSupplierSearchInput(): void {
		supplierPage = 1;
		clearTimeout(supplierTimer);
		supplierTimer = setTimeout(load, SEARCH_DEBOUNCE_MS);
	}

	function onCategorySortChange(value: string): void {
		categorySort = value as typeof categorySort;
		categoryPage = 1;
		load();
	}

	function onSupplierSortChange(value: string): void {
		supplierSort = value as typeof supplierSort;
		supplierPage = 1;
		load();
	}

	function clearCategoryFilters(): void {
		clearTimeout(categoryTimer);
		categorySearch = '';
		categorySort = 'name';
		categoryPage = 1;
		load();
	}

	function clearSupplierFilters(): void {
		clearTimeout(supplierTimer);
		supplierSearch = '';
		supplierSort = 'name';
		supplierPage = 1;
		load();
	}

	function gotoCategoryPage(next: number): void {
		categoryPage = next;
		load();
	}

	function gotoSupplierPage(next: number): void {
		supplierPage = next;
		load();
	}

	async function openCategoryModal(category?: Category): Promise<void> {
		editingCategory = category ?? null;
		categoryForm = category
			? { name: category.name, description: category.description }
			: { name: '', description: '' };
		categoryErrors = {};
		categoryOpen = true;
		if (!category) return;

		try {
			const fresh = await api.category(category.id);
			if (!categoryOpen || editingCategory?.id !== category.id) return;
			editingCategory = fresh;
			categoryForm = { name: fresh.name, description: fresh.description };
		} catch {
			// The list row is still a valid snapshot to edit.
		}
	}

	async function openSupplierModal(supplier?: Supplier): Promise<void> {
		editingSupplier = supplier ?? null;
		supplierForm = supplier
			? {
					name: supplier.name,
					contact_person: supplier.contact_person,
					phone: supplier.phone,
					email: supplier.email,
					address: supplier.address
				}
			: { name: '', contact_person: '', phone: '', email: '', address: '' };
		supplierErrors = {};
		supplierOpen = true;
		if (!supplier) return;

		try {
			const fresh = await api.supplier(supplier.id);
			if (!supplierOpen || editingSupplier?.id !== supplier.id) return;
			editingSupplier = fresh;
			supplierForm = {
				name: fresh.name,
				contact_person: fresh.contact_person,
				phone: fresh.phone,
				email: fresh.email,
				address: fresh.address
			};
		} catch {
			// The list row is still a valid snapshot to edit.
		}
	}

	async function saveCategory(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		const errors = validateCategoryForm(categoryForm);
		categoryErrors = errors;
		if (hasErrors(errors)) {
			toasts.error(i18n.t('validation.fixErrors'));
			return;
		}

		categorySaving = true;
		try {
			const payload = {
				name: categoryForm.name.trim(),
				description: categoryForm.description.trim()
			};
			if (editingCategory) {
				await api.updateCategory(editingCategory.id, payload);
				toasts.success(i18n.t('catalog.updated'));
			} else {
				await api.createCategory(payload);
				toasts.success(i18n.t('catalog.created'));
			}
			categoryOpen = false;
			await load();
		} catch (cause) {
			const field = fieldProblem(cause);
			if (field) categoryErrors = { ...categoryErrors, [field.field]: field.message };
			toasts.error(describeProblem(cause));
		} finally {
			categorySaving = false;
		}
	}

	async function saveSupplier(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		const errors = validateSupplierForm(supplierForm);
		supplierErrors = errors;
		if (hasErrors(errors)) {
			toasts.error(i18n.t('validation.fixErrors'));
			return;
		}

		supplierSaving = true;
		try {
			const payload = {
				name: supplierForm.name.trim(),
				contact_person: supplierForm.contact_person.trim(),
				phone: supplierForm.phone.trim(),
				email: supplierForm.email.trim(),
				address: supplierForm.address.trim()
			};
			if (editingSupplier) {
				await api.updateSupplier(editingSupplier.id, payload);
				toasts.success(i18n.t('catalog.updated'));
			} else {
				await api.createSupplier(payload);
				toasts.success(i18n.t('catalog.created'));
			}
			supplierOpen = false;
			await load();
		} catch (cause) {
			const field = fieldProblem(cause);
			if (field) supplierErrors = { ...supplierErrors, [field.field]: field.message };
			toasts.error(describeProblem(cause));
		} finally {
			supplierSaving = false;
		}
	}

	async function confirmCategoryDelete(): Promise<void> {
		const category = categoryDelete;
		if (!category) return;
		categoryDeleting = true;
		try {
			await api.deleteCategory(category.id);
			categoryDelete = null;
			toasts.success(i18n.t('catalog.deleted'));
			// The last row of a page is gone: step back so the table is not empty.
			if (categories.length === 1 && categoryPage > 1) categoryPage -= 1;
			await load();
		} catch (cause) {
			toasts.error(describeProblem(cause));
		} finally {
			categoryDeleting = false;
		}
	}

	async function confirmSupplierDelete(): Promise<void> {
		const supplier = supplierDelete;
		if (!supplier) return;
		supplierDeleting = true;
		try {
			await api.deleteSupplier(supplier.id);
			supplierDelete = null;
			toasts.success(i18n.t('catalog.deleted'));
			if (suppliers.length === 1 && supplierPage > 1) supplierPage -= 1;
			await load();
		} catch (cause) {
			toasts.error(describeProblem(cause));
		} finally {
			supplierDeleting = false;
		}
	}

	onMount(load);
</script>

<div class="animate-fade-up space-y-5">
	<PageHeader title={i18n.t('catalog.title')} subtitle={i18n.t('catalog.subtitle')}>
		{#snippet actions()}
			<a href={resolve('/products')} class="btn btn-secondary">
				<Icon name="box" class="size-4" />
				{i18n.t('nav.catalogue')}
			</a>
		{/snippet}
	</PageHeader>

	{#if error}
		<Alert message={error} onretry={load} />
	{/if}

	<div class="grid gap-6 lg:grid-cols-2">
		<section class="card overflow-hidden">
			<div class="flex items-center justify-between gap-3 border-b border-slate-100 px-5 py-4">
				<div class="flex items-center gap-2">
					<span class="grid size-8 place-items-center rounded-lg bg-sky-100 text-sky-700">
						<Icon name="tag" class="size-4" />
					</span>
					<h3 class="text-sm font-semibold text-slate-900">{i18n.t('catalog.categories')}</h3>
					<span class="chip">{categoryTotal}</span>
				</div>
				<button
					type="button"
					class="btn btn-secondary px-3 py-1.5 text-xs"
					onclick={() => openCategoryModal()}
				>
					<Icon name="plus" class="size-3.5" />
					{i18n.t('catalog.newCategory')}
				</button>
			</div>

			<div
				class="flex flex-wrap items-center gap-2 border-b border-slate-100 bg-slate-50/60 px-5 py-2.5"
			>
				<div class="relative min-w-0 flex-1 sm:max-w-56">
					<Icon
						name="search"
						class="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-slate-400"
					/>
					<input
						type="search"
						class="input py-1.5 pl-8 text-xs"
						placeholder={i18n.t('catalog.searchCategories')}
						aria-label={i18n.t('catalog.searchCategories')}
						bind:value={categorySearch}
						oninput={onCategorySearchInput}
					/>
				</div>
				<select
					class="input w-auto py-1.5 text-xs"
					aria-label={i18n.t('table.sortBy', { column: i18n.t('catalog.categories') })}
					bind:value={categorySort}
					onchange={(event) => onCategorySortChange(event.currentTarget.value)}
				>
					{#each SORT_OPTIONS as option (option)}
						<option value={option}>{i18n.t(`catalog.sort.${option}`)}</option>
					{/each}
				</select>
				{#if categorySearch.trim() !== '' || categorySort !== 'name'}
					<button
						type="button"
						class="btn-icon size-7"
						title={i18n.t('common.clearFilters')}
						aria-label={i18n.t('common.clearFilters')}
						onclick={clearCategoryFilters}
					>
						<Icon name="close" class="size-3.5" />
					</button>
				{/if}
			</div>

			{#if loading && categories.length === 0}
				<div class="space-y-2 p-4">
					{#each Array(3) as _, index (index)}
						<div class="skeleton h-14 w-full"></div>
					{/each}
				</div>
			{:else if categories.length === 0}
				<EmptyState
					icon="tag"
					title={i18n.t(categorySearch.trim() !== '' ? 'common.noResults' : 'catalog.noCategories')}
				>
					{#snippet action()}
						{#if categorySearch.trim() !== ''}
							<button type="button" class="btn btn-secondary" onclick={clearCategoryFilters}>
								{i18n.t('common.clearFilters')}
							</button>
						{:else}
							<button type="button" class="btn btn-primary" onclick={() => openCategoryModal()}>
								<Icon name="plus" class="size-4" />
								{i18n.t('catalog.newCategory')}
							</button>
						{/if}
					{/snippet}
				</EmptyState>
			{:else}
				<ul class="divide-y divide-slate-100">
					{#each categories as category (category.id)}
						<li class="flex items-start gap-3 px-5 py-4">
							<div class="min-w-0 flex-1">
								<div class="flex flex-wrap items-center gap-2">
									<p class="font-medium text-slate-900">{category.name}</p>
									<span class="chip">
										{i18n.t('catalog.productsCount', { count: category.product_count })}
									</span>
								</div>
								<p class="mt-1 text-sm text-slate-500">{category.description}</p>
							</div>
							<div class="flex shrink-0 items-center gap-1">
								<button
									type="button"
									class="btn-icon"
									title={i18n.t('common.edit')}
									aria-label={`${i18n.t('common.edit')}: ${category.name}`}
									onclick={() => openCategoryModal(category)}
								>
									<Icon name="edit" class="size-4" />
								</button>
								<button
									type="button"
									class="btn-icon hover:bg-rose-50 hover:text-rose-600"
									title={i18n.t('common.delete')}
									aria-label={`${i18n.t('common.delete')}: ${category.name}`}
									onclick={() => (categoryDelete = category)}
								>
									<Icon name="trash" class="size-4" />
								</button>
							</div>
						</li>
					{/each}
				</ul>
			{/if}

			<Pagination
				page={categoryPage}
				perPage={tablePrefs.pageSize}
				total={categoryTotal}
				onpage={gotoCategoryPage}
				onperpage={(size) => {
					tablePrefs.setPageSize(size);
					categoryPage = 1;
					load();
				}}
			/>
		</section>

		<section class="card overflow-hidden">
			<div class="flex items-center justify-between gap-3 border-b border-slate-100 px-5 py-4">
				<div class="flex items-center gap-2">
					<span class="grid size-8 place-items-center rounded-lg bg-violet-100 text-violet-700">
						<Icon name="store" class="size-4" />
					</span>
					<h3 class="text-sm font-semibold text-slate-900">{i18n.t('catalog.suppliers')}</h3>
					<span class="chip">{supplierTotal}</span>
				</div>
				<button
					type="button"
					class="btn btn-secondary px-3 py-1.5 text-xs"
					onclick={() => openSupplierModal()}
				>
					<Icon name="plus" class="size-3.5" />
					{i18n.t('catalog.newSupplier')}
				</button>
			</div>

			<div
				class="flex flex-wrap items-center gap-2 border-b border-slate-100 bg-slate-50/60 px-5 py-2.5"
			>
				<div class="relative min-w-0 flex-1 sm:max-w-56">
					<Icon
						name="search"
						class="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-slate-400"
					/>
					<input
						type="search"
						class="input py-1.5 pl-8 text-xs"
						placeholder={i18n.t('catalog.searchSuppliers')}
						aria-label={i18n.t('catalog.searchSuppliers')}
						bind:value={supplierSearch}
						oninput={onSupplierSearchInput}
					/>
				</div>
				<select
					class="input w-auto py-1.5 text-xs"
					aria-label={i18n.t('table.sortBy', { column: i18n.t('catalog.suppliers') })}
					bind:value={supplierSort}
					onchange={(event) => onSupplierSortChange(event.currentTarget.value)}
				>
					{#each SORT_OPTIONS as option (option)}
						<option value={option}>{i18n.t(`catalog.sort.${option}`)}</option>
					{/each}
				</select>
				{#if supplierSearch.trim() !== '' || supplierSort !== 'name'}
					<button
						type="button"
						class="btn-icon size-7"
						title={i18n.t('common.clearFilters')}
						aria-label={i18n.t('common.clearFilters')}
						onclick={clearSupplierFilters}
					>
						<Icon name="close" class="size-3.5" />
					</button>
				{/if}
			</div>

			{#if loading && suppliers.length === 0}
				<div class="space-y-2 p-4">
					{#each Array(3) as _, index (index)}
						<div class="skeleton h-16 w-full"></div>
					{/each}
				</div>
			{:else if suppliers.length === 0}
				<EmptyState
					icon="store"
					title={i18n.t(supplierSearch.trim() !== '' ? 'common.noResults' : 'catalog.noSuppliers')}
				>
					{#snippet action()}
						{#if supplierSearch.trim() !== ''}
							<button type="button" class="btn btn-secondary" onclick={clearSupplierFilters}>
								{i18n.t('common.clearFilters')}
							</button>
						{:else}
							<button type="button" class="btn btn-primary" onclick={() => openSupplierModal()}>
								<Icon name="plus" class="size-4" />
								{i18n.t('catalog.newSupplier')}
							</button>
						{/if}
					{/snippet}
				</EmptyState>
			{:else}
				<ul class="divide-y divide-slate-100">
					{#each suppliers as supplier (supplier.id)}
						<li class="flex items-start gap-3 px-5 py-4">
							<div class="min-w-0 flex-1">
								<div class="flex flex-wrap items-center gap-2">
									<p class="font-medium text-slate-900">{supplier.name}</p>
									<span class="chip">
										{i18n.t('catalog.productsCount', { count: supplier.product_count })}
									</span>
								</div>
								<p class="mt-1 text-sm text-slate-500">
									{supplier.contact_person} · {supplier.phone}
								</p>
								<p class="truncate text-xs text-slate-500">
									{supplier.email} · {supplier.address}
								</p>
							</div>
							<div class="flex shrink-0 items-center gap-1">
								<button
									type="button"
									class="btn-icon"
									title={i18n.t('common.edit')}
									aria-label={`${i18n.t('common.edit')}: ${supplier.name}`}
									onclick={() => openSupplierModal(supplier)}
								>
									<Icon name="edit" class="size-4" />
								</button>
								<button
									type="button"
									class="btn-icon hover:bg-rose-50 hover:text-rose-600"
									title={i18n.t('common.delete')}
									aria-label={`${i18n.t('common.delete')}: ${supplier.name}`}
									onclick={() => (supplierDelete = supplier)}
								>
									<Icon name="trash" class="size-4" />
								</button>
							</div>
						</li>
					{/each}
				</ul>
			{/if}

			<Pagination
				page={supplierPage}
				perPage={tablePrefs.pageSize}
				total={supplierTotal}
				onpage={gotoSupplierPage}
				onperpage={(size) => {
					tablePrefs.setPageSize(size);
					supplierPage = 1;
					load();
				}}
			/>
		</section>
	</div>
</div>

<!-- Category form -->
<Modal
	open={categoryOpen}
	title={editingCategory ? i18n.t('catalog.editCategory') : i18n.t('catalog.newCategory')}
	onclose={() => !categorySaving && (categoryOpen = false)}
>
	<form class="space-y-4" onsubmit={saveCategory} novalidate>
		<TextField
			label={i18n.t('catalog.form.name')}
			bind:value={categoryForm.name}
			error={categoryErrors.name}
			maxlength={FIELD_LIMITS.name}
			required
		/>
		<div>
			<label class="label" for="category-description">
				{i18n.t('catalog.form.description')}<span class="text-rose-500">*</span>
			</label>
			<textarea
				id="category-description"
				class="input min-h-24 resize-y"
				class:input-error={categoryErrors.description}
				maxlength={FIELD_LIMITS.description}
				bind:value={categoryForm.description}></textarea>
			{#if categoryErrors.description}
				<p class="mt-1.5 text-xs font-medium text-rose-600">
					{i18n.message(categoryErrors.description)}
				</p>
			{/if}
		</div>
		<div class="flex justify-end gap-2 pt-2">
			<button
				type="button"
				class="btn btn-secondary"
				onclick={() => (categoryOpen = false)}
				disabled={categorySaving}
			>
				{i18n.t('common.cancel')}
			</button>
			<button type="submit" class="btn btn-primary" disabled={categorySaving}>
				{#if categorySaving}
					<Icon name="refresh" class="size-4 animate-spin" />
					{i18n.t('common.saving')}
				{:else}
					<Icon name="check" class="size-4" />
					{editingCategory ? i18n.t('common.save') : i18n.t('common.create')}
				{/if}
			</button>
		</div>
	</form>
</Modal>

<!-- Supplier form -->
<Modal
	open={supplierOpen}
	title={editingSupplier ? i18n.t('catalog.editSupplier') : i18n.t('catalog.newSupplier')}
	size="lg"
	onclose={() => !supplierSaving && (supplierOpen = false)}
>
	<form class="space-y-4" onsubmit={saveSupplier} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<TextField
				label={i18n.t('catalog.form.name')}
				bind:value={supplierForm.name}
				error={supplierErrors.name}
				maxlength={FIELD_LIMITS.name}
				required
			/>
			<TextField
				label={i18n.t('catalog.form.contact')}
				bind:value={supplierForm.contact_person}
				error={supplierErrors.contact_person}
				maxlength={FIELD_LIMITS.name}
				required
			/>
			<TextField
				label={i18n.t('catalog.form.phone')}
				type="tel"
				placeholder="+90 555 010 20 30"
				bind:value={supplierForm.phone}
				error={supplierErrors.phone}
				required
			/>
			<TextField
				label={i18n.t('catalog.form.email')}
				type="email"
				placeholder="name@domain.tld"
				bind:value={supplierForm.email}
				error={supplierErrors.email}
				required
			/>
		</div>
		<TextField
			label={i18n.t('catalog.form.address')}
			bind:value={supplierForm.address}
			error={supplierErrors.address}
			maxlength={FIELD_LIMITS.address}
			required
		/>
		<div class="flex justify-end gap-2 pt-2">
			<button
				type="button"
				class="btn btn-secondary"
				onclick={() => (supplierOpen = false)}
				disabled={supplierSaving}
			>
				{i18n.t('common.cancel')}
			</button>
			<button type="submit" class="btn btn-primary" disabled={supplierSaving}>
				{#if supplierSaving}
					<Icon name="refresh" class="size-4 animate-spin" />
					{i18n.t('common.saving')}
				{:else}
					<Icon name="check" class="size-4" />
					{editingSupplier ? i18n.t('common.save') : i18n.t('common.create')}
				{/if}
			</button>
		</div>
	</form>
</Modal>

<!-- Category delete -->
<Modal
	open={categoryDelete !== null}
	title={i18n.t('catalog.deleteCategoryTitle')}
	size="sm"
	onclose={() => !categoryDeleting && (categoryDelete = null)}
>
	<p class="text-sm leading-relaxed text-slate-600">
		{i18n.t('catalog.deleteCategoryMessage', { name: categoryDelete?.name ?? '' })}
	</p>
	<p class="mt-2 text-xs text-slate-500">{i18n.t('catalog.restrictHint')}</p>
	{#snippet footer()}
		<div class="flex justify-end gap-2">
			<button
				type="button"
				class="btn btn-secondary"
				disabled={categoryDeleting}
				onclick={() => (categoryDelete = null)}
			>
				{i18n.t('common.cancel')}
			</button>
			<button
				type="button"
				class="btn btn-danger"
				disabled={categoryDeleting}
				onclick={confirmCategoryDelete}
			>
				{#if categoryDeleting}
					<Icon name="refresh" class="size-4 animate-spin" />
					{i18n.t('common.deleting')}
				{:else}
					<Icon name="trash" class="size-4" />
					{i18n.t('common.delete')}
				{/if}
			</button>
		</div>
	{/snippet}
</Modal>

<!-- Supplier delete -->
<Modal
	open={supplierDelete !== null}
	title={i18n.t('catalog.deleteSupplierTitle')}
	size="sm"
	onclose={() => !supplierDeleting && (supplierDelete = null)}
>
	<p class="text-sm leading-relaxed text-slate-600">
		{i18n.t('catalog.deleteSupplierMessage', { name: supplierDelete?.name ?? '' })}
	</p>
	<p class="mt-2 text-xs text-slate-500">{i18n.t('catalog.restrictHint')}</p>
	{#snippet footer()}
		<div class="flex justify-end gap-2">
			<button
				type="button"
				class="btn btn-secondary"
				disabled={supplierDeleting}
				onclick={() => (supplierDelete = null)}
			>
				{i18n.t('common.cancel')}
			</button>
			<button
				type="button"
				class="btn btn-danger"
				disabled={supplierDeleting}
				onclick={confirmSupplierDelete}
			>
				{#if supplierDeleting}
					<Icon name="refresh" class="size-4 animate-spin" />
					{i18n.t('common.deleting')}
				{:else}
					<Icon name="trash" class="size-4" />
					{i18n.t('common.delete')}
				{/if}
			</button>
		</div>
	{/snippet}
</Modal>
