use chrono::{Datelike, DateTime, NaiveDate, Utc};
use std::collections::HashMap;

/// Compact representation of a line item row
#[derive(Debug, Clone)]
pub struct LineItem {
    pub order_key: String,
    pub created_at: u32, // YYYYMMDD format for fast grouping
    pub customer_key: String, // Lowercased email or empty
    pub product_name: String,
    pub quantity: u32,
    pub price_cents: i64, // Price in cents
    pub discount_cents: i64,
    pub tax_cents: i64,
    pub refund_cents: i64,
}

impl LineItem {
    pub fn revenue_cents(&self) -> i64 {
        (self.price_cents * self.quantity as i64) - self.discount_cents
    }

    pub fn date_key(&self) -> u32 {
        self.created_at
    }
}

/// Convert YYYYMMDD to NaiveDate
pub fn date_key_to_naive(key: u32) -> Option<NaiveDate> {
    let year = (key / 10000) as i32;
    let month = ((key / 100) % 100) as u32;
    let day = (key % 100) as u32;
    NaiveDate::from_ymd_opt(year, month, day)
}

/// Convert DateTime to YYYYMMDD
pub fn datetime_to_date_key(dt: &DateTime<Utc>, tz_offset: i32) -> u32 {
    let adjusted = *dt + chrono::Duration::hours(tz_offset as i64);
    let date = adjusted.date_naive();
    date.year() as u32 * 10000 + date.month() * 100 + date.day()
}

/// Convert NaiveDate to YYYYMMDD
pub fn naive_date_to_key(date: NaiveDate) -> u32 {
    date.year() as u32 * 10000 + date.month() * 100 + date.day()
}

/// String interning for product names and customer emails
#[derive(Default)]
pub struct StringInterner {
    map: HashMap<String, usize>,
    vec: Vec<String>,
}

impl StringInterner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_or_intern(&mut self, s: String) -> usize {
        if let Some(&idx) = self.map.get(&s) {
            return idx;
        }
        let idx = self.vec.len();
        self.map.insert(s.clone(), idx);
        self.vec.push(s);
        idx
    }

    pub fn get(&self, idx: usize) -> Option<&str> {
        self.vec.get(idx).map(|s| s.as_str())
    }
}
