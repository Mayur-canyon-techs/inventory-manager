use std::collections::HashMap;

use tracing::{info, warn};

use crate::errors::AppError;
use crate::models::customer::{Address, Customer};
use crate::models::report::CustomerReport;

pub struct CustomerService {
    pub customers: HashMap<String, Customer>,
}

impl CustomerService {
    pub fn new() -> Self {
        Self { customers: HashMap::new() }
    }

    pub fn register(&mut self, customer: Customer) {
        info!(
            id = %customer.id,
            name = %customer.name,
            tier = %customer.loyalty_tier,
            credit_limit = %customer.credit_limit,
            "customer registered"
        );
        self.customers.insert(customer.id.clone(), customer);
    }

    pub fn get(&self, id: &str) -> Result<&Customer, AppError> {
        self.customers.get(id)
            .ok_or_else(|| AppError::CustomerNotFound { id: id.to_string() })
    }

    pub fn get_mut(&mut self, id: &str) -> Result<&mut Customer, AppError> {
        self.customers.get_mut(id)
            .ok_or_else(|| AppError::CustomerNotFound { id: id.to_string() })
    }

    pub fn check_credit(&self, customer_id: &str, amount: f64) -> Result<(), AppError> {
        let c = self.get(customer_id)?;
        if c.available_credit() < amount {
            warn!(
                customer = %customer_id,
                available = %c.available_credit(),
                requested = %amount,
                "credit check failed"
            );
            return Err(AppError::CreditLimitExceeded {
                limit: c.credit_limit,
                attempted: c.outstanding_balance + amount,
            });
        }
        Ok(())
    }

    /// Charges the customer and recalculates their loyalty tier.
    pub fn charge(&mut self, customer_id: &str, amount: f64) -> Result<(), AppError> {
        self.check_credit(customer_id, amount)?;
        let c = self.get_mut(customer_id)?;
        c.outstanding_balance += amount;
        c.lifetime_spend += amount;
        let old_tier = c.loyalty_tier.clone();
        c.recalculate_tier();
        if c.loyalty_tier != old_tier {
            info!(
                customer = %customer_id,
                old_tier = %old_tier,
                new_tier = %c.loyalty_tier,
                "loyalty tier upgraded"
            );
        }
        info!(customer = %customer_id, amount = %amount, "customer charged");
        Ok(())
    }

    pub fn refund(&mut self, customer_id: &str, amount: f64) -> Result<(), AppError> {
        let c = self.get_mut(customer_id)?;
        c.outstanding_balance = (c.outstanding_balance - amount).max(0.0);
        info!(customer = %customer_id, amount = %amount, "customer refunded");
        Ok(())
    }

    pub fn add_address(&mut self, customer_id: &str, address: Address) -> Result<(), AppError> {
        self.get_mut(customer_id)?.shipping_addresses.push(address);
        Ok(())
    }

    pub fn set_credit_limit(&mut self, customer_id: &str, new_limit: f64) -> Result<(), AppError> {
        let c = self.get_mut(customer_id)?;
        info!(customer = %customer_id, old = %c.credit_limit, new = %new_limit, "credit limit updated");
        c.credit_limit = new_limit;
        Ok(())
    }

    /// Returns customers sorted by lifetime spend descending, capped at `n`.
    pub fn top_by_spend(&self, n: usize) -> Vec<(&Customer, f64)> {
        let mut ranked: Vec<(&Customer, f64)> = self.customers.values()
            .map(|c| (c, c.lifetime_spend))
            .collect();
        ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        ranked.truncate(n);
        ranked
    }

    pub fn generate_report(&self) -> CustomerReport {
        let total = self.customers.len() as u32;
        let mut tier_breakdown: HashMap<String, u32> = HashMap::new();
        let mut total_spend = 0.0f64;

        for c in self.customers.values() {
            *tier_breakdown.entry(c.loyalty_tier.to_string()).or_insert(0) += 1;
            total_spend += c.lifetime_spend;
        }

        let top = self.top_by_spend(5);
        let top_customers_by_spend = top.iter()
            .map(|(c, s)| (c.id.clone(), *s))
            .collect();

        CustomerReport {
            total_customers: total,
            tier_breakdown,
            top_customers_by_spend,
            avg_lifetime_value: if total > 0 { total_spend / total as f64 } else { 0.0 },
        }
    }
}
