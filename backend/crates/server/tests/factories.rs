//! ============================================================================
//! Test data factories for consistent test fixtures.
//! ----------------------------------------------------------------------------
//! Provides builders for creating valid test data with sensible defaults,
//! making tests easier to write and maintain.
//! ============================================================================

#[cfg(test)]
pub mod factories {
    use server::dto::*;

    /// Builder for creating test products.
    pub struct ProductBuilder {
        name: String,
        barcode: String,
        price_minor: i64,
        currency: String,
        stock: i32,
        category_id: i32,
        supplier_id: i32,
    }

    impl Default for ProductBuilder {
        fn default() -> Self {
            Self {
                name: "Test Product".to_string(),
                barcode: "8690000000018".to_string(),
                price_minor: 2499,
                currency: "TRY".to_string(),
                stock: 100,
                category_id: 1,
                supplier_id: 1,
            }
        }
    }

    impl ProductBuilder {
        pub fn name(mut self, name: &str) -> Self {
            self.name = name.to_string();
            self
        }

        pub fn barcode(mut self, barcode: &str) -> Self {
            self.barcode = barcode.to_string();
            self
        }

        pub fn price_minor(mut self, price: i64) -> Self {
            self.price_minor = price;
            self
        }

        pub fn stock(mut self, stock: i32) -> Self {
            self.stock = stock;
            self
        }

        pub fn build(self) -> ProductInput {
            ProductInput {
                name: self.name,
                barcode: self.barcode,
                price_minor: self.price_minor,
                currency: self.currency,
                stock: self.stock,
                category_id: self.category_id,
                supplier_id: self.supplier_id,
            }
        }
    }

    /// Builder for creating test customers.
    pub struct CustomerBuilder {
        first_name: String,
        last_name: String,
        email: String,
        phone: String,
        address: String,
    }

    impl Default for CustomerBuilder {
        fn default() -> Self {
            Self {
                first_name: "Ayşe".to_string(),
                last_name: "Yılmaz".to_string(),
                email: "ayse.yilmaz@example.com".to_string(),
                phone: "+90 505 111 22 33".to_string(),
                address: "Kadıköy, İstanbul".to_string(),
            }
        }
    }

    impl CustomerBuilder {
        pub fn first_name(mut self, name: &str) -> Self {
            self.first_name = name.to_string();
            self
        }

        pub fn last_name(mut self, name: &str) -> Self {
            self.last_name = name.to_string();
            self
        }

        pub fn email(mut self, email: &str) -> Self {
            self.email = email.to_string();
            self
        }

        pub fn build(self) -> CustomerInput {
            CustomerInput {
                first_name: self.first_name,
                last_name: self.last_name,
                email: self.email,
                phone: self.phone,
                address: self.address,
            }
        }
    }

    /// Builder for creating test categories.
    pub struct CategoryBuilder {
        name: String,
        description: String,
    }

    impl Default for CategoryBuilder {
        fn default() -> Self {
            Self {
                name: "Electronics".to_string(),
                description: "Electronic products".to_string(),
            }
        }
    }

    impl CategoryBuilder {
        pub fn name(mut self, name: &str) -> Self {
            self.name = name.to_string();
            self
        }

        pub fn description(mut self, desc: &str) -> Self {
            self.description = desc.to_string();
            self
        }

        pub fn build(self) -> CategoryInput {
            CategoryInput {
                name: self.name,
                description: self.description,
            }
        }
    }

    /// Builder for creating test suppliers.
    pub struct SupplierBuilder {
        name: String,
        contact_person: String,
        phone: String,
        email: String,
        address: String,
    }

    impl Default for SupplierBuilder {
        fn default() -> Self {
            Self {
                name: "Tech Distributor A.Ş.".to_string(),
                contact_person: "Mehmet Demir".to_string(),
                phone: "+90 212 555 01 02".to_string(),
                email: "mehmet@techdist.example".to_string(),
                address: "Şişli, İstanbul".to_string(),
            }
        }
    }

    impl SupplierBuilder {
        pub fn name(mut self, name: &str) -> Self {
            self.name = name.to_string();
            self
        }

        pub fn build(self) -> SupplierInput {
            SupplierInput {
                name: self.name,
                contact_person: self.contact_person,
                phone: self.phone,
                email: self.email,
                address: self.address,
            }
        }
    }

    /// Builder for creating test orders.
    pub struct OrderBuilder {
        customer_id: i32,
        items: Vec<OrderItemInput>,
    }

    impl OrderBuilder {
        pub fn new(customer_id: i32) -> Self {
            Self {
                customer_id,
                items: vec![OrderItemInput {
                    product_id: 1,
                    quantity: 2,
                }],
            }
        }

        pub fn customer_id(mut self, id: i32) -> Self {
            self.customer_id = id;
            self
        }

        pub fn add_item(mut self, product_id: i32, quantity: i32) -> Self {
            self.items.push(OrderItemInput {
                product_id,
                quantity,
            });
            self
        }

        pub fn build(self) -> OrderInput {
            OrderInput {
                customer_id: self.customer_id,
                items: self.items,
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn product_builder_creates_valid_input() {
            let input = ProductBuilder::default().build();
            assert_eq!(input.name, "Test Product");
            assert_eq!(input.price_minor, 2499);
        }

        #[test]
        fn customer_builder_creates_valid_input() {
            let input = CustomerBuilder::default().build();
            assert_eq!(input.first_name, "Ayşe");
            assert!(input.email.contains('@'));
        }

        #[test]
        fn order_builder_creates_valid_input() {
            let input = OrderBuilder::new(1).add_item(1, 3).build();
            assert_eq!(input.items.len(), 2);
            assert_eq!(input.items[0].quantity, 2);
            assert_eq!(input.items[1].quantity, 3);
        }
    }
}
