import { describe, expect, it } from 'vitest';
import { FIELD_LIMITS } from './constants';
import {
	hasErrors,
	parseCategoryForm,
	parseCustomerForm,
	parseOrderForm,
	parseProductForm,
	parseSupplierForm,
	priceInputValue,
	validateBarcode,
	validateCategoryForm,
	validateCustomerForm,
	validateEmail,
	validateName,
	validateOrderForm,
	validatePhone,
	validatePrice,
	validateProductForm,
	validateQuantity,
	validateStock,
	validateSupplierForm,
	validateText
} from './validation';

describe('validateName', () => {
	it('rejects a name typed as digits only (the assignment example)', () => {
		expect(validateName('12345')).toBe('validation.nameDigits');
	});

	it('accepts real product names that contain digits', () => {
		expect(validateName('Milk 1L')).toBeNull();
		expect(validateName('USB-C Cable 2m')).toBeNull();
		expect(validateName('Cheddar 200g')).toBeNull();
	});

	it('accepts Unicode names and trims them', () => {
		expect(validateName('  Ayşe Yılmaz  ')).toBeNull();
	});

	it('rejects empty values, leading digits and bad characters', () => {
		expect(validateName('   ')).toBe('validation.required');
		expect(validateName('1st Choice')).toBe('validation.nameInvalid');
		expect(validateName('Milk<script>')).toBe('validation.nameInvalid');
	});
});

describe('field rules', () => {
	it('validates e-mail addresses', () => {
		expect(validateEmail('ayse.yilmaz@example.com')).toBeNull();
		expect(validateEmail('not-an-email')).toBe('validation.emailInvalid');
		expect(validateEmail('')).toBe('validation.required');
	});

	it('validates phone numbers', () => {
		expect(validatePhone('+90 505 111 22 33')).toBeNull();
		expect(validatePhone('123')).toBe('validation.phoneInvalid');
		expect(validatePhone('abc 12345')).toBe('validation.phoneInvalid');
	});

	it('requires 6–32 digit barcodes', () => {
		expect(validateBarcode('8690000000018')).toBeNull();
		expect(validateBarcode('12345')).toBe('validation.barcodeInvalid');
		expect(validateBarcode('86900ABC')).toBe('validation.barcodeInvalid');
	});

	it('rejects zero, negative and malformed prices', () => {
		expect(validatePrice('24.99')).toBeNull();
		expect(validatePrice('0')).toBe('validation.pricePositive');
		expect(validatePrice('-5')).toBe('validation.priceInvalid');
		expect(validatePrice('1.999')).toBe('validation.priceInvalid');
	});

	it('accepts non-negative whole stock counts', () => {
		expect(validateStock('0')).toBeNull();
		expect(validateStock('120')).toBeNull();
		expect(validateStock('-1')).toBe('validation.stockInvalid');
		expect(validateStock('1.5')).toBe('validation.stockInvalid');
	});

	it('requires order quantities between 1 and 10 000', () => {
		expect(validateQuantity('1')).toBeNull();
		expect(validateQuantity('0')).toBe('validation.quantityInvalid');
		expect(validateQuantity('10001')).toBe('validation.quantityTooLarge');
		// The digit hint must name the quantity box, not the stock box.
		expect(validateQuantity('two')).toBe('validation.wholeNumber');
	});
});

