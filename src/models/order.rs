use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq)]
pub enum OrderStatus {
    Draft,
    Pending,
    Processing,
    PartiallyFulfilled,
    Fulfilled,
    Cancelled,
    Refunded,
}

impl std::fmt::Display for OrderStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            OrderStatus::Draft              => "Draft",
            OrderStatus::Pending            => "Pending",
            OrderStatus::Processing         => "Processing",
            OrderStatus::PartiallyFulfilled => "PartiallyFulfilled",
            OrderStatus::Fulfilled          => "Fulfilled",
            OrderStatus::Cancelled          => "Cancelled",
            OrderStatus::Refunded           => "Refunded",
        };
        write!(f, "{}", s)
    }
}

impl OrderStatus {
    pub fn can_transition_to(&self, next: &OrderStatus) -> bool {
        matches!(
            (self, next),
            (OrderStatus::Draft,              OrderStatus::Pending)
                | (OrderStatus::Pending,          OrderStatus::Processing)
                | (OrderStatus::Pending,          OrderStatus::Cancelled)
                | (OrderStatus::Processing,       OrderStatus::PartiallyFulfilled)
                | (OrderStatus::Processing,       OrderStatus::Fulfilled)
                | (OrderStatus::Processing,       OrderStatus::Cancelled)
                | (OrderStatus::PartiallyFulfilled, OrderStatus::Fulfilled)
                | (OrderStatus::PartiallyFulfilled, OrderStatus::Cancelled)
                | (OrderStatus::Fulfilled,        OrderStatus::Refunded)
        )
    }

    pub fn is_terminal(&self) -> bool {
        matches!(self, OrderStatus::Fulfilled | OrderStatus::Cancelled | OrderStatus::Refunded)
    }
}

#[derive(Debug, Clone)]
pub struct LineItem {
    pub sku: String,
    pub quantity: u32,
    pub unit_price: f64,
    /// Fractional line-level discount, 0.0–1.0.
    pub discount_pct: f64,
    pub fulfilled_qty: u32,
}

impl LineItem {
    pub fn line_subtotal(&self) -> f64 {
        self.unit_price * self.quantity as f64 * (1.0 - self.discount_pct)
    }

    pub fn unfulfilled_qty(&self) -> u32 {
        self.quantity.saturating_sub(self.fulfilled_qty)
    }
}

#[derive(Debug, Clone)]
pub struct Order {
    pub id: String,
    pub customer_id: String,
    pub warehouse_id: String,
    pub status: OrderStatus,
    pub items: Vec<LineItem>,
    pub promo_code: Option<String>,
    pub promo_discount_pct: f64,
    pub tax_rate: f64,
    pub shipping_cost: f64,
    pub notes: String,
    pub created_at: SystemTime,
    pub updated_at: SystemTime,
}

impl Order {
    pub fn new(
        id: impl Into<String>,
        customer_id: impl Into<String>,
        warehouse_id: impl Into<String>,
    ) -> Self {
        let now = SystemTime::now();
        Self {
            id: id.into(),
            customer_id: customer_id.into(),
            warehouse_id: warehouse_id.into(),
            status: OrderStatus::Draft,
            items: Vec::new(),
            promo_code: None,
            promo_discount_pct: 0.0,
            tax_rate: 0.08,
            shipping_cost: 9.99,
            notes: String::new(),
            created_at: now,
            updated_at: now,
        }
    }

    pub fn items_subtotal(&self) -> f64 {
        self.items.iter().map(|i| i.line_subtotal()).sum()
    }

    pub fn total_before_tax(&self) -> f64 {
        let after_promo = self.items_subtotal() * (1.0 - self.promo_discount_pct);
        after_promo + self.shipping_cost
    }

    pub fn tax_amount(&self) -> f64 {
        self.total_before_tax() * self.tax_rate
    }

    pub fn grand_total(&self) -> f64 {
        self.total_before_tax() + self.tax_amount()
    }

    pub fn is_fully_fulfilled(&self) -> bool {
        !self.items.is_empty() && self.items.iter().all(|i| i.fulfilled_qty >= i.quantity)
    }
}
