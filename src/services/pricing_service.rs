use std::collections::HashMap;
use std::time::SystemTime;

use tracing::{info, warn};

use crate::errors::AppError;
use crate::models::customer::Customer;
use crate::models::product::Product;
#[derive(Debug, Clone)]
pub struct PromoCode {
    pub code: String,
    pub discount_pct: f64,
    pub min_order_value: f64,
    pub valid_until: SystemTime,
    pub uses_remaining: u32,
    /// Empty = applies to all categories.
    pub applicable_categories: Vec<String>,
}

pub struct PricingService {
    pub promo_codes: HashMap<String, PromoCode>,
}

impl PricingService {
    pub fn new() -> Self {
        Self { promo_codes: HashMap::new() }
    }

    pub fn add_promo(&mut self, promo: PromoCode) {
        info!(code = %promo.code, discount_pct = %promo.discount_pct, "promo code added");
        self.promo_codes.insert(promo.code.clone(), promo);
    }

    /// Validates and consumes one use of a promo code.
    /// Returns the discount fraction (0.0–1.0) to apply to the order, or 0.0
    /// if the order doesn't meet the minimum value requirement.
    pub fn apply_promo(&mut self, code: &str, order_value: f64) -> Result<f64, AppError> {
        let promo = self.promo_codes.get_mut(code)
            .ok_or_else(|| AppError::PromoCodeNotFound(code.to_string()))?;

        if SystemTime::now() > promo.valid_until || promo.uses_remaining == 0 {
            return Err(AppError::PromoCodeExpired(code.to_string()));
        }

        if order_value < promo.min_order_value {
            warn!(
                code = %code,
                order_value = %order_value,
                min_required = %promo.min_order_value,
                "promo not applied: order value below minimum"
            );
            return Ok(0.0);
        }

        promo.uses_remaining -= 1;
        let pct = promo.discount_pct;
        info!(code = %code, discount_pct = %pct, uses_left = %promo.uses_remaining, "promo applied");
        Ok(pct)
    }

    /// Unit price after applying bulk tier + customer loyalty discount.
    pub fn unit_price(&self, product: &Product, customer: &Customer, qty: u32) -> f64 {
        let bulk = product.price_for_quantity(qty);
        let loyalty_off = customer.loyalty_tier.discount_pct();
        bulk * (1.0 - loyalty_off)
    }

    pub fn pricing_breakdown(&self, product: &Product, customer: &Customer, qty: u32) -> String {
        let bulk = product.price_for_quantity(qty);
        let final_price = self.unit_price(product, customer, qty);
        format!(
            "{} ({}): base ${:.2} -> bulk({}) ${:.2} -> after {} loyalty ${:.2}/unit",
            product.name, product.sku, product.base_price, qty, bulk,
            customer.loyalty_tier, final_price,
        )
    }

    /// Calculates shipping cost based on total weight and destination zone.
    pub fn shipping_cost(&self, total_weight_kg: f64, zone: &str) -> f64 {
        let base = match zone {
            "domestic"      => 5.99,
            "international" => 24.99,
            _               => 9.99,
        };
        // $0.50 per kg over 5 kg
        let weight_surcharge = if total_weight_kg > 5.0 {
            (total_weight_kg - 5.0) * 0.50
        } else {
            0.0
        };
        base + weight_surcharge
    }
}