describe('whole-form validation', () => {
	it('collects every invalid product field', () => {
		const errors = validateProductForm({
			name: '12345',
			barcode: 'x',
			price: '0',
			currency: 'TRY',
			stock: '-2',
			category_id: null,
			supplier_id: null
		});
		expect(Object.keys(errors).sort()).toEqual([
			'barcode',
			'category_id',
			'name',
			'price',
			'stock',
			'supplier_id'
		]);
	});

	it('passes a valid customer form', () => {
		expect(
			validateCustomerForm({
				first_name: 'Ayşe',
				last_name: 'Yılmaz',
				email: 'ayse@example.com',
				phone: '+90 505 111 22 33',
				address: 'Kadıköy, İstanbul'
			})
		).toEqual({});
	});

	it('rejects an invalid customer form', () => {
		const errors = validateCustomerForm({
			first_name: '',
			last_name: 'Yılmaz',
			email: 'nope',
			phone: '12',
			address: ''
		});
		expect(errors.first_name).toBe('validation.required');
		expect(errors.email).toBe('validation.emailInvalid');
		expect(errors.phone).toBe('validation.phoneInvalid');
		expect(errors.address).toBe('validation.required');
	});

	it('accepts a complete product and order form', () => {
		expect(
			validateProductForm({
				name: 'Milk 1L',
				barcode: '8690000000018',
				price: '21.50',
				currency: 'TRY',
				stock: '120',
				category_id: 1,
				supplier_id: 1
			})
		).toEqual({});
		expect(
			validateOrderForm({ customer_id: 1, items: [{ product_id: 1, quantity: '2' }] })
		).toEqual({});
	});

	it('requires a customer and at least one complete order line', () => {
		const errors = validateOrderForm({
			customer_id: null,
			items: [{ product_id: null, quantity: '1' }]
		});
		expect(errors.customer_id).toBe('validation.selectRequired');
		expect(errors['items.0.product_id']).toBe('validation.selectRequired');
	});

	it('rejects an order without lines', () => {
		expect(validateOrderForm({ customer_id: 1, items: [] }).items).toBe('validation.itemsRequired');
	});

	it('validates category and supplier forms end to end', () => {
		expect(validateCategoryForm({ name: 'Garden', description: 'Outdoor living' })).toEqual({});
		expect(validateCategoryForm({ name: '', description: '' }).name).toBe('validation.required');

		const supplier = {
			name: 'Green Supply',
			contact_person: 'Zeynep Kaya',
			phone: '+90 212 555 01 01',
			email: 'zeynep@green.example',
			address: 'Üsküdar, İstanbul'
		};
		expect(validateSupplierForm(supplier)).toEqual({});
		expect(validateSupplierForm({ ...supplier, phone: '12' }).phone).toBe(
			'validation.phoneInvalid'
		);
		expect(validateSupplierForm({ ...supplier, email: 'nope' }).email).toBe(
			'validation.emailInvalid'
		);
	});

	it('reports whether any field failed', () => {
		expect(hasErrors({})).toBe(false);
		expect(hasErrors({ name: 'validation.required' })).toBe(true);
	});
});

describe('text fields and boundary values', () => {
	it('applies the column limit and the allowed character set', () => {
		expect(validateText('Street 5, Flat 3', 20)).toBeNull();
		expect(validateText('    ', 20)).toBe('validation.required');
		expect(validateText('a'.repeat(21), 20)).toBe('validation.textTooLong');
		expect(validateText('<script>', 20)).toBe('validation.textInvalid');
	});

	it('rejects a name longer than the database column', () => {
		expect(validateName('a'.repeat(FIELD_LIMITS.name + 1))).toBe('validation.nameTooLong');
	});

	it('accepts the exact barcode, stock and price limits', () => {
		expect(validateBarcode('1'.repeat(32))).toBeNull();
		expect(validateBarcode('1'.repeat(33))).toBe('validation.barcodeInvalid');
		expect(validateStock('9999999')).toBeNull();
		expect(validateStock('10000000')).toBe('validation.stockInvalid');
		expect(validateStock('')).toBe('validation.required');
		expect(validatePrice('99999999.99')).toBeNull();
		expect(validatePrice('100000000.00')).toBe('validation.priceTooLarge');
	});

	it('validates money at a zero-decimal scale', () => {
		expect(validatePrice('1250', 0)).toBeNull();
		expect(validatePrice('12.5', 0)).toBe('validation.priceInvalid');
	});

	it('accepts five digits for a phone but no fewer', () => {
		// The pattern needs 7–20 characters, so the digit-count rule is what
		// rejects a number that is long enough but contains only four digits.
		expect(validatePhone('1 2 3 4 5')).toBeNull();
		expect(validatePhone('1 2 3 4')).toBe('validation.phoneInvalid');
	});

	it('accepts a quantity bound to a number input', () => {
		expect(validateQuantity(2 as unknown as string)).toBeNull();
	});
});

