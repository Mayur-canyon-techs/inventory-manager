use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq)]
pub enum Category {
    Electronics,
    Clothing,
    Food,
    Books,
    Tools,
    HomeGoods,
    Sports,
}

impl std::fmt::Display for Category {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Category::Electronics => "Electronics",
            Category::Clothing    => "Clothing",
            Category::Food        => "Food",
            Category::Books       => "Books",
            Category::Tools       => "Tools",
            Category::HomeGoods   => "HomeGoods",
            Category::Sports      => "Sports",
        };
        write!(f, "{}", s)
    }
}

/// A quantity threshold at which a discounted per-unit price kicks in.
#[derive(Debug, Clone)]
pub struct PriceTier {
    pub min_quantity: u32,
    pub price_per_unit: f64,
}

#[derive(Debug, Clone)]
pub struct Product {
    pub sku: String,
    pub name: String,
    pub category: Category,
    pub base_price: f64,
    /// Bulk pricing tiers, sorted ascending by min_quantity.
    pub price_tiers: Vec<PriceTier>,
    pub weight_kg: f64,
    pub low_stock_threshold: u32,
    pub discontinued: bool,
    pub tags: Vec<String>,
    pub created_at: SystemTime,
}

impl Product {
    pub fn new(
        sku: impl Into<String>,
        name: impl Into<String>,
        category: Category,
        base_price: f64,
    ) -> Self {
        Self {
            sku: sku.into(),
            name: name.into(),
            category,
            base_price,
            price_tiers: Vec::new(),
            weight_kg: 0.1,
            low_stock_threshold: 10,
            discontinued: false,
            tags: Vec::new(),
            created_at: SystemTime::now(),
        }
    }

    /// Returns the per-unit price for a given order quantity, applying the
    /// highest applicable bulk tier. Falls back to base_price if no tier matches.
    pub fn price_for_quantity(&self, qty: u32) -> f64 {
        self.price_tiers
            .iter()
            .filter(|t| t.min_quantity <= qty)
            .last()
            .map(|t| t.price_per_unit)
            .unwrap_or(self.base_price)
    }
}
