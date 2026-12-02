/**
 * Client-side validation, written with **Zod** schemas instead of a pile of
 * hand-rolled `if` statements. Every rule mirrors
 * `backend/crates/server/src/validate.rs`: the browser blocks bad input first,
 * the API re-checks it, and database CHECK constraints are the last line of
 * defence.
 *
 * Messages are translation keys, so EN and TR stay in sync, and every schema
 * doubles as the parser that turns raw form strings into the typed payload the
 * API expects (for example `"24.99"` → `price_minor: 2499`).
 */
import { z } from 'zod';
import { FIELD_LIMITS } from './constants';
import type { TranslationKey } from './i18n.svelte';
import { formatMoneyInput, parseMoneyInput } from './format';
import type { OrderInput, ProductInput } from './types';

export type FieldErrors<F extends string = string> = Partial<Record<F, string>>;

/** Largest price the API accepts, in minor units (99 999 999.99). */
export const PRICE_MINOR_MAX = 9_999_999_999;
/** Largest stock count and order quantity the API accepts. */
export const STOCK_MAX = 9_999_999;
export const QUANTITY_MAX = 10_000;

// ---------------------------------------------------------------------------
// Shared field schemas
// ---------------------------------------------------------------------------

const NAME_PATTERN = /^[\p{L}][\p{L}\p{M}0-9 .()'/-]*$/u;
const DIGITS_ONLY = /^[\p{N}\s]+$/u;
const TEXT_PATTERN = /^[\p{L}\p{M}0-9][\p{L}\p{M}0-9 .,()'/:@#&+-]*$/u;
const EMAIL_PATTERN =
	/^[a-z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+$/i;
const PHONE_PATTERN = /^\+?[0-9 ()-]{7,20}$/;
const BARCODE_PATTERN = /^[0-9]{6,32}$/;

/** Trim once, then apply the checks in the same order as the Rust backend. */
const trimmed = z.string().transform((value) => value.trim());

const nameField = trimmed.pipe(
	z
		.string()
		.min(1, 'validation.required')
		.max(FIELD_LIMITS.name, 'validation.nameTooLong')
		.refine((value) => !DIGITS_ONLY.test(value), 'validation.nameDigits')
		.regex(NAME_PATTERN, 'validation.nameInvalid')
);

const emailField = trimmed.pipe(
	z
		.string()
		.min(1, 'validation.required')
		.regex(EMAIL_PATTERN, 'validation.emailInvalid')
		.transform((value) => value.toLowerCase())
);

const phoneField = trimmed.pipe(
	z
		.string()
		.min(1, 'validation.required')
		.regex(PHONE_PATTERN, 'validation.phoneInvalid')
		.refine((value) => value.replace(/\D/g, '').length >= 5, 'validation.phoneInvalid')
);

const barcodeField = trimmed.pipe(
	z.string().min(1, 'validation.required').regex(BARCODE_PATTERN, 'validation.barcodeInvalid')
);

/** Free text with the column's own cap (addresses 255, descriptions 500). */
export function textField(max: number) {
	return trimmed.pipe(
		z
			.string()
			.min(1, 'validation.required')
			.max(max, 'validation.textTooLong')
			.regex(TEXT_PATTERN, 'validation.textInvalid')
	);
}

/**
 * Whole number from an `<input>` string: digits only, then a range check.
 * The digit message is a parameter because the hint differs per field
 * ("stock must be a whole number" vs "quantity too large").
 */
function integerField(message: TranslationKey) {
	return z
		.string()
		.min(1, 'validation.required')
		.regex(/^[0-9]{1,9}$/, message)
		.transform(Number);
}

const stockField = trimmed
	.pipe(integerField('validation.stockInvalid'))
	.pipe(
		z.number().int().min(0, 'validation.stockInvalid').max(STOCK_MAX, 'validation.stockInvalid')
	);

/**
 * `type="number"` inputs bind a real number once Svelte coerces the DOM
 * value, so the quantity schema must accept both shapes. Everything is
 * normalised to its string form before the digit/range checks run. The digit
 * check owns its own message (`wholeNumber`): "stock" would be the wrong
 * hint for a quantity box.
 */
const quantityField = z.preprocess(
	(value) => (typeof value === 'number' ? String(value) : value),
	trimmed
		.pipe(integerField('validation.wholeNumber'))
		.pipe(
			z
				.number()
				.int()
				.min(1, 'validation.quantityInvalid')
				.max(QUANTITY_MAX, 'validation.quantityTooLarge')
		)
);

/**
 * Money input: typed as a decimal string, stored and sent as integer minor
 * units. The conversion is integer-only (`parseMoneyInput`), so `"24.99"`
 * becomes exactly `2499` — no float ever touches a price.
 */
export function priceField(minorUnit: number) {
	const parse = (value: string) => parseMoneyInput(value, minorUnit);
	return trimmed.pipe(
		z
			.string()
			.min(1, 'validation.required')
			.refine((value) => parse(value) !== null, 'validation.priceInvalid')
			.refine((value) => {
				const minor = parse(value);
				return minor === null || minor > 0;
			}, 'validation.pricePositive')
			.refine((value) => {
				const minor = parse(value);
				return minor === null || minor <= PRICE_MINOR_MAX;
			}, 'validation.priceTooLarge')
			.transform((value) => parse(value) ?? 0)
	);
}

/** A `<select>` bound to `number | null`. */
const selectField = z
	.number({ error: 'validation.selectRequired' })
	.int('validation.selectRequired')
	.positive('validation.selectRequired');

// ---------------------------------------------------------------------------
// Field-level validators (kept as small functions for inline hints)
// ---------------------------------------------------------------------------

/** First Zod issue message, i.e. the translation key to show. */
function firstIssue(result: z.ZodSafeParseResult<unknown>): TranslationKey | null {
	if (result.success) return null;
	const issue = result.error.issues[0];
	return (issue?.message ?? 'validation.required') as TranslationKey;
}

export function validateName(value: string): TranslationKey | null {
	return firstIssue(nameField.safeParse(value));
}

export function validateText(value: string, max: number): TranslationKey | null {
	return firstIssue(textField(max).safeParse(value));
}

export function validateEmail(value: string): TranslationKey | null {
	return firstIssue(emailField.safeParse(value));
}

export function validatePhone(value: string): TranslationKey | null {
	return firstIssue(phoneField.safeParse(value));
}

export function validateBarcode(value: string): TranslationKey | null {
	return firstIssue(barcodeField.safeParse(value));
}

/** `minorUnit` defaults to the base currency scale (2 for TRY). */
export function validatePrice(value: string, minorUnit = 2): TranslationKey | null {
	return firstIssue(priceField(minorUnit).safeParse(value));
}

export function validateStock(value: string): TranslationKey | null {
	return firstIssue(stockField.safeParse(value));
}

export function validateQuantity(value: string): TranslationKey | null {
	return firstIssue(quantityField.safeParse(value));
}

/** Turn Zod issues into `{ field: translationKey }`, nested paths included. */
function issuesToErrors(error: z.ZodError): FieldErrors {
	const errors: FieldErrors = {};
	for (const issue of error.issues) {
		const key = issue.path.join('.');
		// Keep the first message per field: a field can fail several rules.
		if (key && !errors[key]) errors[key] = issue.message;
	}
	return errors;
}

interface FormValues {
	name?: string;
	first_name?: string;
	last_name?: string;
	email?: string;
	phone?: string;
	address?: string;
	description?: string;
	contact_person?: string;
	barcode?: string;
	price?: string;
	stock?: string;
	category_id?: number | null;
	supplier_id?: number | null;
	customer_id?: number | null;
	items?: { product_id: number | null; quantity: string }[];
}

/** True when at least one field failed validation. */
export function hasErrors(errors: FieldErrors): boolean {
	return Object.keys(errors).length > 0;
}

// ---------------------------------------------------------------------------
// Whole-form schemas — validate AND parse in one pass
// ---------------------------------------------------------------------------

export interface ProductFormValues {
	name: string;
	barcode: string;
	price: string;
	/** ISO-4217 code the price is expressed in. */
	currency: string;
	stock: string;
	category_id: number | null;
	supplier_id: number | null;
}

export interface CustomerFormValues {
	first_name: string;
	last_name: string;
	email: string;
	phone: string;
	address: string;
}

export interface CategoryFormValues {
	name: string;
	description: string;
}

export interface SupplierFormValues {
	name: string;
	contact_person: string;
	phone: string;
	email: string;
	address: string;
}

export interface OrderLineValues {
	product_id: number | null;
	quantity: string;
}

export interface OrderFormValues {
	customer_id: number | null;
	items: OrderLineValues[];
}

export const productFormSchema = (minorUnit: number) =>
	z.object({
		name: nameField,
		barcode: barcodeField,
		price: priceField(minorUnit),
		// The select only offers rows from `/api/currencies`, so a 3-letter
		// upper-case code is the one shape the API accepts.
		currency: z.string().regex(/^[A-Z]{3}$/, 'validation.selectRequired'),
		stock: stockField,
		category_id: selectField,
		supplier_id: selectField
	});

export const customerFormSchema = z.object({
	first_name: nameField,
	last_name: nameField,
	email: emailField,
	phone: phoneField,
	address: textField(FIELD_LIMITS.address)
});

export const categoryFormSchema = z.object({
	name: nameField,
	description: textField(FIELD_LIMITS.description)
});

export const supplierFormSchema = z.object({
	name: nameField,
	contact_person: nameField,
	phone: phoneField,
	email: emailField,
	address: textField(FIELD_LIMITS.address)
});

export const orderLineSchema = z.object({
	product_id: selectField,
	quantity: quantityField
});

export const orderFormSchema = z.object({
	customer_id: selectField,
	items: z.array(orderLineSchema).min(1, 'validation.itemsRequired')
});

/** Either the typed payload the API expects, or the per-field messages. */
export type FormResult<T> = { ok: true; value: T } | { ok: false; errors: FieldErrors };

function toResult<T>(result: z.ZodSafeParseResult<T>): FormResult<T> {
	return result.success
		? { ok: true, value: result.data }
		: { ok: false, errors: issuesToErrors(result.error) };
}

/** Validation-only view used by the UI for inline hints. */
export function validateProductForm(value: ProductFormValues, minorUnit = 2): FieldErrors {
	const result = toResult(productFormSchema(minorUnit).safeParse(value));
	return result.ok ? {} : result.errors;
}

export function validateCustomerForm(value: CustomerFormValues): FieldErrors {
	const result = toResult(customerFormSchema.safeParse(value));
	return result.ok ? {} : result.errors;
}

export function validateCategoryForm(value: CategoryFormValues): FieldErrors {
	const result = toResult(categoryFormSchema.safeParse(value));
	return result.ok ? {} : result.errors;
}

export function validateSupplierForm(value: SupplierFormValues): FieldErrors {
	const result = toResult(supplierFormSchema.safeParse(value));
	return result.ok ? {} : result.errors;
}

export function validateOrderForm(value: OrderFormValues): FieldErrors {
	const result = toResult(orderFormSchema.safeParse(value));
	return result.ok ? {} : result.errors;
}

/**
 * Parse the product form into the exact `ProductInput` body. Returns the
 * field errors instead when anything is invalid, so a submit handler can do:
 *
 * ```ts
 * const parsed = parseProductForm(form, formCurrency.minor_unit);
 * if (!parsed.ok) { fieldErrors = parsed.errors; return; }
 * await api.createProduct(parsed.value);
 * ```
 *
 * The currency code comes from the form itself; `minorUnit` is the scale of
 * that currency, read from `/api/currencies`, and is used only to turn the
 * typed decimal into exact integer minor units.
 */
export function parseProductForm(
	value: ProductFormValues,
	minorUnit = 2
): FormResult<ProductInput> {
	const parsed = toResult(productFormSchema(minorUnit).safeParse(value));
	if (!parsed.ok) return parsed;
	return {
		ok: true,
		value: {
			name: parsed.value.name,
			barcode: parsed.value.barcode,
			price_minor: parsed.value.price,
			currency: parsed.value.currency,
			stock: parsed.value.stock,
			category_id: parsed.value.category_id,
			supplier_id: parsed.value.supplier_id
		}
	};
}

export function parseCustomerForm(value: CustomerFormValues) {
	return toResult(customerFormSchema.safeParse(value));
}

export function parseCategoryForm(value: CategoryFormValues) {
	return toResult(categoryFormSchema.safeParse(value));
}

export function parseSupplierForm(value: SupplierFormValues) {
	return toResult(supplierFormSchema.safeParse(value));
}

/** `OrderInput` is exactly `{ customer_id, items: [{ product_id, quantity }] }`. */
export function parseOrderForm(value: OrderFormValues): FormResult<OrderInput> {
	const parsed = toResult(orderFormSchema.safeParse(value));
	if (!parsed.ok) return parsed;
	return {
		ok: true,
		value: {
			customer_id: parsed.value.customer_id,
			items: parsed.value.items.map((item) => ({
				product_id: item.product_id,
				quantity: item.quantity
			}))
		}
	};
}

/** Default value for the price input when editing an existing product. */
export function priceInputValue(amountMinor: number, minorUnit: number): string {
	return formatMoneyInput(amountMinor, minorUnit);
}

export type { FormValues };