describe('form parsers produce the exact API payloads', () => {
	it('parses and trims a product, including its currency scale', () => {
		const result = parseProductForm(
			{
				name: '  Milk 1L  ',
				barcode: ' 8690000000018 ',
				price: ' 24.99 ',
				currency: 'USD',
				stock: ' 5 ',
				category_id: 1,
				supplier_id: 2
			},
			2
		);

		expect(result).toEqual({
			ok: true,
			value: {
				name: 'Milk 1L',
				barcode: '8690000000018',
				price_minor: 2499,
				currency: 'USD',
				stock: 5,
				category_id: 1,
				supplier_id: 2
			}
		});
	});

	it('returns field errors instead of a partial payload', () => {
		const result = parseProductForm({
			name: '12345',
			barcode: 'x',
			price: '0',
			currency: 'TRY',
			stock: '-2',
			category_id: null,
			supplier_id: null
		});

		expect(result.ok).toBe(false);
		if (!result.ok) {
			expect(Object.keys(result.errors).sort()).toEqual([
				'barcode',
				'category_id',
				'name',
				'price',
				'stock',
				'supplier_id'
			]);
		}
	});

	it('parses the price at the currency scale', () => {
		const result = parseProductForm(
			{
				name: 'Phone',
				barcode: '8690000000049',
				price: '1250',
				currency: 'JPY',
				stock: '1',
				category_id: 2,
				supplier_id: 2
			},
			0
		);
		expect(result.ok && result.value.price_minor).toBe(1250);
		expect(result.ok && result.value.currency).toBe('JPY');
	});

	it('rejects a product without a valid ISO currency code', () => {
		const result = parseProductForm(
			{
				name: 'Phone',
				barcode: '8690000000049',
				price: '1250',
				currency: 'usd',
				stock: '1',
				category_id: 2,
				supplier_id: 2
			},
			2
		);
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.errors.currency).toBe('validation.selectRequired');
	});

	it('normalises a customer e-mail to lower case', () => {
		const result = parseCustomerForm({
			first_name: '  Ayşe ',
			last_name: ' Yılmaz ',
			email: ' Ayse.Yilmaz@Example.COM ',
			phone: '+90 505 111 22 33',
			address: ' Kadıköy, İstanbul '
		});
		expect(result).toEqual({
			ok: true,
			value: {
				first_name: 'Ayşe',
				last_name: 'Yılmaz',
				email: 'ayse.yilmaz@example.com',
				phone: '+90 505 111 22 33',
				address: 'Kadıköy, İstanbul'
			}
		});
	});

	it('parses category and supplier forms after trimming', () => {
		expect(parseCategoryForm({ name: ' Garden ', description: ' Outdoor ' })).toEqual({
			ok: true,
			value: { name: 'Garden', description: 'Outdoor' }
		});
		expect(
			parseSupplierForm({
				name: ' Green ',
				contact_person: ' Zeynep ',
				phone: ' +90 212 555 01 01 ',
				email: ' Z@Green.example ',
				address: ' Üsküdar '
			})
		).toEqual({
			ok: true,
			value: {
				name: 'Green',
				contact_person: 'Zeynep',
				phone: '+90 212 555 01 01',
				email: 'z@green.example',
				address: 'Üsküdar'
			}
		});
	});

	it('parses order lines into numbers with the API field names', () => {
		const result = parseOrderForm({
			customer_id: 3,
			items: [
				{ product_id: 1, quantity: ' 2 ' },
				{ product_id: 2, quantity: '7' }
			]
		});

		expect(result).toEqual({
			ok: true,
			value: {
				customer_id: 3,
				items: [
					{ product_id: 1, quantity: 2 },
					{ product_id: 2, quantity: 7 }
				]
			}
		});
	});

	it('reports nested order-line errors with their path', () => {
		const result = parseOrderForm({
			customer_id: null,
			items: [{ product_id: null, quantity: '0' }]
		});
		expect(result.ok).toBe(false);
		if (!result.ok) {
			expect(result.errors.customer_id).toBe('validation.selectRequired');
			expect(result.errors['items.0.product_id']).toBe('validation.selectRequired');
			expect(result.errors['items.0.quantity']).toBe('validation.quantityInvalid');
		}
	});

	it('pre-fills an edit form with the exact decimal value', () => {
		expect(priceInputValue(2499, 2)).toBe('24.99');
		expect(priceInputValue(1250, 0)).toBe('1250');
	});
});
